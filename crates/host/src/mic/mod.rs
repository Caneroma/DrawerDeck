//! The PC's mic level for the mic buttons (STREAM_MIC_LEVEL). The mic is opened only
//! while a device watches the level, a button that shows it exists and the mic is not
//! muted. Only the level leaves this module, never the sound.

pub mod adapter;
pub mod level;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod pretend;
#[cfg(test)]
mod tests;
#[cfg(windows)]
pub mod windows;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::watch;
use tokio::time::{Instant, sleep, sleep_until};

use crate::macros::{MacroDefinition, MacroService, StateProbes};
use crate::media::mute::Side;

/// How often the mute, the buttons and the default mic are looked at while watched.
pub const POLL: Duration = Duration::from_secs(1);
/// A mic that gives no level for this long is let go, and tried again.
pub const SILENT: Duration = Duration::from_secs(2);

/// The client and the stream name that the mic level's recording has on the sound server: the
/// programs that use a mic leave it out, since DrawerDeck is not one of them.
pub const CLIENT_NAME: &str = "DrawerDeck";
pub const STREAM_NAME: &str = "Mic level";

/// A mic that is not read: this PC has no way to read its mic yet, or none to read.
pub struct NoMic;

#[async_trait]
impl MicSource for NoMic {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        None
    }
}

/// The mic of this PC, as the levels read it.
pub fn platform_source() -> Arc<dyn MicSource> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(linux::ParecSource)
    }
    #[cfg(windows)]
    {
        Arc::new(windows::WasapiSource)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        Arc::new(NoMic)
    }
}

/// Opens the PC's mic for its levels.
#[async_trait]
pub trait MicSource: Send + Sync + 'static {
    /// The mic opened for levels; None when it cannot be opened now.
    async fn open(&self) -> Option<Box<dyn Recording>>;
}

/// An open mic. Its reads are cancel-safe: a read that is dropped loses nothing.
#[async_trait]
pub trait Recording: Send {
    /// The level of the next window; None when the recording has ended or cannot go on.
    async fn next_level(&mut self) -> Option<f64>;

    /// Whether the recording may go on; false when the default mic changed.
    async fn still_wanted(&mut self) -> bool {
        true
    }

    /// Ends the recording and waits until it is gone.
    async fn end(self: Box<Self>);
}

struct Shared {
    watchers: watch::Sender<usize>,
    level: watch::Sender<Option<f64>>,
    /// How often the driver went round its loop; a test looks at it.
    #[cfg(test)]
    wakes: std::sync::atomic::AtomicUsize,
}

impl Shared {
    /// Sends a level only when it is news: set, unset, or moved by 0.02 or more.
    fn publish(&self, level: Option<f64>) {
        self.level.send_if_modified(|current| {
            if level::is_news(*current, level) {
                *current = level;
                true
            } else {
                false
            }
        });
    }
}

/// The mic level of this PC: watched by the devices, read from the mic while it is wanted.
#[derive(Clone)]
pub struct MicService {
    shared: Arc<Shared>,
}

/// One device watching the level, until it is dropped.
pub struct MicWatch {
    shared: Arc<Shared>,
}

impl Drop for MicWatch {
    fn drop(&mut self) {
        self.shared
            .watchers
            .send_modify(|count| *count = count.saturating_sub(1));
    }
}

impl MicService {
    /// Starts the service. Call it inside a tokio runtime.
    pub fn start(
        probes: Arc<dyn StateProbes>,
        source: Arc<dyn MicSource>,
        macros: MacroService,
    ) -> Self {
        let (watchers, _) = watch::channel(0usize);
        let (level, _) = watch::channel(None);
        let shared = Arc::new(Shared {
            watchers,
            level,
            #[cfg(test)]
            wakes: std::sync::atomic::AtomicUsize::new(0),
        });
        tokio::spawn(drive(Arc::clone(&shared), probes, source, macros));
        Self { shared }
    }

    /// Counts one device that watches the level, until the guard is dropped.
    pub fn watch(&self) -> MicWatch {
        self.shared.watchers.send_modify(|count| *count += 1);
        MicWatch {
            shared: Arc::clone(&self.shared),
        }
    }

    /// How often the driver went round its loop so far.
    #[cfg(test)]
    pub(crate) fn wakes(&self) -> usize {
        self.shared.wakes.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The latest level: none when it is unset.
    pub fn subscribe(&self) -> watch::Receiver<Option<f64>> {
        self.shared.level.subscribe()
    }
}

/// Whether an open mic stays open: `same_default` is whether the default mic is still the one
/// opened (None when that cannot be told: the caller says what that means), `bluetooth` whether
/// its adapter is Bluetooth (or cannot be read), and `others_record` whether another program
/// records from it (None when that cannot be read). A Bluetooth mic stays only while another
/// program records from it, so that its sound is not lowered for nothing.
pub fn keeps(same_default: Option<bool>, bluetooth: bool, others_record: Option<bool>) -> bool {
    if same_default == Some(false) {
        return false;
    }
    !bluetooth || others_record == Some(true)
}

/// When the next try to open the mic is, after a refusal or a silence: 2 s after the first, then
/// 5 s every time after that. A call that starts later is heard within 5 s.
fn retry_wait(failures: &mut u32) -> Duration {
    let wait = match *failures {
        0 => 2,
        _ => 5,
    };
    *failures = failures.saturating_add(1);
    Duration::from_secs(wait)
}

async fn shows_a_button(macros: &MacroService) -> bool {
    macros
        .definitions()
        .iter()
        .filter(|definition| definition.allowed)
        .any(MacroDefinition::shows_mic_level)
}

enum Next {
    Recheck,
    Timer,
    Level(Option<f64>),
}

async fn drive(
    shared: Arc<Shared>,
    probes: Arc<dyn StateProbes>,
    source: Arc<dyn MicSource>,
    macros: MacroService,
) {
    let mut watchers = shared.watchers.subscribe();
    let mut last_count = 0usize;
    let mut checked_at: Option<Instant> = None;
    let mut wanted = false;
    let mut recording: Option<Box<dyn Recording>> = None;
    let mut heard_at = Instant::now();
    let mut retry_at: Option<Instant> = None;
    let mut failures = 0u32;
    loop {
        #[cfg(test)]
        shared
            .wakes
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let count = *watchers.borrow_and_update();
        if count == 0 {
            // Nobody watches: nothing is asked, and nothing wakes up until a device does.
            if let Some(open) = recording.take() {
                open.end().await;
            }
            shared.publish(None);
            retry_at = None;
            failures = 0;
            checked_at = None;
            last_count = 0;
            wanted = false;
            if watchers.changed().await.is_err() {
                return;
            }
            continue;
        }
        let due = checked_at.is_none_or(|at| at.elapsed() >= POLL) || count != last_count;
        if due {
            last_count = count;
            checked_at = Some(Instant::now());
            wanted =
                shows_a_button(&macros).await && probes.muted(Side::Mic, None).await == Some(false);
            if !wanted {
                if let Some(open) = recording.take() {
                    open.end().await;
                }
                shared.publish(None);
                retry_at = None;
                failures = 0;
            }
        }
        if !wanted {
            tokio::select! {
                _ = watchers.changed() => {}
                _ = sleep(POLL) => {}
            }
            continue;
        }
        if recording.is_none() {
            if let Some(at) = retry_at.filter(|at| Instant::now() < *at) {
                tokio::select! {
                    _ = watchers.changed() => {}
                    _ = sleep_until(at) => {}
                }
                continue;
            }
            match source.open().await {
                Some(open) => {
                    recording = Some(open);
                    retry_at = None;
                    heard_at = Instant::now();
                }
                None => {
                    shared.publish(None);
                    retry_at = Some(Instant::now() + retry_wait(&mut failures));
                    continue;
                }
            }
        }
        let poll_at = checked_at.map_or_else(Instant::now, |at| at + POLL);
        let silent_at = heard_at + SILENT;
        let Some(open) = recording.as_mut() else {
            continue;
        };
        let next = tokio::select! {
            biased;
            _ = watchers.changed() => Next::Recheck,
            _ = sleep_until(poll_at.min(silent_at)) => Next::Timer,
            level = open.next_level() => Next::Level(level),
        };
        match next {
            Next::Recheck => {}
            Next::Timer => {
                if Instant::now() >= silent_at {
                    if let Some(open) = recording.take() {
                        open.end().await;
                    }
                    shared.publish(None);
                    retry_at = Some(Instant::now() + retry_wait(&mut failures));
                } else if let Some(open) = recording.as_mut()
                    && !open.still_wanted().await
                {
                    if let Some(open) = recording.take() {
                        open.end().await;
                    }
                    shared.publish(None);
                    retry_at = None;
                }
            }
            Next::Level(Some(level)) => {
                heard_at = Instant::now();
                failures = 0;
                shared.publish(Some(level));
            }
            Next::Level(None) => {
                if let Some(open) = recording.take() {
                    open.end().await;
                }
                shared.publish(None);
                retry_at = Some(Instant::now() + retry_wait(&mut failures));
            }
        }
    }
}
