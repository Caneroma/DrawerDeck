//! Decks that follow a program: which deck goes with the program in front on this PC. A
//! program is named as the programs list writes it; its command is found there. One service
//! looks at the front for all devices and the window together, and only while a deck follows.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::DeckProgram;
use tokio::sync::watch;
use tokio::time::{Instant, sleep, sleep_until};

use crate::layout::{LayoutError, LayoutStore};
use crate::macros::KeysTo;
use crate::macros::program_keys::{self, InFront};
use crate::on_air::until_nobody;
use crate::programs::{self, Program};

/// The longest wait between two looks at the program in front.
pub const FRONT_EVERY: Duration = Duration::from_secs(1);
/// A change is told this long after it was last seen, so that a pass through other windows is told once.
const SETTLE: Duration = Duration::from_millis(300);
/// How long the list of this PC's programs is kept before it is read again.
const PROGRAMS_EVERY: Duration = Duration::from_secs(30);
/// The waits before a feed is loaded again: after the first failure, the second, then every later one.
const RELOAD_AFTER: [Duration; 3] = [
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(30),
];

/// For `--dev`: the program (by its name) a pretended PC has in front. None: the PC is asked.
static PRETEND: Mutex<Option<String>> = Mutex::new(None);
/// The programs of this PC, read at most every `PROGRAMS_EVERY`.
static PROGRAMS: Mutex<Option<(Instant, Arc<Vec<Program>>)>> = Mutex::new(None);

/// The front program of a PC as the follows see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Front {
    /// DrawerDeck's own window is in front: no change, the deck stays.
    Own,
    /// A followed program is in front: its deck.
    Followed(DeckProgram),
    /// Another program is in front, or the PC cannot tell: no deck goes with it.
    Other,
}

/// One look at the front of the PC: the process in front (None: no window), nothing new, or a
/// feed that is lost and has to be loaded again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Same,
    Pid(Option<u32>),
    Lost,
}

/// Where the process in front of this PC comes from.
#[async_trait]
pub trait FrontSource: Send + Sync + 'static {
    /// Starts a feed of the front; None when the feed cannot start now.
    async fn start(&self) -> Option<Box<dyn FrontFeed>>;
}

/// A running feed of the front, until it is stopped.
#[async_trait]
pub trait FrontFeed: Send {
    /// The next look. It comes within `FRONT_EVERY`, or at once when the front changes.
    async fn next(&mut self) -> Look;
    /// Ends the feed on the PC.
    async fn stop(self: Box<Self>);
}

pub fn pretend_front(program: Option<String>) {
    *PRETEND.lock().unwrap_or_else(PoisonError::into_inner) = program;
}

fn pretended() -> Option<String> {
    PRETEND
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Whether this PC tells which program is in front. The window's sentence depends on it.
pub fn front_known() -> bool {
    pretended().is_some() || program_keys::this_pc_front().is_some()
}

/// Makes `deck` follow `program` (a name as the programs list writes it), saved in the layout
/// file. Returns the deck the program left, when it followed another one.
pub fn set(layout: &LayoutStore, deck: &str, program: &str) -> Result<Option<String>, LayoutError> {
    layout.set_follow(deck, program)
}

/// This PC's programs, read again only after `PROGRAMS_EVERY`.
async fn known_programs() -> Arc<Vec<Program>> {
    {
        let guard = PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, list)) = guard.as_ref()
            && at.elapsed() < PROGRAMS_EVERY
        {
            return Arc::clone(list);
        }
    }
    let list = Arc::new(
        tokio::task::spawn_blocking(programs::without_icons)
            .await
            .unwrap_or_default(),
    );
    *PROGRAMS.lock().unwrap_or_else(PoisonError::into_inner) =
        Some((Instant::now(), Arc::clone(&list)));
    list
}

/// The front as the follows see it, for the process `pid` in front (None: no window).
async fn front_of(follows: &[DeckProgram], pid: Option<u32>) -> Front {
    if follows.is_empty() {
        return Front::Other;
    }
    if let Some(name) = pretended() {
        return match follows.iter().find(|follow| follow.program == name) {
            Some(found) => Front::Followed(found.clone()),
            None => Front::Other,
        };
    }
    let Some(pid) = pid else {
        return Front::Other;
    };
    let list = known_programs().await;
    let found: Vec<(usize, KeysTo)> = follows
        .iter()
        .enumerate()
        .filter_map(|(index, follow)| {
            list.iter()
                .find(|program| program.name == follow.program)
                .map(|program| {
                    (
                        index,
                        KeysTo {
                            command: program.command.clone(),
                            args: program.args.clone(),
                        },
                    )
                })
        })
        .collect();
    if found.is_empty() {
        return Front::Other;
    }
    let candidates: Vec<KeysTo> = found.iter().map(|(_, to)| to.clone()).collect();
    match program_keys::in_front_pid(pid, &candidates).await {
        Some(InFront::Own) => Front::Own,
        Some(InFront::Candidate(index)) => Front::Followed(follows[found[index].0].clone()),
        None => Front::Other,
    }
}

/// What is in front now, read once from this PC's desk. The service reads it by its feed instead.
pub async fn front_now(follows: &[DeckProgram]) -> Front {
    let pid = match (pretended(), program_keys::this_pc_desk()) {
        (None, Some(desk)) => desk.front().await.ok().flatten().map(|window| window.pid),
        _ => None,
    };
    front_of(follows, pid).await
}

/// The front of this PC, read while a device or the window watches. One feed serves everybody.
#[derive(Clone)]
pub struct FrontService {
    shared: Arc<Shared>,
}

/// One watcher of the front, until it is dropped.
pub struct FrontWatch {
    shared: Arc<Shared>,
}

struct Shared {
    /// None until the first look; the state is sent only when it changes.
    state: watch::Sender<Option<Front>>,
    watchers: watch::Sender<usize>,
    /// Whether a driver runs; set and cleared under this lock, as the on-air one's is.
    running: Mutex<bool>,
    /// None where the PC does not tell the front.
    source: Option<Arc<dyn FrontSource>>,
    layout: Arc<LayoutStore>,
}

impl Drop for FrontWatch {
    fn drop(&mut self) {
        self.shared
            .watchers
            .send_modify(|count| *count = count.saturating_sub(1));
    }
}

impl FrontService {
    /// The service that reads the front with `source`. Nothing is read until a watcher comes.
    pub fn new(source: Option<Arc<dyn FrontSource>>, layout: Arc<LayoutStore>) -> Self {
        let (state, _) = watch::channel(None);
        let (watchers, _) = watch::channel(0usize);
        Self {
            shared: Arc::new(Shared {
                state,
                watchers,
                running: Mutex::new(false),
                source,
                layout,
            }),
        }
    }

    /// Counts one watcher until the guard is dropped. The first one starts the driver.
    pub fn watch(&self) -> FrontWatch {
        let mut running = lock(&self.shared.running);
        self.shared.watchers.send_modify(|count| *count += 1);
        if !*running {
            *running = true;
            tokio::spawn(drive(Arc::clone(&self.shared)));
        }
        FrontWatch {
            shared: Arc::clone(&self.shared),
        }
    }

    /// The states as they change; None until the first look.
    pub fn subscribe(&self) -> watch::Receiver<Option<Front>> {
        self.shared.state.subscribe()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Looks while somebody watches; ends with the last watcher.
async fn drive(shared: Arc<Shared>) {
    let mut watchers = shared.watchers.subscribe();
    loop {
        look_while_watched(&shared, &mut watchers).await;
        shared.state.send_replace(None);
        let mut running = lock(&shared.running);
        if *watchers.borrow() == 0 {
            *running = false;
            return;
        }
    }
}

/// Runs feeds while somebody watches and a deck follows; loads a lost feed again after a wait.
async fn look_while_watched(shared: &Shared, watchers: &mut watch::Receiver<usize>) {
    let mut failures = 0usize;
    while *watchers.borrow() > 0 {
        let follows = shared.layout.follows();
        let source = match &shared.source {
            Some(source) if !follows.is_empty() && pretended().is_none() => Arc::clone(source),
            _ => {
                publish(shared, None).await;
                pause(watchers, FRONT_EVERY).await;
                continue;
            }
        };
        let lost = match source.start().await {
            Some(mut feed) => {
                let lost = run_feed(shared, watchers, feed.as_mut(), &mut failures).await;
                feed.stop().await;
                lost
            }
            None => true,
        };
        if lost {
            failures += 1;
            pause(
                watchers,
                RELOAD_AFTER[(failures - 1).min(RELOAD_AFTER.len() - 1)],
            )
            .await;
        }
    }
}

/// Follows one feed. True when it was lost; false when nobody watches any more or no deck follows.
async fn run_feed(
    shared: &Shared,
    watchers: &mut watch::Receiver<usize>,
    feed: &mut dyn FrontFeed,
    failures: &mut usize,
) -> bool {
    let mut seen: Option<Option<u32>> = None;
    let mut settle_at: Option<Instant> = None;
    loop {
        if shared.layout.follows().is_empty() {
            return false;
        }
        tokio::select! {
            biased;
            () = until_nobody(watchers) => return false,
            () = settled(settle_at) => {
                settle_at = None;
                publish(shared, seen.flatten()).await;
            }
            look = feed.next() => match look {
                Look::Lost => return true,
                Look::Same => {
                    if let Some(pid) = seen {
                        publish(shared, pid).await;
                    }
                }
                Look::Pid(pid) => {
                    *failures = 0;
                    if seen != Some(pid) {
                        // The first look is told at once; a later change waits for SETTLE.
                        let wait = if seen.is_some() { SETTLE } else { Duration::ZERO };
                        settle_at = Some(Instant::now() + wait);
                        seen = Some(pid);
                    }
                }
            }
        }
    }
}

/// Waits until `at`, or never when there is no change to tell.
async fn settled(at: Option<Instant>) {
    match at {
        Some(at) => sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Waits `for_how_long`, or until nobody watches any more.
async fn pause(watchers: &mut watch::Receiver<usize>, for_how_long: Duration) {
    tokio::select! {
        biased;
        () = until_nobody(watchers) => {}
        () = sleep(for_how_long) => {}
    }
}

/// Tells the front for the process `pid`; a state that is the same as before is not sent again.
async fn publish(shared: &Shared, pid: Option<u32>) {
    let next = Some(front_of(&shared.layout.follows(), pid).await);
    shared.state.send_if_modified(|current| {
        if *current == next {
            false
        } else {
            *current = next;
            true
        }
    });
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    /// A source that counts its feeds and stops, and gives the looks the test queues.
    #[derive(Clone, Default)]
    struct Fake {
        starts: Arc<AtomicUsize>,
        stops: Arc<AtomicUsize>,
        looks: Arc<Mutex<VecDeque<Look>>>,
    }

    struct FakeFeed(Fake);

    #[async_trait]
    impl FrontSource for Fake {
        async fn start(&self) -> Option<Box<dyn FrontFeed>> {
            self.starts.fetch_add(1, Ordering::SeqCst);
            Some(Box::new(FakeFeed(self.clone())))
        }
    }

    #[async_trait]
    impl FrontFeed for FakeFeed {
        async fn next(&mut self) -> Look {
            let queued = self.0.looks.lock().unwrap().pop_front();
            match queued {
                Some(look) => look,
                None => {
                    sleep(FRONT_EVERY).await;
                    Look::Same
                }
            }
        }

        async fn stop(self: Box<Self>) {
            self.0.stops.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn layout(follows: &[&str]) -> (tempfile::TempDir, Arc<LayoutStore>) {
        let dir = tempfile::tempdir().expect("a temp dir");
        let store = LayoutStore::load(dir.path().join("layout.toml"));
        for program in follows {
            store.set_follow("obs", program).expect("a follow");
        }
        (dir, Arc::new(store))
    }

    #[tokio::test(start_paused = true)]
    async fn two_devices_share_one_feed_and_the_last_one_ends_it() {
        let (_dir, layout) = layout(&["Quiet Program"]);
        let fake = Fake::default();
        let service = FrontService::new(Some(Arc::new(fake.clone())), layout);
        let first = service.watch();
        let second = service.watch();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(fake.starts.load(Ordering::SeqCst), 1);
        drop(first);
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(fake.stops.load(Ordering::SeqCst), 0);
        drop(second);
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(fake.stops.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn without_a_follow_no_feed_runs_and_the_state_is_other() {
        let (_dir, layout) = layout(&[]);
        let fake = Fake::default();
        let service = FrontService::new(Some(Arc::new(fake.clone())), layout);
        let mut state = service.subscribe();
        let _watch = service.watch();
        state.changed().await.expect("a state");
        assert_eq!(*state.borrow(), Some(Front::Other));
        assert_eq!(fake.starts.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_lost_feed_is_loaded_again_after_five_seconds() {
        let (_dir, layout) = layout(&["Quiet Program"]);
        let fake = Fake::default();
        fake.looks.lock().unwrap().push_back(Look::Lost);
        let service = FrontService::new(Some(Arc::new(fake.clone())), layout);
        let _watch = service.watch();
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert_eq!(fake.starts.load(Ordering::SeqCst), 1);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(fake.starts.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pc_that_does_not_tell_the_front_gives_other_and_no_feed() {
        let (_dir, layout) = layout(&["Quiet Program"]);
        let service = FrontService::new(None, layout);
        let mut state = service.subscribe();
        let _watch = service.watch();
        state.changed().await.expect("a state");
        assert_eq!(*state.borrow(), Some(Front::Other));
    }
}
