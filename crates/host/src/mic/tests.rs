//! The mic level service with fake sources and a fake PC: nothing real is opened.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::mpsc;

use super::{MicService, MicSource, Recording};
use crate::macros::{MacroRegistry, MacroService, MacroSettings, StateProbes};
use crate::media::mute::Side;

/// A pretended mic: counts its opens, closes and attempts; its levels are fed by the test.
#[derive(Default)]
struct Fake {
    attempts: AtomicUsize,
    opens: AtomicUsize,
    closes: AtomicUsize,
    refuse: AtomicBool,
    same_default: AtomicBool,
    levels: tokio::sync::Mutex<Option<mpsc::UnboundedReceiver<Option<f64>>>>,
}

struct Source(Arc<Fake>);

#[async_trait]
impl MicSource for Source {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        let fake = &self.0;
        fake.attempts.fetch_add(1, Ordering::SeqCst);
        if fake.refuse.load(Ordering::SeqCst) {
            return None;
        }
        fake.opens.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(FakeRecording {
            fake: Arc::clone(fake),
        }))
    }
}

struct FakeRecording {
    fake: Arc<Fake>,
}

#[async_trait]
impl Recording for FakeRecording {
    async fn next_level(&mut self) -> Option<f64> {
        let mut levels = self.fake.levels.lock().await;
        let rx = levels.as_mut()?;
        rx.recv().await.flatten()
    }

    async fn still_wanted(&mut self) -> bool {
        self.fake.same_default.load(Ordering::SeqCst)
    }

    async fn end(self: Box<Self>) {
        self.fake.closes.fetch_add(1, Ordering::SeqCst);
    }
}

/// The PC's mute of the mic, set by the test.
struct Probes {
    muted: Mutex<Option<bool>>,
    asked: AtomicUsize,
}

#[async_trait]
impl StateProbes for Probes {
    async fn muted(&self, side: Side, _device: Option<String>) -> Option<bool> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        match side {
            Side::Mic => *self.muted.lock().unwrap(),
            Side::Sound => None,
        }
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, _programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        None
    }
}

const WITH_BUTTON: &str = "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n";
const WITHOUT_BUTTON: &str =
    "[[macros]]\nid = \"run\"\nlabel = \"Run\"\nkind = \"command\"\ncommand = \"tool\"\n";

struct Rig {
    service: MicService,
    fake: Arc<Fake>,
    probes: Arc<Probes>,
    feed: mpsc::UnboundedSender<Option<f64>>,
}

fn rig(text: &str, muted: Option<bool>) -> Rig {
    let (feed, levels) = mpsc::unbounded_channel();
    let fake = Arc::new(Fake {
        same_default: AtomicBool::new(true),
        levels: tokio::sync::Mutex::new(Some(levels)),
        ..Fake::default()
    });
    let probes = Arc::new(Probes {
        muted: Mutex::new(muted),
        asked: AtomicUsize::new(0),
    });
    let macros = MacroService::new(
        MacroRegistry::from_toml(text).expect("valid macros"),
        MacroSettings::default(),
    );
    let service = MicService::start(
        Arc::clone(&probes) as Arc<dyn StateProbes>,
        Arc::new(Source(Arc::clone(&fake))) as Arc<dyn MicSource>,
        macros,
    );
    Rig {
        service,
        fake,
        probes,
        feed,
    }
}

async fn settle(by: Duration) {
    tokio::time::sleep(by).await;
}

#[tokio::test(start_paused = true)]
async fn nothing_is_opened_while_nobody_watches() {
    let rig = rig(WITH_BUTTON, Some(false));
    settle(Duration::from_secs(3)).await;
    assert_eq!(rig.fake.attempts.load(Ordering::SeqCst), 0);
    assert_eq!(*rig.service.subscribe().borrow(), None);
}

#[tokio::test(start_paused = true)]
async fn a_watched_open_mic_with_a_button_gives_its_levels() {
    let rig = rig(WITH_BUTTON, Some(false));
    let _watch = rig.service.watch();
    let mut levels = rig.service.subscribe();
    settle(Duration::from_millis(50)).await;
    assert_eq!(rig.fake.opens.load(Ordering::SeqCst), 1);
    rig.feed.send(Some(0.4)).unwrap();
    levels.changed().await.unwrap();
    assert_eq!(*levels.borrow(), Some(0.4));
}

#[tokio::test(start_paused = true)]
async fn no_button_that_shows_the_mic_level_means_nothing_is_opened() {
    let rig = rig(WITHOUT_BUTTON, Some(false));
    let _watch = rig.service.watch();
    settle(Duration::from_secs(3)).await;
    assert_eq!(rig.fake.attempts.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn a_muted_mic_is_not_opened() {
    let rig = rig(WITH_BUTTON, Some(true));
    let _watch = rig.service.watch();
    settle(Duration::from_secs(3)).await;
    assert_eq!(rig.fake.attempts.load(Ordering::SeqCst), 0);
    assert_eq!(*rig.service.subscribe().borrow(), None);
}

#[tokio::test(start_paused = true)]
async fn an_unknown_mute_is_not_opened() {
    let rig = rig(WITH_BUTTON, None);
    let _watch = rig.service.watch();
    settle(Duration::from_secs(3)).await;
    assert_eq!(rig.fake.attempts.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn muting_the_mic_closes_it_at_once_and_unsets_the_level() {
    let rig = rig(WITH_BUTTON, Some(false));
    let _watch = rig.service.watch();
    let mut levels = rig.service.subscribe();
    settle(Duration::from_millis(50)).await;
    rig.feed.send(Some(0.6)).unwrap();
    levels.changed().await.unwrap();
    *rig.probes.muted.lock().unwrap() = Some(true);
    settle(Duration::from_millis(1500)).await;
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 1);
    assert_eq!(*levels.borrow(), None);
}

#[tokio::test(start_paused = true)]
async fn the_last_watcher_gone_closes_the_mic_at_once() {
    let rig = rig(WITH_BUTTON, Some(false));
    let watch = rig.service.watch();
    settle(Duration::from_millis(50)).await;
    assert_eq!(rig.fake.opens.load(Ordering::SeqCst), 1);
    drop(watch);
    settle(Duration::from_millis(10)).await;
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 1);
    assert_eq!(*rig.service.subscribe().borrow(), None);
}

#[tokio::test(start_paused = true)]
async fn a_second_watcher_does_not_open_the_mic_again() {
    let rig = rig(WITH_BUTTON, Some(false));
    let first = rig.service.watch();
    settle(Duration::from_millis(50)).await;
    let second = rig.service.watch();
    settle(Duration::from_millis(50)).await;
    drop(first);
    settle(Duration::from_millis(50)).await;
    assert_eq!(rig.fake.opens.load(Ordering::SeqCst), 1);
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 0);
    drop(second);
    settle(Duration::from_millis(50)).await;
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn a_mic_that_says_nothing_for_two_seconds_is_unset_and_opened_again_after_two() {
    let rig = rig(WITH_BUTTON, Some(false));
    let _watch = rig.service.watch();
    let mut levels = rig.service.subscribe();
    settle(Duration::from_millis(50)).await;
    rig.feed.send(Some(0.3)).unwrap();
    levels.changed().await.unwrap();
    settle(Duration::from_millis(2500)).await;
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 1);
    assert_eq!(*levels.borrow(), None);
    settle(Duration::from_millis(1800)).await;
    assert_eq!(
        rig.fake.opens.load(Ordering::SeqCst),
        2,
        "opened again after 2 s"
    );
}

#[tokio::test(start_paused = true)]
async fn a_refused_mic_is_tried_after_two_then_every_five_seconds() {
    let rig = rig(WITH_BUTTON, Some(false));
    rig.fake.refuse.store(true, Ordering::SeqCst);
    let _watch = rig.service.watch();
    let attempts = |fake: &Fake| fake.attempts.load(Ordering::SeqCst);
    // Tries at 0, 2, 7, 12 and 17 s.
    settle(Duration::from_millis(1500)).await;
    assert_eq!(attempts(&rig.fake), 1);
    settle(Duration::from_millis(1000)).await;
    assert_eq!(attempts(&rig.fake), 2, "after 2 s");
    settle(Duration::from_millis(4800)).await;
    assert_eq!(attempts(&rig.fake), 3, "after 5 s more");
    settle(Duration::from_millis(4000)).await;
    assert_eq!(attempts(&rig.fake), 3, "not before 5 s");
    settle(Duration::from_millis(1500)).await;
    assert_eq!(attempts(&rig.fake), 4, "then every 5 s, not 15");
}

#[tokio::test(start_paused = true)]
async fn a_changed_default_mic_closes_the_recording_and_is_followed() {
    let rig = rig(WITH_BUTTON, Some(false));
    let _watch = rig.service.watch();
    settle(Duration::from_millis(50)).await;
    assert_eq!(rig.fake.opens.load(Ordering::SeqCst), 1);
    rig.fake.same_default.store(false, Ordering::SeqCst);
    settle(Duration::from_millis(1500)).await;
    assert_eq!(rig.fake.closes.load(Ordering::SeqCst), 1);
    assert_eq!(
        rig.fake.opens.load(Ordering::SeqCst),
        2,
        "the new default is opened"
    );
}

#[tokio::test(start_paused = true)]
async fn nobody_watching_means_nothing_is_asked_and_nothing_wakes_up() {
    let rig = rig(WITH_BUTTON, Some(false));
    settle(Duration::from_secs(60)).await;
    assert_eq!(
        rig.probes.asked.load(Ordering::SeqCst),
        0,
        "no probe is asked"
    );
    assert!(
        rig.service.wakes() <= 1,
        "the driver wakes {} times",
        rig.service.wakes()
    );
    assert_eq!(rig.fake.attempts.load(Ordering::SeqCst), 0);
}

/// What keeps an open mic open: a changed default goes; a Bluetooth mic stays only while another
/// program records from it; what cannot be read goes only for a Bluetooth mic.
#[test]
fn what_keeps_an_open_mic_is_as_the_table_says() {
    use super::keeps;
    // (default is still the one, Bluetooth, another program records, kept, what it is)
    let cases = [
        (
            Some(true),
            false,
            None,
            true,
            "a USB mic without a call stays",
        ),
        (
            Some(true),
            false,
            Some(true),
            true,
            "a USB mic with a call stays",
        ),
        (
            Some(true),
            true,
            Some(true),
            true,
            "a Bluetooth mic with a call stays",
        ),
        (
            Some(true),
            true,
            Some(false),
            false,
            "a Bluetooth mic after the call goes",
        ),
        (
            Some(true),
            true,
            None,
            false,
            "a Bluetooth mic whose calls cannot be read goes",
        ),
        (
            Some(false),
            false,
            Some(true),
            false,
            "a changed default goes",
        ),
        (
            Some(false),
            true,
            Some(true),
            false,
            "a changed default goes, even with a call",
        ),
        (
            None,
            false,
            None,
            true,
            "an unknown default stays for a USB mic",
        ),
        (
            None,
            true,
            Some(true),
            true,
            "an unknown default stays for a Bluetooth mic with a call",
        ),
        (
            None,
            true,
            Some(false),
            false,
            "a Bluetooth mic after the call goes, default unknown",
        ),
    ];
    for (same, bluetooth, others, kept, what) in cases {
        assert_eq!(keeps(same, bluetooth, others), kept, "{what}");
    }
}
