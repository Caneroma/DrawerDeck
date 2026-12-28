//! The chat reader. It runs while at least one connection watches the chats, reads
//! every program once every 2 s, and publishes the list. The programs are asked side
//! by side, each by a loop of its own with its own time limit: a slow or broken
//! program holds up no other program and no other stream. The list is dropped when
//! nobody looks.

use std::future::poll_fn;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::antigravity::AntigravitySource;
use super::claude::ClaudeSource;
use super::opencode::OpenCodeSource;
use super::pretend::pretend_sources;
use super::source::{ChatSource, Locations, Seen};
use super::tracker::{ChatView, KEPT_WHILE_FAILING, Tracker};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// How long after its last read each program is read again while somebody watches.
pub const READ_EVERY: Duration = Duration::from_secs(2);
/// The most time one program's read may take; each command has its own limit.
const SOURCE_LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub struct ChatService {
    inner: Arc<Inner>,
}

struct Inner {
    sources: Vec<Arc<dyn ChatSource>>,
    tracker: Mutex<Tracker>,
    views: watch::Sender<Vec<ChatView>>,
    watchers: WatcherCount,
    /// Which loops run; checked and changed together with `watchers`.
    reader: Mutex<Reader>,
    /// Wakes the loops when the last watcher goes, so that they stop soon.
    nudge: Notify,
    /// The programs that are off: not read, and none of their chats is shown.
    off: Mutex<Vec<&'static str>>,
    /// The chats Codex's hook reports, on this PC only.
    codex: Option<Arc<super::codex::CodexBook>>,
}

/// What one turn of a program's loop did.
enum Turn {
    /// The program is off: it was not read, and its chats are forgotten.
    Off,
    /// A read, which failed when it is None.
    Read(Option<Vec<Seen>>),
}

struct Reader {
    /// Whether each program has its loop, in the order of the sources: never two.
    running: Vec<bool>,
    /// When the last watcher went, until somebody watches again.
    unwatched_since: Option<Instant>,
}

/// One watcher of the chats: the list as the reader publishes it, for as long as
/// this is held. The last one going stops the reader.
pub struct ChatWatch {
    inner: Arc<Inner>,
    guard: Option<WatcherGuard>,
    pub views: watch::Receiver<Vec<ChatView>>,
}

impl Drop for ChatWatch {
    fn drop(&mut self) {
        // The count goes down first, so that the loops see that nobody is left.
        self.guard.take();
        let mut reader = lock(&self.inner.reader);
        // While somebody else still watches, no program is read out of turn.
        if *self.inner.watchers.borrow() == 0 {
            reader.unwatched_since = Some(Instant::now());
            self.inner.nudge.notify_waiters();
        }
    }
}

impl ChatService {
    pub fn new(sources: Vec<Arc<dyn ChatSource>>) -> Self {
        Self::build(sources, None)
    }

    fn build(
        sources: Vec<Arc<dyn ChatSource>>,
        codex: Option<Arc<super::codex::CodexBook>>,
    ) -> Self {
        let (views, _) = watch::channel(Vec::new());
        let reader = Reader {
            running: vec![false; sources.len()],
            unwatched_since: None,
        };
        Self {
            inner: Arc::new(Inner {
                sources,
                tracker: Mutex::new(Tracker::default()),
                views,
                watchers: new_watcher_count(),
                reader: Mutex::new(reader),
                nudge: Notify::new(),
                off: Mutex::new(Vec::new()),
                codex,
            }),
        }
    }

    /// The programs of this PC. Codex's chats are the book the Codex hook writes to.
    pub fn system() -> Self {
        let locations = Locations::system();
        let book = super::codex::CodexBook::new();
        Self::build(
            vec![
                Arc::new(ClaudeSource::new(locations.clone())),
                Arc::new(super::codex::CodexSource::new(
                    locations.clone(),
                    Arc::clone(&book),
                )),
                Arc::new(OpenCodeSource::new(locations.clone())),
                Arc::new(AntigravitySource::new(locations)),
            ],
            Some(book),
        )
    }

    /// The book the Codex hook writes to, on a PC with the programs.
    pub fn codex_book(&self) -> Option<Arc<super::codex::CodexBook>> {
        self.inner.codex.clone()
    }

    /// The pretended programs of a dev host.
    pub fn pretend() -> Self {
        Self::new(pretend_sources())
    }

    /// Whether any of the programs reads this PC. A dev host's never does.
    pub fn reads_this_pc(&self) -> bool {
        self.inner
            .sources
            .iter()
            .any(|source| source.reads_this_pc())
    }

    /// The programs that are on this PC, by name. No chat is read.
    pub fn installed_programs(&self) -> Vec<&'static str> {
        self.inner
            .sources
            .iter()
            .filter(|source| source.installed())
            .map(|source| source.program())
            .collect()
    }

    /// The programs that are off now, by name.
    pub fn off_programs(&self) -> Vec<&'static str> {
        lock(&self.inner.off).clone()
    }

    /// Sets the programs that are off, by name. An off program is not read and its chats
    /// leave the list at once; a program that is on again is read again at once.
    pub fn set_off(&self, programs: Vec<&'static str>) {
        *lock(&self.inner.off) = programs;
        self.inner.nudge.notify_waiters();
    }

    /// How many watches of the chats are held now.
    pub fn watchers(&self) -> usize {
        *self.inner.watchers.borrow()
    }

    /// The chats shown now, as the last read left them. Empty while nobody watches.
    pub fn latest(&self) -> Vec<ChatView> {
        self.inner.views.borrow().clone()
    }

    /// The title of a Claude Code chat by its session id, for the asks. The id never leaves the PC.
    pub fn title_of_session(&self, session: &str) -> Option<String> {
        lock(&self.inner.tracker).title_of(super::claude::PROGRAM, session)
    }

    /// Watches the chats. One loop per program runs while any watch is held.
    pub fn watch(&self) -> ChatWatch {
        let guard = WatcherGuard::acquire(&self.inner.watchers);
        let stopped: Vec<usize> = {
            let mut reader = lock(&self.inner.reader);
            // A list kept from before a real pause is not shown as new. Up to as
            // long as a list is kept while reads fail, it still stands.
            let paused = reader
                .unwatched_since
                .take()
                .is_some_and(|since| since.elapsed() >= KEPT_WHILE_FAILING);
            if paused {
                lock(&self.inner.tracker).paused();
            }
            if paused || !reader.running.contains(&true) {
                self.inner.views.send_replace(Vec::new());
            }
            // Some loops may have ended while others were still in a read.
            reader
                .running
                .iter_mut()
                .enumerate()
                .filter_map(|(index, running)| (!std::mem::replace(running, true)).then_some(index))
                .collect()
        };
        for index in stopped {
            tokio::spawn(run_source(Arc::clone(&self.inner), index));
        }
        ChatWatch {
            inner: Arc::clone(&self.inner),
            guard: Some(guard),
            views: self.inner.views.subscribe(),
        }
    }
}

/// Reads one program again and again while somebody watches. Each read is published
/// as soon as it lands; the next one is 2 s after it. A program that hangs holds up
/// only itself. Each turn also ends the chats whose time is over, of every program,
/// so that they leave while their own program cannot be read.
async fn run_source(inner: Arc<Inner>, index: usize) {
    let source = Arc::clone(&inner.sources[index]);
    let program = source.program();
    loop {
        if !keep_reading(&inner, index) {
            return;
        }
        let turn = if is_off(&inner, program) {
            Turn::Off
        } else {
            Turn::Read(read_once(source.as_ref()).await)
        };
        let now = Instant::now();
        let unix_ms = unix_ms();
        {
            let mut tracker = lock(&inner.tracker);
            // Switched off during a read: its chats still leave, and nothing is applied.
            match turn {
                Turn::Read(_) if is_off(&inner, program) => tracker.forget(program),
                Turn::Off => tracker.forget(program),
                Turn::Read(Some(seen)) => tracker.apply(program, &seen, now, unix_ms),
                Turn::Read(None) => tracker.failed(program, now, unix_ms),
            }
            tracker.expire(now);
            let views = tracker.views();
            // Published under the lock: a list built earlier never replaces this one.
            inner.views.send_if_modified(|current| {
                if *current == views {
                    false
                } else {
                    *current = views;
                    true
                }
            });
        }
        tokio::select! {
            () = tokio::time::sleep(READ_EVERY) => {}
            () = inner.nudge.notified() => {}
        }
    }
}

/// One read of a program. None when it fails, takes too long or panics: a panic
/// must not end the program's loop, or its chats would stay as they are.
async fn read_once(source: &dyn ChatSource) -> Option<Vec<Seen>> {
    let mut read = source.read();
    let unbroken = poll_fn(|context| {
        catch_unwind(AssertUnwindSafe(|| read.as_mut().poll(context))).unwrap_or(Poll::Ready(None))
    });
    tokio::time::timeout(SOURCE_LIMIT, unbroken)
        .await
        .ok()
        .flatten()
}

fn is_off(inner: &Inner, program: &str) -> bool {
    lock(&inner.off).contains(&program)
}

/// Whether a loop goes on. The last loop to stop empties the list: nobody looks now.
fn keep_reading(inner: &Inner, index: usize) -> bool {
    let mut reader = lock(&inner.reader);
    if *inner.watchers.borrow() > 0 {
        return true;
    }
    reader.running[index] = false;
    if !reader.running.contains(&true) {
        inner.views.send_replace(Vec::new());
    }
    false
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "service_life_tests.rs"]
mod life_tests;
