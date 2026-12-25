//! Buttons that stay on or off by how the PC is read or by presses: a last-press
//! switch, and the press a switch does while it is on. The PC is pretended and
//! the keys are only recorded.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use deck_host::input::InputError;
#[cfg(unix)]
use deck_host::macros::MacroError;
use deck_host::macros::{MacroActions, MacroRegistry, MacroService, MacroSettings, StateProbes};
use deck_host::media::mute::Side;
use deck_protocol::{MacroList, MacroRunState, Modifier, SwitchState};

/// A PC that cannot tell anything: the state of a last press needs no reading.
struct NoPc;

#[async_trait]
impl StateProbes for NoPc {
    async fn muted(&self, _side: Side, _device: Option<String>) -> Option<bool> {
        None
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        Some(programs.iter().map(|_| None).collect())
    }
}

#[derive(Default)]
struct Keys {
    pressed: Mutex<Vec<String>>,
    refuses: AtomicBool,
}

impl MacroActions for Keys {
    fn press_chord(&self, _modifiers: &[Modifier], key: &str) -> Result<(), InputError> {
        self.pressed.lock().expect("keys").push(key.to_string());
        if self.refuses.load(Ordering::SeqCst) {
            Err(InputError::Unsupported("pretended input".to_string()))
        } else {
            Ok(())
        }
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        ("true".to_string(), vec![url.to_string()])
    }
}

fn service(buttons: &str, keys: &Arc<Keys>) -> MacroService {
    let registry = MacroRegistry::from_toml(buttons).expect("buttons");
    let service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::clone(keys) as Arc<dyn MacroActions>,
    );
    service.watch_states(Arc::new(NoPc) as Arc<dyn StateProbes>);
    service
}

fn state(list: &MacroList, id: &str) -> SwitchState {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .expect("a state")
        .state()
}

/// The first published list in which the newest run, of `id`, has ended.
async fn ended(lists: &mut tokio::sync::watch::Receiver<MacroList>, id: &str) -> MacroList {
    let wait = lists.wait_for(|list| {
        list.runs
            .first()
            .is_some_and(|run| run.macro_id == id && run.state() != MacroRunState::Running)
    });
    tokio::time::timeout(Duration::from_secs(20), wait)
        .await
        .expect("the run ends")
        .expect("the service is there")
        .clone()
}

/// Presses `id`, waits until the press has ended, and returns what is shown then.
async fn press(
    service: &MacroService,
    lists: &mut tokio::sync::watch::Receiver<MacroList>,
    id: &str,
) -> MacroList {
    service.run(id, false).expect("runs");
    ended(lists, id).await
}

const LAST_PRESS: &str = r#"
[[macros]]
id = "toggle"
label = "Toggle"
kind = "hotkey"
keys = ["a"]

[macros.switch]
when = "last_press"
"#;

#[tokio::test]
async fn a_last_press_button_is_unknown_and_each_press_that_went_well_turns_it() {
    let keys = Arc::new(Keys::default());
    let service = service(LAST_PRESS, &keys);
    let mut lists = service.subscribe();
    assert_eq!(state(&service.catalog(), "toggle"), SwitchState::Unknown);

    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert_eq!(state(&after, "toggle"), SwitchState::On);
    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(state(&after, "toggle"), SwitchState::Off);
    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(state(&after, "toggle"), SwitchState::On);
    assert_eq!(
        keys.pressed.lock().expect("keys").as_slice(),
        ["a", "a", "a"]
    );
}

#[tokio::test]
async fn a_press_that_fails_does_not_turn_the_switch() {
    let keys = Arc::new(Keys::default());
    keys.refuses.store(true, Ordering::SeqCst);
    let service = service(LAST_PRESS, &keys);
    let mut lists = service.subscribe();
    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Failed);
    assert_eq!(state(&after, "toggle"), SwitchState::Unknown);
}

#[tokio::test]
async fn a_switch_that_is_on_makes_its_press_for_off_and_that_one_turns_it_off() {
    let buttons = LAST_PRESS.replace(
        "when = \"last_press\"",
        "when = \"last_press\"\noff_keys = [\"b\"]",
    );
    let keys = Arc::new(Keys::default());
    let service = service(&buttons, &keys);
    let mut lists = service.subscribe();

    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(state(&after, "toggle"), SwitchState::On);
    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(state(&after, "toggle"), SwitchState::Off);
    let after = press(&service, &mut lists, "toggle").await;
    assert_eq!(state(&after, "toggle"), SwitchState::On);
    assert_eq!(
        keys.pressed.lock().expect("keys").as_slice(),
        ["a", "b", "a"]
    );
}

#[test]
fn a_last_press_with_a_press_for_off_is_written_and_read_back_the_same() {
    let registry = MacroRegistry::from_toml(&LAST_PRESS.replace(
        "when = \"last_press\"",
        "when = \"last_press\"\noff_keys = [\"b\"]",
    ))
    .expect("the file loads");
    let text = registry.to_toml();
    assert!(
        text.contains("[macros.switch]\nwhen = \"last_press\"\noff_keys = [\"b\"]\n"),
        "{text}"
    );
    assert_eq!(
        MacroRegistry::from_toml(&text).expect("written file loads"),
        registry
    );
}

#[test]
fn a_press_for_off_is_refused_for_a_mic_and_for_a_key_that_does_not_exist() {
    let mic = "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n\n[macros.switch]\noff_keys = [\"b\"]\n";
    let error = MacroRegistry::from_toml(mic)
        .expect_err("refused")
        .to_string();
    assert!(error.contains("switch.off_keys"), "{error}");
    let key = LAST_PRESS.replace(
        "when = \"last_press\"",
        "when = \"last_press\"\noff_keys = [\"no-such-key\"]",
    );
    let error = MacroRegistry::from_toml(&key)
        .expect_err("refused")
        .to_string();
    assert!(error.contains("switch.off_keys"), "{error}");
}

#[test]
fn a_button_with_a_press_for_off_does_that_press_only_while_it_is_on() {
    let registry = MacroRegistry::from_toml(&LAST_PRESS.replace(
        "when = \"last_press\"",
        "when = \"last_press\"\noff_keys = [\"b\"]",
    ))
    .expect("the file loads");
    let button = registry.get("toggle").expect("the button");
    assert_eq!(button.press_now(false).keys, ["a"]);
    assert_eq!(button.press_now(true).keys, ["b"]);
    let plain = MacroRegistry::from_toml(LAST_PRESS).expect("loads");
    let plain = plain.get("toggle").expect("the button");
    assert_eq!(plain.press_now(true).keys, ["a"], "the same press for both");
}

/// A button that presses `a` and whose state is a check of `script`. The checks
/// run `sh`, so they are tested where `sh` is.
#[cfg(unix)]
fn checked_button(script: &str) -> String {
    let script = toml::Value::String(script.to_string());
    format!(
        "[[macros]]\nid = \"check\"\nlabel = \"Check\"\nkind = \"hotkey\"\nkeys = [\"a\"]\n\n\
         [macros.switch]\nwhen = \"check\"\ninterpreter = \"sh\"\nscript = {script}\n"
    )
}

/// Waits until the state of `id` is `wanted`, for at most `seconds`.
async fn shows(
    lists: &mut tokio::sync::watch::Receiver<MacroList>,
    id: &'static str,
    wanted: SwitchState,
    seconds: u64,
) -> bool {
    let wait = lists.wait_for(|list| {
        list.states
            .iter()
            .any(|state| state.macro_id == id && state.state() == wanted)
    });
    matches!(
        tokio::time::timeout(Duration::from_secs(seconds), wait).await,
        Ok(Ok(_))
    )
}

#[cfg(unix)]
#[tokio::test]
async fn a_check_says_on_or_off_by_how_its_script_ends_and_is_asked_again_every_three_seconds() {
    let dir = tempfile::tempdir().expect("a folder");
    let flag = dir.path().join("flag");
    let buttons = checked_button(&format!("test -e '{}'", flag.display()));
    let keys = Arc::new(Keys::default());
    let service = service(&buttons, &keys);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();

    assert!(
        shows(&mut lists, "check", SwitchState::Off, 6).await,
        "no flag: off"
    );
    std::fs::write(&flag, "").expect("flag");
    assert!(
        shows(&mut lists, "check", SwitchState::On, 7).await,
        "the flag: on, within three seconds"
    );
    // Pressing asks at once, so the change shows well before the next three seconds.
    std::fs::remove_file(&flag).expect("flag gone");
    let after = press(&service, &mut lists, "check").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert!(
        shows(&mut lists, "check", SwitchState::Off, 2).await,
        "asked right after the press"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_check_is_not_asked_while_nobody_looks() {
    let dir = tempfile::tempdir().expect("a folder");
    let count = dir.path().join("count");
    let buttons = checked_button(&format!("echo x >> '{}'", count.display()));
    let keys = Arc::new(Keys::default());
    let service = service(&buttons, &keys);
    let mut lists = service.subscribe();
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(!count.exists(), "nobody looks, so nothing runs");
    assert_eq!(state(&service.catalog(), "check"), SwitchState::Unknown);
    let _watcher = service.watcher_guard();
    assert!(
        shows(&mut lists, "check", SwitchState::On, 4).await,
        "a script that ends well is on"
    );
    assert!(count.exists(), "asked while somebody looks");
}

#[cfg(unix)]
#[tokio::test]
async fn a_check_that_takes_longer_than_two_seconds_is_unknown() {
    let dir = tempfile::tempdir().expect("a folder");
    let count = dir.path().join("count");
    let buttons = checked_button(&format!("echo x >> '{}'; sleep 5", count.display()));
    let keys = Arc::new(Keys::default());
    let service = service(&buttons, &keys);
    let _watcher = service.watcher_guard();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(count.exists(), "it was asked");
    assert_eq!(state(&service.catalog(), "check"), SwitchState::Unknown);
}

#[cfg(unix)]
#[tokio::test]
async fn a_check_is_never_run_twice_at_once_for_one_button() {
    let dir = tempfile::tempdir().expect("a folder");
    let lock = dir.path().join("lock");
    let overlap = dir.path().join("overlap");
    let script = format!(
        "if [ -e '{lock}' ]; then echo x >> '{overlap}'; fi; touch '{lock}'; sleep 1; rm -f '{lock}'",
        lock = lock.display(),
        overlap = overlap.display()
    );
    let buttons = checked_button(&script);
    let keys = Arc::new(Keys::default());
    let service = service(&buttons, &keys);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    for _ in 0..2 {
        press(&service, &mut lists, "check").await;
    }
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert!(
        !overlap.exists(),
        "a second check began while the first was running"
    );
}

/// A PC whose programs that record sound are set by the test.
#[derive(Default)]
struct Recorder {
    recording: Mutex<Option<bool>>,
    reads: std::sync::atomic::AtomicUsize,
}

#[async_trait]
impl StateProbes for Recorder {
    async fn muted(&self, _side: Side, _device: Option<String>) -> Option<bool> {
        None
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        Some(programs.iter().map(|_| None).collect())
    }

    async fn records(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        programs
            .iter()
            .map(|program| {
                assert_eq!(program, "dictation-tool");
                *self.recording.lock().expect("recording")
            })
            .collect()
    }
}

const RECORDS: &str = r#"
[[macros]]
id = "dictation"
label = "Dictation"
kind = "hotkey"
keys = ["d"]

[macros.switch]
when = "records"
program = "dictation-tool"
"#;

#[tokio::test]
async fn a_records_switch_follows_its_program_while_somebody_looks_and_is_not_read_otherwise() {
    let pc = Arc::new(Recorder::default());
    let registry = MacroRegistry::from_toml(RECORDS).expect("buttons");
    let service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::new(Keys::default()) as Arc<dyn MacroActions>,
    );
    service.watch_states(Arc::clone(&pc) as Arc<dyn StateProbes>);
    let mut lists = service.subscribe();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(pc.reads.load(Ordering::SeqCst), 0, "nobody looks");

    let _watcher = service.watcher_guard();
    *pc.recording.lock().expect("recording") = Some(true);
    assert!(shows(&mut lists, "dictation", SwitchState::On, 3).await);
    *pc.recording.lock().expect("recording") = Some(false);
    assert!(shows(&mut lists, "dictation", SwitchState::Off, 3).await);
    *pc.recording.lock().expect("recording") = None;
    assert!(shows(&mut lists, "dictation", SwitchState::Unknown, 3).await);
}

/// A PC that answers every program as recording, and keeps what it was asked.
#[derive(Default)]
struct Listing {
    asked: Mutex<Vec<Vec<String>>>,
}

#[async_trait]
impl StateProbes for Listing {
    async fn muted(&self, _side: Side, _device: Option<String>) -> Option<bool> {
        None
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        Some(programs.iter().map(|_| None).collect())
    }

    async fn records(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        let answer = programs.iter().map(|_| Some(true)).collect();
        self.asked.lock().expect("asked").push(programs);
        answer
    }
}

#[tokio::test]
async fn one_look_asks_the_pc_about_all_its_programs_in_one_go() {
    let buttons: String = (0..10)
        .map(|number| {
            format!(
                "[[macros]]\nid = \"rec{number}\"\nlabel = \"Rec {number}\"\nkind = \"hotkey\"\nkeys = [\"a\"]\n\n\
                 [macros.switch]\nwhen = \"records\"\nprogram = \"tool-{number}\"\n\n"
            )
        })
        .collect();
    let pc = Arc::new(Listing::default());
    let registry = MacroRegistry::from_toml(&buttons).expect("buttons");
    let service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::new(Keys::default()) as Arc<dyn MacroActions>,
    );
    service.watch_states(Arc::clone(&pc) as Arc<dyn StateProbes>);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    for number in 0..10 {
        let id = format!("rec{number}");
        assert!(
            shows(
                &mut lists,
                Box::leak(id.into_boxed_str()),
                SwitchState::On,
                3
            )
            .await
        );
    }
    let asked = pc.asked.lock().expect("asked").clone();
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|call| call.len() == 10),
        "every look asks for all ten at once"
    );
    assert!(
        asked.len() <= 4,
        "about one look a second, not one per button: {}",
        asked.len()
    );
}

/// A button that opens `script` as a program with `sh -c`, and whose switch is
/// a last press: the press is the program's own, and the switch turns with it.
#[cfg(unix)]
fn opening_switch(script: &str) -> String {
    let script = toml::Value::String(script.to_string());
    format!(
        "[[macros]]\nid = \"opener\"\nlabel = \"Opener\"\ncommand = \"sh\"\nargs = [\"-c\", {script}]\n\n\
         [macros.switch]\nwhen = \"last_press\"\n"
    )
}

#[cfg(unix)]
#[tokio::test]
async fn a_press_that_opens_a_program_of_a_switch_is_done_once_the_program_ends_well() {
    let keys = Arc::new(Keys::default());
    let service = service(&opening_switch("exit 0"), &keys);
    let mut lists = service.subscribe();
    let started = std::time::Instant::now();
    let after = press(&service, &mut lists, "opener").await;
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "the press is done as soon as the program ended well"
    );
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert_eq!(state(&after, "opener"), SwitchState::On);
}

#[cfg(unix)]
#[tokio::test]
async fn a_press_that_opens_a_program_of_a_switch_fails_when_it_ends_with_an_error_at_once() {
    let keys = Arc::new(Keys::default());
    let service = service(&opening_switch("exit 3"), &keys);
    let mut lists = service.subscribe();
    let after = press(&service, &mut lists, "opener").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Failed);
    assert_eq!(state(&after, "opener"), SwitchState::Unknown);
}

#[cfg(unix)]
#[tokio::test]
async fn a_press_that_opens_a_program_of_a_switch_is_done_after_a_second_and_the_program_stays_open()
 {
    let dir = tempfile::tempdir().expect("a folder");
    let done = dir.path().join("done");
    let keys = Arc::new(Keys::default());
    let script = format!("sleep 3; touch '{}'", done.display());
    let service = service(&opening_switch(&script), &keys);
    let mut lists = service.subscribe();
    let started = std::time::Instant::now();
    let after = press(&service, &mut lists, "opener").await;
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(1) && took < Duration::from_millis(2500),
        "done after one second while the program is still open, took {took:?}"
    );
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert_eq!(state(&after, "opener"), SwitchState::On);
    assert!(!done.exists(), "the program is still open");
    tokio::time::sleep(Duration::from_millis(3000)).await;
    assert!(done.exists(), "the program was not closed by the press");
}

/// A PC whose one program is open or not, as the test says it is.
#[cfg(unix)]
#[derive(Default)]
struct Opened {
    open: std::sync::atomic::AtomicBool,
}

#[cfg(unix)]
#[async_trait]
impl StateProbes for Opened {
    async fn muted(&self, _side: Side, _device: Option<String>) -> Option<bool> {
        None
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        let open = self.open.load(Ordering::SeqCst);
        Some(programs.iter().map(|_| open.then_some(1_000)).collect())
    }
}

/// A button whose state is that its program is open. Its press for on is a
/// script that runs for three seconds; its press for off is a key.
#[cfg(unix)]
const TUNNEL: &str = r#"
[[macros]]
id = "tunnel"
label = "Tunnel"
kind = "script"
interpreter = "sh"
script = "sleep 3"

[macros.switch]
when = "running"
command = "tunnel"
off_keys = ["b"]
"#;

#[cfg(unix)]
#[tokio::test]
async fn a_press_for_off_starts_while_the_press_for_on_still_runs_and_the_same_press_twice_is_refused()
 {
    let pc = Arc::new(Opened::default());
    let keys = Arc::new(Keys::default());
    let registry = MacroRegistry::from_toml(TUNNEL).expect("buttons");
    let service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::clone(&keys) as Arc<dyn MacroActions>,
    );
    service.watch_states(Arc::clone(&pc) as Arc<dyn StateProbes>);
    let _watcher = service.watcher_guard();
    let mut lists = service.subscribe();
    assert!(shows(&mut lists, "tunnel", SwitchState::Off, 4).await);

    let on_press = service.run("tunnel", false).expect("the press for on runs");
    assert!(
        matches!(service.run("tunnel", false), Err(MacroError::Busy)),
        "the same press twice at once is refused"
    );

    pc.open.store(true, Ordering::SeqCst);
    assert!(shows(&mut lists, "tunnel", SwitchState::On, 4).await);
    service
        .run("tunnel", false)
        .expect("the press for off starts while the press for on still runs");
    let after = ended(&mut lists, "tunnel").await;
    assert_eq!(after.runs[0].state(), MacroRunState::Succeeded);
    assert_eq!(keys.pressed.lock().expect("keys").as_slice(), ["b"]);
    assert!(
        after
            .runs
            .iter()
            .any(|run| run.run_id == on_press.run_id && run.state() == MacroRunState::Running),
        "the press for on is still going"
    );
}

/// A PC whose calls and players are set by the test: which programs have a
/// camera open now, and which play sound.
#[derive(Default)]
struct Busy {
    cameras: Mutex<Vec<String>>,
    players: Mutex<Vec<String>>,
}

#[async_trait]
impl StateProbes for Busy {
    async fn muted(&self, _side: Side, _device: Option<String>) -> Option<bool> {
        None
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        Some(programs.iter().map(|_| None).collect())
    }

    async fn cameras(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        let open = self.cameras.lock().expect("cameras");
        programs
            .iter()
            .map(|program| Some(open.contains(program)))
            .collect()
    }

    async fn plays(&self, programs: Vec<String>) -> Vec<Option<bool>> {
        let playing = self.players.lock().expect("players");
        programs
            .iter()
            .map(|program| Some(playing.contains(program)))
            .collect()
    }
}

const CAMERA_AND_PLAYER: &str = r#"
[[macros]]
id = "camera"
label = "Camera"
kind = "hotkey"
keys = ["c"]

[macros.switch]
when = "camera"
program = "call-tool"

[[macros]]
id = "player"
label = "Player"
kind = "hotkey"
keys = ["p"]

[macros.switch]
when = "plays"
program = "player-tool"
"#;

#[tokio::test]
async fn a_camera_and_a_playing_switch_follow_their_program_while_somebody_looks() {
    let pc = Arc::new(Busy::default());
    let registry = MacroRegistry::from_toml(CAMERA_AND_PLAYER).expect("buttons");
    let words = registry.get("camera").expect("the button").metadata();
    assert!(words.is_switch);
    assert_eq!(
        (words.on_word.as_str(), words.off_word.as_str()),
        ("On", "Off")
    );
    assert!(!words.warn_when_off, "off is not a warning");
    let service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::new(Keys::default()) as Arc<dyn MacroActions>,
    );
    service.watch_states(Arc::clone(&pc) as Arc<dyn StateProbes>);
    let mut lists = service.subscribe();
    let _watcher = service.watcher_guard();
    assert!(shows(&mut lists, "camera", SwitchState::Off, 3).await);
    pc.cameras.lock().expect("cameras").push("call-tool".into());
    assert!(shows(&mut lists, "camera", SwitchState::On, 3).await);
    assert!(shows(&mut lists, "player", SwitchState::Off, 3).await);
    pc.players
        .lock()
        .expect("players")
        .push("player-tool".into());
    assert!(shows(&mut lists, "player", SwitchState::On, 3).await);
    pc.cameras.lock().expect("cameras").clear();
    pc.players.lock().expect("players").clear();
    assert!(shows(&mut lists, "camera", SwitchState::Off, 3).await);
    assert!(shows(&mut lists, "player", SwitchState::Off, 3).await);
}
