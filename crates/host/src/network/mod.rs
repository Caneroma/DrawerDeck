//! How the PC's internet answers, for the network box of the PC page, the Internet info tile and
//! the system stream. The PC asks only while somebody watches: a connection is opened to an
//! address every ten seconds and nothing is sent over it. Two answers in a row that do not come
//! mean no internet. The link kind (cable, Wi-Fi or other) is read off the default route.

pub mod link;
pub mod probe;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{LinkKind, NetworkReading, NetworkState};
use tokio::sync::watch;
use tokio::time::sleep;

pub use probe::{ANSWER_ADDRESSES, TcpProbe};

/// An answer slower than this is slow, in milliseconds.
pub const SLOW_MS: f64 = 150.0;
/// How often the address is asked while somebody watches.
pub const EVERY: Duration = Duration::from_secs(10);
/// How long until the address is asked again after an answer that did not come.
pub const RETRY_AFTER_MISS: Duration = Duration::from_secs(3);

/// Asks the address and says how long the answer took, in milliseconds; None when no answer came.
#[async_trait]
pub trait AnswerProbe: Send + Sync + 'static {
    async fn answer_ms(&self) -> Option<f64>;
}

/// The kind of the connection that goes out to the internet now.
pub trait LinkReader: Send + Sync + 'static {
    fn link(&self) -> LinkKind;
}

/// An answer that is always the same: None when no answer comes. For a dev host and for tests.
pub struct FixedAnswer(pub Option<f64>);

#[async_trait]
impl AnswerProbe for FixedAnswer {
    async fn answer_ms(&self) -> Option<f64> {
        self.0
    }
}

/// A link that is always the same. For a dev host and for tests.
pub struct FixedLink(pub LinkKind);

impl LinkReader for FixedLink {
    fn link(&self) -> LinkKind {
        self.0
    }
}

/// The link of this PC: its default route's interface, read off the system.
pub struct ThisPcLink;

impl LinkReader for ThisPcLink {
    fn link(&self) -> LinkKind {
        link::this_pc()
    }
}

/// The rules of the answers, kept from one answer to the next: the state, and the first of
/// the answers that did not come in a row.
pub struct Tracker {
    state: NetworkState,
    missed: u32,
    first_missed_ms: u64,
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            state: NetworkState::Unspecified,
            missed: 0,
            first_missed_ms: 0,
        }
    }
}

impl Tracker {
    /// Takes one answer (None when none came) made at `at_ms`, and says what the reading is now.
    /// A missed answer keeps the state; the second one in a row means no internet.
    pub fn record(&mut self, answer: Option<f64>, at_ms: u64, link: LinkKind) -> NetworkReading {
        let mut answer_ms = None;
        match answer {
            Some(ms) => {
                self.missed = 0;
                self.state = if ms > SLOW_MS {
                    NetworkState::Slow
                } else {
                    NetworkState::Works
                };
                answer_ms = Some(ms);
            }
            None => {
                if self.missed == 0 {
                    self.first_missed_ms = at_ms;
                }
                self.missed = self.missed.saturating_add(1);
                if self.missed >= 2 {
                    self.state = NetworkState::Offline;
                }
            }
        }
        let offline_since_ms = if self.state == NetworkState::Offline {
            self.first_missed_ms
        } else {
            0
        };
        NetworkReading {
            link: link as i32,
            state: self.state as i32,
            answer_ms,
            offline_since_ms,
        }
    }
}

struct Shared {
    watchers: watch::Sender<usize>,
    reading: watch::Sender<Option<NetworkReading>>,
    /// Whether a driver runs. Set under this lock by `watch` and cleared by the driver, which
    /// checks the watchers under it too, so a watcher that comes at the end always has one.
    running: std::sync::Mutex<bool>,
    probe: Arc<dyn AnswerProbe>,
    link: Arc<dyn LinkReader>,
    every: Duration,
}

/// The network of this PC, asked while a device or the window watches it.
#[derive(Clone)]
pub struct NetworkService {
    shared: Arc<Shared>,
}

/// One watcher of the network, until it is dropped.
pub struct NetworkWatch {
    shared: Arc<Shared>,
}

impl Drop for NetworkWatch {
    fn drop(&mut self) {
        self.shared
            .watchers
            .send_modify(|count| *count = count.saturating_sub(1));
    }
}

impl NetworkService {
    /// Makes the service. Nothing is asked until a watcher comes: the driver runs only while there
    /// is one, inside the tokio runtime that serves the watcher.
    pub fn start(probe: Arc<dyn AnswerProbe>, link: Arc<dyn LinkReader>, every: Duration) -> Self {
        let (watchers, _) = watch::channel(0usize);
        let (reading, _) = watch::channel(None);
        let shared = Arc::new(Shared {
            watchers,
            reading,
            running: std::sync::Mutex::new(false),
            probe,
            link,
            every,
        });
        Self { shared }
    }

    /// Counts one watcher until the guard is dropped. The first one starts the driver.
    pub fn watch(&self) -> NetworkWatch {
        let mut running = self
            .shared
            .running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.shared.watchers.send_modify(|count| *count += 1);
        if !*running {
            *running = true;
            tokio::spawn(drive(Arc::clone(&self.shared)));
        }
        NetworkWatch {
            shared: Arc::clone(&self.shared),
        }
    }

    /// The latest reading; none while nobody watches.
    pub fn latest(&self) -> Option<NetworkReading> {
        *self.shared.reading.borrow()
    }

    /// The readings as they change; none while nobody watches.
    pub fn subscribe(&self) -> watch::Receiver<Option<NetworkReading>> {
        self.shared.reading.subscribe()
    }
}

/// How one session of asks ended.
enum Ended {
    /// The last watcher left.
    Unwatched,
    /// The watchers closed: the service is gone.
    Closed,
}

/// Runs while somebody watches, and ends when nobody does: the task is gone then.
async fn drive(shared: Arc<Shared>) {
    let mut watchers = shared.watchers.subscribe();
    loop {
        let mut tracker = Tracker::default();
        let ended = session(
            &shared,
            &*shared.probe,
            &*shared.link,
            shared.every,
            &mut tracker,
            &mut watchers,
        )
        .await;
        shared.reading.send_replace(None);
        if matches!(ended, Ended::Closed) {
            return;
        }
        let mut running = shared
            .running
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *watchers.borrow() == 0 {
            *running = false;
            return;
        }
    }
}

/// Asks while somebody watches: at once, then every `every`. An ask that is under way when the
/// last watcher leaves is dropped.
async fn session(
    shared: &Shared,
    probe: &dyn AnswerProbe,
    link: &dyn LinkReader,
    every: Duration,
    tracker: &mut Tracker,
    watchers: &mut watch::Receiver<usize>,
) -> Ended {
    loop {
        let answer = tokio::select! {
            biased;
            ended = until_unwatched(watchers) => return ended,
            answer = probe.answer_ms() => answer,
        };
        let missed = answer.is_none();
        let reading = tracker.record(answer, crate::usage::now_ms(), link.link());
        shared.reading.send_replace(Some(reading));
        // A missed answer is asked again sooner, so that a lost connection is seen within seconds.
        let wait = if missed {
            every.min(RETRY_AFTER_MISS)
        } else {
            every
        };
        tokio::select! {
            biased;
            ended = until_unwatched(watchers) => return ended,
            () = sleep(wait) => {}
        }
    }
}

/// Completes when nobody watches any more, or when the service is gone.
async fn until_unwatched(watchers: &mut watch::Receiver<usize>) -> Ended {
    loop {
        if *watchers.borrow_and_update() == 0 {
            return Ended::Unwatched;
        }
        if watchers.changed().await.is_err() {
            return Ended::Closed;
        }
    }
}
