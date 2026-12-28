//! Hold to talk over the real connection: a finger on a talk button opens the PC's
//! mic (or mutes it), letting go puts it back the other way, and whatever ends the
//! hold closes the mic. The PC's mic is a fake here; this PC's mic is never touched.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::input::HoldTimes;
use deck_host::macros::{MacroRegistry, StateProbes};
use deck_host::media::mute::Side;
use deck_protocol::{
    HoldKeysRequest, MacroList, ReleaseKeysRequest, Response, RunMacroRequest, Scope, SwitchState,
    request,
};

const BUTTONS: &str = r#"
[[macros]]
id = "talk"
label = "Talk"
kind = "talk"

[[macros]]
id = "quiet"
label = "Quiet"
kind = "talk"
while_held = "muted"
"#;

const QUIET: &str = r#"
[[macros]]
id = "quiet"
label = "Quiet"
kind = "talk"
while_held = "muted"
"#;

/// The PC's mic as a fake: its mute, the changes asked for, and how many changes refuse.
struct Mic {
    muted: Mutex<Option<bool>>,
    /// How many of the next changes do not work (usize::MAX: all of them).
    refusals: AtomicUsize,
    changes: AtomicUsize,
}

impl Mic {
    fn new(muted: bool) -> Arc<Self> {
        Arc::new(Self {
            muted: Mutex::new(Some(muted)),
            refusals: AtomicUsize::new(0),
            changes: AtomicUsize::new(0),
        })
    }

    fn refuse(&self, how_many: usize) {
        self.refusals.store(how_many, Ordering::SeqCst);
    }

    fn is_muted(&self) -> Option<bool> {
        *self.muted.lock().unwrap()
    }
}

#[async_trait]
impl StateProbes for Mic {
    async fn muted(&self, side: Side, device: Option<String>) -> Option<bool> {
        assert_eq!((side, device), (Side::Mic, None));
        *self.muted.lock().unwrap()
    }

    async fn toggle_mute(&self, side: Side, device: Option<String>) -> bool {
        assert_eq!((side, device), (Side::Mic, None));
        if self
            .refusals
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok()
        {
            return false;
        }
        self.changes.fetch_add(1, Ordering::SeqCst);
        let mut muted = self.muted.lock().unwrap();
        *muted = muted.map(|muted| !muted);
        muted.is_some()
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        Some(programs.iter().map(|_| None).collect())
    }
}

struct Pc {
    harness: Harness,
    creds: DeviceCreds,
    device_id: String,
    mic: Arc<Mic>,
    next_id: u64,
    /// Keeps the states read while the test looks at them.
    _looking: deck_host::watchers::WatcherGuard,
}

impl Pc {
    async fn start(muted: bool, hold_times: HoldTimes) -> Self {
        Self::start_with(BUTTONS, muted, hold_times).await
    }

    async fn start_with(buttons: &str, muted: bool, hold_times: HoldTimes) -> Self {
        let creds = DeviceCreds::generate();
        let harness = start_harness(HostOptions {
            macros: Some(MacroRegistry::from_toml(buttons).expect("valid buttons")),
            pre_paired: Some(PrePairedDevice {
                name: "Phone".to_string(),
                public_key_der: creds.public_key_der.clone(),
                scopes: vec![Scope::MacrosRun],
            }),
            hold_times,
            ..HostOptions::default()
        })
        .await;
        let device_id = harness.pre_paired.as_ref().unwrap().device_id.clone();
        let mic = Mic::new(muted);
        harness
            .macros
            .watch_states(Arc::clone(&mic) as Arc<dyn StateProbes>);
        let looking = harness.macros.watcher_guard();
        Self {
            harness,
            creds,
            device_id,
            mic,
            next_id: 0,
            _looking: looking,
        }
    }

    async fn usual() -> Self {
        Self::start(true, HoldTimes::default()).await
    }

    async fn phone(&self) -> TestClient {
        let mut client = self.harness.connect().await;
        authenticate_client(&mut client, &self.creds, &self.device_id).await;
        client
    }

    async fn send(&mut self, phone: &mut TestClient, body: request::Body) -> Response {
        self.next_id += 1;
        phone.send_request(self.next_id, body).await
    }

    async fn hold(&mut self, phone: &mut TestClient, id: &str, again: bool) -> Response {
        let body = request::Body::HoldKeys(HoldKeysRequest {
            macro_id: id.to_string(),
            again,
        });
        self.send(phone, body).await
    }

    async fn release(&mut self, phone: &mut TestClient, id: &str, keep: bool) -> Response {
        let body = request::Body::ReleaseKeys(ReleaseKeysRequest {
            macro_id: id.to_string(),
            keep,
        });
        self.send(phone, body).await
    }

    /// The list the PC shows now, once `done` says it is what the test waits for.
    async fn until(&self, done: impl Fn(&MacroList) -> bool) -> MacroList {
        let asked = Instant::now();
        loop {
            let list = self.harness.macros.catalog();
            if done(&list) {
                return list;
            }
            assert!(
                asked.elapsed() < Duration::from_secs(8),
                "not reached: {list:?}"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
}

fn ok(response: Response) {
    assert!(response.ok, "{:?}", response.error);
}

fn code(response: Response) -> String {
    assert!(!response.ok);
    response.error.expect("an error").code
}

fn state_of(list: &MacroList, id: &str) -> Option<(SwitchState, bool)> {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .map(|state| (state.state(), state.closed_by_link))
}

#[tokio::test]
async fn holding_opens_the_mic_and_letting_go_mutes_it() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "open while held");
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true), "muted when let go");
    assert_eq!(pc.mic.changes.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_talk_button_set_to_mute_while_held_mutes_and_then_opens() {
    let mut pc = Pc::start_with(QUIET, false, HoldTimes::default()).await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "quiet", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true));
    ok(pc.release(&mut phone, "quiet", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false));
}

/// Slide up while held: the mic stays open after the finger has gone, until the
/// next press or release; a word of the device keeps it there.
#[tokio::test]
async fn keep_leaves_the_mic_open_until_the_next_release() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.release(&mut phone, "talk", true).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "kept open");
    ok(pc.hold(&mut phone, "talk", true).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "a word keeps it open");
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true), "the next release closes it");
}

/// Tap to close: a press while the mic is kept open closes it at once.
#[tokio::test]
async fn a_tap_on_a_kept_mic_closes_it_at_once() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.release(&mut phone, "talk", true).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "kept open");
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true), "the tap closed it");
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true));
}

/// A press again while the finger is still on the button (not kept) changes nothing:
/// the mic stays open until the finger lets go.
#[tokio::test]
async fn a_second_press_while_held_keeps_the_mic_open_until_the_release() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "still open");
    ok(pc.hold(&mut phone, "talk", true).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "still open after a word");
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true), "closed by the release");
}

#[tokio::test]
async fn two_phones_keep_the_mic_open_until_the_last_lets_go() {
    let mut pc = Pc::usual().await;
    let mut first = pc.phone().await;
    let mut second = pc.phone().await;
    ok(pc.hold(&mut first, "talk", false).await);
    ok(pc.hold(&mut second, "talk", false).await);
    ok(pc.release(&mut first, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "the other still holds it");
    ok(pc.release(&mut second, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true));
}

/// The connection is cut while the finger is on the button: the mic closes on the
/// PC, and the state says the link closed it.
#[tokio::test]
async fn cutting_the_connection_mid_hold_closes_the_mic_and_says_so() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false));
    drop(phone);
    pc.until(|list| state_of(list, "talk") == Some((SwitchState::Off, true)))
        .await;
    assert_eq!(pc.mic.is_muted(), Some(true), "closed by the PC");
    // The next hold clears the flag again.
    let mut again = pc.phone().await;
    ok(pc.hold(&mut again, "talk", false).await);
    pc.until(|list| state_of(list, "talk") == Some((SwitchState::On, false)))
        .await;
    ok(pc.release(&mut again, "talk", false).await);
}

/// Words from the device keep a hold; five seconds of silence (here 300 ms) close it.
#[tokio::test]
async fn silence_closes_the_mic_and_words_keep_it_open() {
    let mut pc = Pc::start(
        true,
        HoldTimes {
            silence: Duration::from_millis(300),
            max: Duration::from_secs(300),
        },
    )
    .await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        ok(pc.hold(&mut phone, "talk", true).await);
    }
    assert_eq!(pc.mic.is_muted(), Some(false), "words kept it open");
    pc.until(|_| pc.mic.is_muted() == Some(true)).await;
    assert_eq!(code(pc.hold(&mut phone, "talk", true).await), "NOT_HELD");
}

#[tokio::test]
async fn a_talk_button_is_held_and_never_run() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    let refused = pc
        .send(
            &mut phone,
            request::Body::RunMacro(RunMacroRequest {
                macro_id: "talk".to_string(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert_eq!(code(refused), "INVALID_ARGUMENT");
    assert_eq!(pc.mic.is_muted(), Some(true), "nothing changed");
}

#[tokio::test]
async fn a_mic_that_cannot_be_set_says_unknown_and_claims_nothing() {
    let mut pc = Pc::usual().await;
    pc.mic.refuse(usize::MAX);
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    pc.until(|list| state_of(list, "talk") == Some((SwitchState::Unknown, false)))
        .await;
    assert_eq!(pc.mic.is_muted(), Some(true));
    ok(pc.release(&mut phone, "talk", false).await);
}

/// A button taken away while held: the hold ends within a second and the mic closes.
#[tokio::test]
async fn a_button_taken_away_while_held_closes_the_mic() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false));
    let other = "[[macros]]\nid = \"other\"\nlabel = \"Other\"\nkind = \"talk\"\n";
    pc.harness
        .macros
        .replace_registry(MacroRegistry::from_toml(other).expect("valid"));
    pc.until(|_| pc.mic.is_muted() == Some(true)).await;
}

/// A mic that refuses once is set again 200 ms later, and the try that works
/// makes the state the one it should be.
#[tokio::test]
async fn a_change_that_does_not_work_is_tried_again() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false));
    pc.mic.refuse(1);
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "the first try did not work");
    pc.until(|_| pc.mic.is_muted() == Some(true)).await;
    pc.until(|list| state_of(list, "talk") == Some((SwitchState::Off, false)))
        .await;
}

/// Two talk buttons on one mic count together: letting go of one does not mute the
/// mic while the other is held, and a muted hold wins while both are held.
#[tokio::test]
async fn two_buttons_on_one_mic_count_together() {
    // BUTTONS holds two talk buttons on the PC's own mic: "talk" and "quiet".
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "open while talk is held");
    ok(pc.hold(&mut phone, "quiet", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true), "muted while held wins");
    ok(pc.release(&mut phone, "quiet", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "talk is still held");
    ok(pc.release(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(true));
}

/// The longest time of a hold counts the finger only: a hold that lasts longer than
/// `max` with the finger on it closes the mic.
#[tokio::test]
async fn a_held_mic_closes_at_the_longest_time_of_the_finger() {
    let times = HoldTimes {
        silence: Duration::from_secs(5),
        max: Duration::from_millis(500),
    };
    let mut pc = Pc::start(true, times).await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        // After the longest time the hold has ended: a word now is NOT_HELD.
        let _ = pc.hold(&mut phone, "talk", true).await;
    }
    pc.until(|_| pc.mic.is_muted() == Some(true)).await;
}

/// A kept mic has no longest time: with words from the device it stays open far
/// past `max`, and it closes once the words stop (five seconds in the app, here 300 ms).
#[tokio::test]
async fn a_kept_mic_has_no_longest_time_but_silence_still_closes_it() {
    let times = HoldTimes {
        silence: Duration::from_millis(300),
        max: Duration::from_millis(500),
    };
    let mut pc = Pc::start(true, times).await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.release(&mut phone, "talk", true).await);
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        ok(pc.hold(&mut phone, "talk", true).await);
    }
    assert_eq!(pc.mic.is_muted(), Some(false), "kept past the longest time");
    pc.until(|_| pc.mic.is_muted() == Some(true)).await;
}

/// The app ends while the mic is held or kept: the host ends every hold before it
/// stops, and the mic is muted, although the connection was still there.
#[tokio::test]
async fn ending_the_host_mutes_a_held_or_kept_mic() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    assert_eq!(pc.mic.is_muted(), Some(false));
    let macros = pc.harness.macros.clone();
    let mic = Arc::clone(&pc.mic);
    // The server stops as the app's quit does: the server goes, then the talk holds end.
    drop(pc);
    macros.end_talks().await;
    assert_eq!(mic.is_muted(), Some(true), "muted before the host ends");
}

/// Kept open, the app ends the same way: the mic is muted too.
#[tokio::test]
async fn ending_the_host_mutes_a_kept_mic() {
    let mut pc = Pc::usual().await;
    let mut phone = pc.phone().await;
    ok(pc.hold(&mut phone, "talk", false).await);
    ok(pc.release(&mut phone, "talk", true).await);
    assert_eq!(pc.mic.is_muted(), Some(false), "kept open");
    let macros = pc.harness.macros.clone();
    let mic = Arc::clone(&pc.mic);
    drop(pc);
    macros.end_talks().await;
    assert_eq!(mic.is_muted(), Some(true));
}
