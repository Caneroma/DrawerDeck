//! The speed test of this PC: started by a device that watches it, one at a time for every device,
//! and ended by a stop, by the last watcher leaving, or by its limits. Each test measures the
//! download and the upload, the answer time of the internet, and says in one sentence what the
//! result is good for. The last three results stay on the PC.

pub mod link;
pub mod metered;
pub mod results;
#[cfg(test)]
mod tests;
pub mod words;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{SpeedPhase, SpeedResult, SpeedTest};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep};

pub use link::{HttpLink, NoTraffic, PretendLink, SPEED_SERVER};
pub use metered::{NotKnown, ThisPcMetered};

use crate::network::AnswerProbe;
use words::{FAILED_WORDS, words_of};

/// How often the progress is sent while a test runs: at most five times a second.
const PROGRESS_EVERY: Duration = Duration::from_millis(200);
/// What a transfer may run over its time before it is given up.
const GRACE: Duration = Duration::from_secs(3);
/// The counted time a test needs: when the bytes run out sooner, everything moved counts.
const MIN_COUNTED: f64 = 3.0;

/// The way the data goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Down,
    Up,
}

/// The limits of one test: the time of each direction (the warm-up in it), the warm-up that is not
/// counted, and the bytes each direction may move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub time: Duration,
    pub warm_up: Duration,
    pub down_bytes: u64,
    pub up_bytes: u64,
}

impl Limits {
    /// The limits of this PC's test: 8 seconds each way, the first 2 not counted, 1 GB down, 500 MB up.
    pub fn this_pc() -> Self {
        Self {
            time: Duration::from_secs(8),
            warm_up: Duration::from_secs(2),
            down_bytes: 1_000_000_000,
            up_bytes: 500_000_000,
        }
    }

    /// The limits on a metered connection: the same time, but 80 MB down and 20 MB up.
    pub fn metered() -> Self {
        Self {
            down_bytes: 80_000_000,
            up_bytes: 20_000_000,
            ..Self::this_pc()
        }
    }
}

/// Moves data over the internet, in one direction, until the time or the bytes of the limits are
/// used up. The bytes moved are counted into `moved`. Dropping the future stops every request.
#[async_trait]
pub trait Link: Send + Sync + 'static {
    async fn transfer(&self, direction: Direction, limits: Limits, moved: Arc<AtomicU64>);
}

/// Whether the connection of this PC counts its data; None when that is not known.
#[async_trait]
pub trait Metered: Send + Sync + 'static {
    async fn metered(&self) -> Option<bool>;
}

/// What a speed test needs: the link, the answer time, the metered word, the results file (none:
/// the results are kept in memory only) and the limits.
pub struct SpeedConfig {
    pub link: Arc<dyn Link>,
    pub answer: Arc<dyn AnswerProbe>,
    pub metered: Arc<dyn Metered>,
    pub results: Option<PathBuf>,
    pub limits: Limits,
}

struct Shared {
    state: watch::Sender<SpeedTest>,
    watchers: watch::Sender<usize>,
    /// The number of the run that may publish; a start and a stop each take a new one, so a run that
    /// was stopped publishes nothing more, even when its task has not ended yet.
    current: AtomicU64,
    /// The test that runs, if one does.
    run: Mutex<Option<JoinHandle<()>>>,
    results: Mutex<Vec<SpeedResult>>,
    config: SpeedConfig,
}

/// The speed test of this PC, for the devices that watch it.
#[derive(Clone)]
pub struct SpeedService {
    shared: Arc<Shared>,
}

/// One device watching the speed test, until it is dropped. The last one leaving ends a test.
pub struct SpeedWatch {
    shared: Arc<Shared>,
}

impl Drop for SpeedWatch {
    fn drop(&mut self) {
        let mut last = false;
        self.shared.watchers.send_modify(|count| {
            *count = count.saturating_sub(1);
            last = *count == 0;
        });
        if last {
            stop_run(&self.shared);
        }
    }
}

impl SpeedService {
    /// The service with the results of its file, if there is one. Call it inside a tokio runtime
    /// only when a test starts: nothing runs before a device watches.
    pub fn new(config: SpeedConfig) -> Self {
        let saved = config
            .results
            .as_deref()
            .map(results::load)
            .unwrap_or_default();
        let (state, _) = watch::channel(SpeedTest {
            phase: SpeedPhase::Idle as i32,
            last: saved.clone(),
            ..SpeedTest::default()
        });
        let (watchers, _) = watch::channel(0usize);
        Self {
            shared: Arc::new(Shared {
                state,
                watchers,
                current: AtomicU64::new(0),
                run: Mutex::new(None),
                results: Mutex::new(saved),
                config,
            }),
        }
    }

    /// The speed test of this PC: the test server, this PC's answer time and metered word, and the
    /// limits. The last results are kept in `results`, in the data folder; none: in memory only.
    pub fn this_pc(results: Option<PathBuf>) -> Self {
        Self::new(SpeedConfig {
            link: Arc::new(HttpLink::this_pc()),
            answer: Arc::new(crate::network::TcpProbe::this_pc()),
            metered: Arc::new(ThisPcMetered),
            results,
            limits: Limits::this_pc(),
        })
    }

    /// Counts one watching device until the guard is dropped. The first one asks whether the
    /// connection is metered, so that the test says so before it starts.
    pub fn watch(&self) -> SpeedWatch {
        let first = *self.shared.watchers.borrow() == 0;
        self.shared.watchers.send_modify(|count| *count += 1);
        if first {
            let shared = Arc::clone(&self.shared);
            tokio::spawn(async move {
                let metered = shared.config.metered.metered().await.unwrap_or(false);
                shared.state.send_if_modified(|state| {
                    let changed = state.metered != metered;
                    state.metered = metered;
                    changed
                });
            });
        }
        SpeedWatch {
            shared: Arc::clone(&self.shared),
        }
    }

    /// Starts a test, unless one runs (then it is joined). False when nobody watches: nothing is
    /// sent for nobody.
    pub fn start(&self) -> bool {
        if *self.shared.watchers.borrow() == 0 {
            return false;
        }
        let mut run = lock(&self.shared.run);
        if run.as_ref().is_some_and(|task| !task.is_finished()) {
            return true;
        }
        let number = self.shared.current.fetch_add(1, Ordering::SeqCst) + 1;
        *run = Some(tokio::spawn(run_test(Arc::clone(&self.shared), number)));
        true
    }

    /// Ends the test that runs, at once; its requests are dropped and nothing of it is kept.
    pub fn stop(&self) {
        stop_run(&self.shared);
    }

    /// The state as it is now.
    pub fn latest(&self) -> SpeedTest {
        self.shared.state.borrow().clone()
    }

    /// The states as they change.
    pub fn subscribe(&self) -> watch::Receiver<SpeedTest> {
        self.shared.state.subscribe()
    }
}

fn stop_run(shared: &Shared) {
    shared.current.fetch_add(1, Ordering::SeqCst);
    if let Some(task) = lock(&shared.run).take() {
        task.abort();
    }
    shared.state.send_modify(|state| {
        state.phase = SpeedPhase::Idle as i32;
        state.progress = 0.0;
        state.down_mbit = 0.0;
        state.up_mbit = 0.0;
        state.answer_ms = 0.0;
        state.words = String::new();
    });
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Megabits per second of `bytes` moved in `secs`.
fn mbit(bytes: u64, secs: f64) -> f64 {
    if secs <= 0.0 {
        return 0.0;
    }
    bytes as f64 * 8.0 / secs / 1_000_000.0
}

/// One test from its start to its end: the answer time, the download, the upload, the words.
async fn run_test(shared: Arc<Shared>, number: u64) {
    // The test shows at once, with no number of the last test, while the answer is asked.
    publish(&shared, number, |state| {
        state.phase = SpeedPhase::Down as i32;
        state.progress = 0.0;
        state.down_mbit = 0.0;
        state.up_mbit = 0.0;
        state.answer_ms = 0.0;
        state.words = String::new();
    });
    let answer_ms = shared.config.answer.answer_ms().await.unwrap_or(0.0);
    publish(&shared, number, |state| state.answer_ms = answer_ms);
    // A metered connection moves less: the limits are chosen here, by the metered word of this run.
    let metered = shared.config.metered.metered().await == Some(true);
    let limits = if metered {
        Limits::metered()
    } else {
        shared.config.limits
    };
    let warm_up = limits.warm_up.as_secs_f64();
    let down = measure(&shared, number, Direction::Down, limits, metered).await;
    let (down_bytes, down_secs) = result_of(&down, warm_up);
    publish(&shared, number, |state| {
        state.phase = SpeedPhase::Up as i32;
        state.progress = 0.0;
    });
    let up = measure(&shared, number, Direction::Up, limits, metered).await;
    let (up_bytes, up_secs) = result_of(&up, warm_up);
    if down_bytes == 0 || up_bytes == 0 {
        publish(&shared, number, |state| {
            state.phase = SpeedPhase::Failed as i32;
            state.progress = 0.0;
            state.words = FAILED_WORDS.to_string();
        });
        return;
    }
    let down_mbit = mbit(down_bytes, down_secs);
    let up_mbit = mbit(up_bytes, up_secs);
    let result = SpeedResult {
        at_ms: crate::usage::now_ms(),
        down_mbit,
        up_mbit,
        answer_ms,
    };
    let last = {
        let mut list = lock(&shared.results);
        results::push(&mut list, result);
        if let Some(path) = &shared.config.results {
            let _ = results::save(path, &list);
        }
        list.clone()
    };
    publish(&shared, number, |state| {
        state.phase = SpeedPhase::Done as i32;
        state.progress = 1.0;
        state.down_mbit = down_mbit;
        state.up_mbit = up_mbit;
        state.words = words_of(down_mbit, up_mbit).to_string();
        state.last = last.clone();
    });
}

/// The bytes and the seconds that count of one test: the bytes after the warm-up over the time after
/// it. When the bytes ran out less than `MIN_COUNTED` after the warm-up, everything moved counts over
/// all the time. `samples` are (seconds since the start, bytes moved so far), the last one at the end.
pub fn result_of(samples: &[(f64, u64)], warm_up: f64) -> (u64, f64) {
    let Some(&(end_at, end_bytes)) = samples.last() else {
        return (0, 0.0);
    };
    if end_at - warm_up < MIN_COUNTED {
        return (end_bytes, end_at);
    }
    let (at, before) = samples
        .iter()
        .rev()
        .find(|(at, _)| *at <= warm_up)
        .copied()
        .unwrap_or((0.0, 0));
    (end_bytes.saturating_sub(before), end_at - at)
}

/// The Mbit/s of the last second of the samples: the live rate that is shown while a test runs.
fn last_second(samples: &[(f64, u64)]) -> f64 {
    let Some(&(now, bytes)) = samples.last() else {
        return 0.0;
    };
    let (at, before) = samples
        .iter()
        .rev()
        .find(|(at, _)| *at <= now - 1.0)
        .copied()
        .unwrap_or((0.0, 0));
    mbit(bytes.saturating_sub(before), now - at)
}

/// Moves data in one direction and publishes the progress while it does. Returns the samples of the
/// bytes moved (see `result_of`). The progress counts the bytes only on a metered connection.
async fn measure(
    shared: &Shared,
    number: u64,
    direction: Direction,
    limits: Limits,
    metered: bool,
) -> Vec<(f64, u64)> {
    let limit = match direction {
        Direction::Down => limits.down_bytes,
        Direction::Up => limits.up_bytes,
    };
    let moved = Arc::new(AtomicU64::new(0));
    let started = Instant::now();
    let mut samples = vec![(0.0, 0)];
    let mut transfer = shared
        .config
        .link
        .transfer(direction, limits, Arc::clone(&moved));
    let mut ticks = interval(PROGRESS_EVERY);
    // A late tick is not made up at once: a busy PC gets no burst of progress updates.
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let cutoff = sleep(limits.time + GRACE);
    tokio::pin!(cutoff);
    loop {
        tokio::select! {
            () = &mut transfer => break,
            () = &mut cutoff => break,
            _ = ticks.tick() => {
                let elapsed = started.elapsed().as_secs_f64();
                let total = moved.load(Ordering::SeqCst);
                samples.push((elapsed, total));
                let by_time = elapsed / limits.time.as_secs_f64();
                let by_bytes = if metered { total as f64 / limit.max(1) as f64 } else { 0.0 };
                let progress = by_time.max(by_bytes).clamp(0.0, 1.0);
                let rate = last_second(&samples);
                publish(shared, number, |state| {
                    state.progress = progress;
                    match direction {
                        Direction::Down => state.down_mbit = rate,
                        Direction::Up => state.up_mbit = rate,
                    }
                });
            }
        }
    }
    samples.push((
        started.elapsed().as_secs_f64(),
        moved.load(Ordering::SeqCst),
    ));
    samples
}

/// Publishes a change, when run `number` is still the current one: a stopped run changes nothing.
fn publish(shared: &Shared, number: u64, change: impl FnOnce(&mut SpeedTest)) {
    shared.state.send_if_modified(|state| {
        if shared.current.load(Ordering::SeqCst) != number {
            return false;
        }
        change(state);
        true
    });
}
