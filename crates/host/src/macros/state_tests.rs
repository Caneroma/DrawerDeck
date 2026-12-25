//! Tests of what the buttons that show a state are made of.

use super::*;
use crate::macros::MacroRegistry;

const BUTTONS: &str = r#"
[[macros]]
id = "browser"
label = "Browser"
command = "browser"

[[macros]]
id = "folder"
label = "Folder"
command = "xdg-open"
args = ["/home/a"]

[[macros]]
id = "keys"
label = "Keys"
kind = "hotkey"
keys = ["a"]

[[macros]]
id = "mic"
label = "Mic"
kind = "mic"

[[macros]]
id = "vpn"
label = "VPN"
kind = "hotkey"
keys = ["v"]

[macros.switch]
when = "running"
command = "tunnel"

[[macros]]
id = "toggle"
label = "Toggle"
kind = "hotkey"
keys = ["t"]

[macros.switch]
when = "last_press"

[[macros]]
id = "check"
label = "Check"
kind = "hotkey"
keys = ["c"]

[macros.switch]
when = "check"
interpreter = "sh"
script = "true"

[[macros]]
id = "dictation"
label = "Dictation"
kind = "hotkey"
keys = ["d"]

[macros.switch]
when = "records"
program = "dictation-tool"
"#;

struct Pc {
    keeper: Keeper,
    buttons: Vec<MacroDefinition>,
    run: Option<u64>,
    sequence: u64,
}

impl Pc {
    fn new() -> Self {
        Self {
            keeper: Keeper::default(),
            buttons: MacroRegistry::from_toml(BUTTONS)
                .expect("buttons")
                .macros()
                .to_vec(),
            run: None,
            sequence: 0,
        }
    }

    /// What was read of the recordings of `program` at `now`.
    fn heard(&mut self, program: &str, on: Option<bool>, now: u64) {
        self.sequence += 1;
        let mut reading = Reading::new(self.sequence);
        reading.records.insert(program.to_string(), on);
        self.settle(Some(&reading), now);
    }

    /// The result of the check of button `id` at `now`, after the buttons were settled.
    fn check(&mut self, id: &str, on: Option<bool>, now: u64) {
        self.settle(None, now);
        self.keeper.checked(id, on);
        self.settle(None, now);
    }

    /// A press of button `id` that went well, at `now`, after the buttons were settled.
    fn press(&mut self, id: &str, now: u64) {
        self.settle(None, now);
        self.keeper.pressed(id, now);
        self.settle(None, now);
    }

    /// A reading of the browser program's processes and of its windows at
    /// `now`: `shown` is whether a window was seen, None where windows cannot
    /// be read. Returns whether a state a device is told has changed.
    fn browser(&mut self, browser: Seen, shown: Option<bool>, now: u64) -> bool {
        self.sequence += 1;
        let mut reading = Reading::new(self.sequence);
        reading.open.insert(("browser".into(), Vec::new()), browser);
        reading.shown.insert(("browser".into(), Vec::new()), shown);
        self.settle(Some(&reading), now)
    }

    /// Whether button `id` is opening now.
    fn opening_of(&self, id: &str) -> bool {
        self.keeper
            .list()
            .into_iter()
            .find(|state| state.macro_id == id)
            .expect("a state")
            .opening
    }

    /// A reading of the PC: the browser, the mic's mute and the tunnel.
    fn read(&mut self, browser: Seen, muted: Option<bool>, tunnel: Seen, now: u64) {
        self.sequence += 1;
        let mut reading = Reading::new(self.sequence);
        reading.open.insert(("browser".into(), Vec::new()), browser);
        reading.open.insert(("tunnel".into(), Vec::new()), tunnel);
        reading.muted.insert((Side::Mic, None), muted);
        self.settle(Some(&reading), now);
    }

    fn settle(&mut self, reading: Option<&Reading>, now: u64) -> bool {
        let run = self.run;
        self.keeper.settle(
            &self.buttons,
            |id| run.filter(|_| id == "browser"),
            reading,
            now,
        )
    }

    fn of(&self, id: &str) -> (SwitchState, u64, u64) {
        let state = self
            .keeper
            .list()
            .into_iter()
            .find(|state| state.macro_id == id)
            .expect("a state");
        (state.state(), state.since_ms, state.closed_at_ms)
    }
}

use SwitchState::{Off, On, Unknown};

#[test]
fn only_switches_and_buttons_that_open_a_program_have_a_state() {
    let mut pc = Pc::new();
    pc.settle(None, 10);
    let ids: Vec<String> = pc.keeper.list().into_iter().map(|s| s.macro_id).collect();
    assert_eq!(
        ids,
        ["browser", "mic", "vpn", "toggle", "check", "dictation"]
    );
    for id in ids {
        assert_eq!(pc.of(&id).0, Unknown, "{id}: nothing is read yet");
    }
}

#[test]
fn a_last_press_switch_is_unknown_and_each_press_that_went_well_turns_it_to_the_other_side() {
    let mut pc = Pc::new();
    pc.settle(None, 1000);
    assert_eq!(pc.of("toggle"), (Unknown, 0, 0));
    pc.press("toggle", 2000);
    assert_eq!(pc.of("toggle"), (On, 2000, 0));
    pc.press("toggle", 3000);
    assert_eq!(pc.of("toggle"), (Off, 3000, 0));
    pc.press("toggle", 4000);
    assert_eq!(pc.of("toggle"), (On, 4000, 0));
}

#[test]
fn a_last_press_is_not_read_from_the_pc_and_no_reading_changes_it() {
    let mut pc = Pc::new();
    pc.press("toggle", 2000);
    pc.read(Seen::Since(100), Some(true), Seen::Not, 3000);
    pc.read(Seen::Not, None, Seen::Not, 4000);
    assert_eq!(pc.of("toggle"), (On, 2000, 0));
}

#[test]
fn a_check_is_on_when_it_ends_well_off_when_it_ends_with_an_error_and_unknown_otherwise() {
    let mut pc = Pc::new();
    pc.settle(None, 1000);
    pc.check("check", Some(true), 2000);
    assert_eq!(pc.of("check"), (On, 2000, 0));
    pc.check("check", Some(false), 3000);
    assert_eq!(pc.of("check"), (Off, 3000, 0));
    pc.check("check", None, 4000);
    assert_eq!(pc.of("check"), (Unknown, 4000, 0));
    // The PC's own readings say nothing about a check.
    pc.check("check", Some(true), 5000);
    pc.read(Seen::Not, Some(true), Seen::Not, 6000);
    assert_eq!(pc.of("check"), (On, 5000, 0));
}

#[test]
fn a_records_switch_is_on_or_off_as_its_program_is_read_and_unknown_when_it_cannot_be_read() {
    let mut pc = Pc::new();
    pc.settle(None, 1000);
    pc.heard("dictation-tool", Some(true), 2000);
    assert_eq!(pc.of("dictation"), (On, 2000, 0));
    pc.heard("dictation-tool", Some(false), 3000);
    assert_eq!(pc.of("dictation"), (Off, 3000, 0));
    pc.heard("dictation-tool", None, 4000);
    assert_eq!(pc.of("dictation"), (Unknown, 4000, 0));
    // A reading of another program says nothing about this one.
    pc.heard("other-tool", Some(true), 5000);
    assert_eq!(pc.of("dictation"), (Unknown, 4000, 0));
}

#[test]
fn a_records_result_is_let_go_when_nobody_looks() {
    let mut pc = Pc::new();
    pc.heard("dictation-tool", Some(true), 2000);
    pc.keeper.forget();
    pc.settle(None, 9000);
    assert_eq!(pc.of("dictation"), (Unknown, 0, 0));
}

#[test]
fn a_check_result_is_let_go_when_nobody_looks() {
    let mut pc = Pc::new();
    pc.check("check", Some(true), 2000);
    pc.keeper.forget();
    pc.settle(None, 9000);
    assert_eq!(pc.of("check"), (Unknown, 0, 0));
}

#[test]
fn a_last_press_is_kept_while_nobody_looks_and_forgotten_only_with_the_app() {
    let mut pc = Pc::new();
    pc.press("toggle", 2000);
    pc.keeper.forget();
    pc.settle(None, 9000);
    assert_eq!(pc.of("toggle"), (On, 2000, 0));
    assert_eq!(pc.keeper.state_of("toggle"), SwitchState::On);
    assert_eq!(pc.keeper.state_of("missing"), SwitchState::Unknown);
}

#[test]
fn a_program_opened_elsewhere_is_on_since_it_started_and_closing_it_is_marked() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, None, Seen::Not, 100_000);
    assert_eq!(pc.of("browser"), (Off, 100_000, 0));
    pc.read(Seen::Since(95_000), None, Seen::Not, 101_000);
    assert_eq!(pc.of("browser"), (On, 95_000, 0));
    // Its oldest process ends and others stay: the time does not jump.
    pc.read(Seen::Since(99_000), None, Seen::Not, 102_000);
    assert_eq!(pc.of("browser"), (On, 95_000, 0));
    pc.read(Seen::Not, None, Seen::Not, 103_000);
    assert_eq!(pc.of("browser"), (Off, 103_000, 103_000));
    pc.read(Seen::Not, None, Seen::Not, 104_000);
    assert_eq!(pc.of("browser"), (Off, 103_000, 103_000));
}

#[test]
fn a_run_and_the_processes_of_a_program_are_one_state() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, None, Seen::Not, 1000);
    pc.run = Some(2000);
    pc.settle(None, 2000);
    assert_eq!(pc.of("browser"), (On, 2000, 0));
    pc.read(Seen::Since(2100), None, Seen::Not, 3000);
    assert_eq!(pc.of("browser"), (On, 2000, 0));
    // The run ends, the program hands over to processes that stay.
    pc.run = None;
    pc.read(Seen::Since(2100), None, Seen::Not, 4000);
    assert_eq!(pc.of("browser"), (On, 2000, 0));
    pc.read(Seen::Not, None, Seen::Not, 5000);
    assert_eq!(pc.of("browser"), (Off, 5000, 5000));
}

#[test]
fn a_run_that_ends_quickly_without_a_process_is_no_program_that_was_closed() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, None, Seen::Not, 1000);
    pc.run = Some(2000);
    pc.settle(None, 2000);
    pc.run = None;
    pc.read(Seen::Not, None, Seen::Not, 2400);
    assert_eq!(pc.of("browser"), (Off, 2400, 0));
    // One that stayed for a while and ended was closed, seen or not.
    pc.run = Some(10_000);
    pc.settle(None, 10_000);
    pc.run = None;
    pc.read(Seen::Not, None, Seen::Not, 16_000);
    assert_eq!(pc.of("browser"), (Off, 16_000, 16_000));
}

#[test]
fn a_starter_that_was_seen_but_gone_within_a_second_is_no_program_that_was_closed() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, None, Seen::Not, 1000);
    pc.run = Some(2000);
    pc.settle(None, 2000);
    pc.read(Seen::Since(2000), None, Seen::Not, 2010);
    pc.run = None;
    pc.read(Seen::Not, None, Seen::Not, 2500);
    assert_eq!(pc.of("browser"), (Off, 2500, 0));
    // A second is enough for one that was seen.
    pc.run = Some(3000);
    pc.settle(None, 3000);
    pc.read(Seen::Since(3000), None, Seen::Not, 3010);
    pc.run = None;
    pc.read(Seen::Not, None, Seen::Not, 4000);
    assert_eq!(pc.of("browser"), (Off, 4000, 4000));
}

#[test]
fn processes_that_cannot_be_read_claim_nothing_and_close_nothing() {
    let mut pc = Pc::new();
    pc.read(Seen::Since(500), None, Seen::Since(600), 1000);
    pc.read(Seen::Unreadable, None, Seen::Unreadable, 2000);
    assert_eq!(pc.of("browser").0, Unknown);
    assert_eq!(pc.of("vpn").0, Unknown);
    pc.read(Seen::Not, None, Seen::Not, 3000);
    assert_eq!(pc.of("browser"), (Off, 3000, 0));
}

#[test]
fn a_switch_is_on_off_or_unknown_as_it_is_read() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, Some(false), Seen::Since(5), 1000);
    assert_eq!(pc.of("mic"), (On, 1000, 0));
    assert_eq!(pc.of("vpn"), (On, 1000, 0));
    pc.read(Seen::Not, Some(true), Seen::Not, 2000);
    assert_eq!(pc.of("mic"), (Off, 2000, 0));
    assert_eq!(pc.of("vpn"), (Off, 2000, 0));
    pc.read(Seen::Not, Some(true), Seen::Not, 3000);
    assert_eq!(pc.of("mic"), (Off, 2000, 0), "the time of the last change");
    pc.read(Seen::Not, None, Seen::Not, 4000);
    assert_eq!(pc.of("mic"), (Unknown, 4000, 0));
}

#[test]
fn a_reading_that_began_before_another_does_not_overwrite_it() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, Some(true), Seen::Not, 1000);
    let mut earlier = Reading::new(0);
    earlier.muted.insert((Side::Mic, None), Some(false));
    assert!(!pc.settle(Some(&earlier), 2000));
    assert_eq!(pc.of("mic").0, Off);
}

#[test]
fn what_was_known_is_forgotten_when_nobody_looks_and_for_a_button_that_changed() {
    let mut pc = Pc::new();
    pc.read(Seen::Since(5), Some(false), Seen::Not, 1000);
    pc.read(Seen::Not, Some(false), Seen::Not, 2000);
    pc.keeper.forget();
    pc.settle(None, 3000);
    assert_eq!(pc.of("browser"), (Unknown, 0, 0));
    assert_eq!(pc.of("mic"), (Unknown, 0, 0));
    pc.read(Seen::Since(5), Some(false), Seen::Not, 4000);
    pc.buttons[0].command = "other".into();
    pc.buttons[3].device = Some("usb".into());
    pc.settle(None, 5000);
    assert_eq!(pc.of("browser").0, Unknown);
    assert_eq!(pc.of("mic").0, Unknown);
}

#[test]
fn a_change_is_said_once() {
    let mut pc = Pc::new();
    assert!(pc.settle(None, 1000), "the states appear");
    assert!(!pc.settle(None, 2000));
    let mut reading = Reading::new(1);
    reading.muted.insert((Side::Mic, None), Some(false));
    assert!(pc.settle(Some(&reading), 3000));
    assert!(!pc.settle(Some(&reading), 4000));
}

#[test]
fn a_program_that_starts_while_looked_at_is_opening_until_its_window_is_shown() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, Some(false), 1000);
    assert!(!pc.opening_of("browser"), "not open is not opening");
    pc.browser(Seen::Since(1500), Some(false), 2000);
    assert_eq!(pc.of("browser"), (On, 1500, 0));
    assert!(pc.opening_of("browser"));
    assert_eq!(
        pc.keeper.opening_programs(),
        [("browser".to_string(), Vec::new())]
    );
    pc.browser(Seen::Since(1500), Some(true), 3000);
    assert!(!pc.opening_of("browser"));
    assert!(pc.keeper.opening_programs().is_empty());
    // Once its window is seen the wait is over for good, even when the window goes.
    pc.browser(Seen::Since(1500), Some(false), 3500);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn opening_lasts_15_s_where_windows_can_be_read() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, Some(false), 1000);
    pc.browser(Seen::Since(1500), Some(false), 2000);
    pc.browser(Seen::Since(1500), Some(false), 4000);
    pc.browser(Seen::Since(1500), Some(false), 10_000);
    assert!(pc.opening_of("browser"), "still within 15 s of the start");
    pc.browser(Seen::Since(1500), Some(false), 16_499);
    assert!(pc.opening_of("browser"));
    pc.browser(Seen::Since(1500), Some(false), 16_500);
    assert!(!pc.opening_of("browser"));
    pc.browser(Seen::Since(1500), Some(true), 17_000);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn opening_lasts_3_s_where_windows_cannot_be_read() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, None, 1000);
    pc.browser(Seen::Since(1500), None, 2000);
    assert!(pc.opening_of("browser"));
    pc.browser(Seen::Since(1500), None, 4499);
    assert!(pc.opening_of("browser"));
    pc.browser(Seen::Since(1500), None, 4500);
    assert!(!pc.opening_of("browser"));
    // A window that is seen later does not bring the wait back.
    pc.browser(Seen::Since(1500), Some(true), 4600);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn a_program_that_is_open_at_the_first_reading_is_never_opening() {
    let mut pc = Pc::new();
    pc.browser(Seen::Since(900), Some(false), 1000);
    assert_eq!(pc.of("browser").0, On);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn a_program_seen_open_that_started_more_than_15_s_ago_is_never_opening() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, Some(false), 1000);
    pc.browser(Seen::Since(10_000), Some(false), 30_000);
    assert_eq!(pc.of("browser").0, On);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn a_run_started_by_a_press_is_opening_until_its_window_is_shown() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, Some(false), 1000);
    pc.run = Some(2000);
    pc.settle(None, 2000);
    assert_eq!(pc.of("browser"), (On, 2000, 0));
    assert!(pc.opening_of("browser"));
    pc.browser(Seen::Since(2100), Some(true), 3000);
    assert!(!pc.opening_of("browser"));
}

#[test]
fn a_program_that_ends_while_opening_is_not_opening_and_one_started_again_is() {
    let mut pc = Pc::new();
    pc.browser(Seen::Not, None, 1000);
    pc.browser(Seen::Since(1500), None, 2000);
    assert!(pc.opening_of("browser"));
    pc.browser(Seen::Not, None, 2500);
    assert_eq!(pc.of("browser").0, Off);
    assert!(!pc.opening_of("browser"));
    pc.browser(Seen::Since(4000), None, 4500);
    assert_eq!(pc.of("browser").0, On);
    assert!(pc.opening_of("browser"), "started again while looked at");
}

#[test]
fn only_program_buttons_are_ever_opening() {
    let mut pc = Pc::new();
    pc.read(Seen::Not, Some(true), Seen::Not, 1000);
    pc.read(Seen::Since(900), Some(false), Seen::Since(950), 2000);
    pc.heard("dictation-tool", Some(true), 2100);
    pc.press("toggle", 2200);
    pc.check("check", Some(true), 2300);
    assert!(pc.opening_of("browser"));
    for id in ["mic", "vpn", "toggle", "check", "dictation"] {
        assert!(!pc.opening_of(id), "{id} is never opening");
    }
}

#[test]
fn two_buttons_for_one_program_open_and_finish_their_wait_together() {
    let buttons = MacroRegistry::from_toml(
        "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"browser\"\n\n\
         [[macros]]\nid = \"b\"\nlabel = \"B\"\ncommand = \"browser\"\n",
    )
    .expect("buttons")
    .macros()
    .to_vec();
    let mut keeper = Keeper::default();
    let look = |keeper: &mut Keeper, sequence, seen, shown, now| {
        let mut reading = Reading::new(sequence);
        reading.open.insert(("browser".into(), Vec::new()), seen);
        reading.shown.insert(("browser".into(), Vec::new()), shown);
        keeper.settle(&buttons, |_| None, Some(&reading), now);
    };
    look(&mut keeper, 1, Seen::Not, Some(false), 1000);
    look(&mut keeper, 2, Seen::Since(1500), Some(false), 2000);
    let opening: Vec<bool> = keeper.list().iter().map(|state| state.opening).collect();
    assert_eq!(opening, [true, true]);
    assert_eq!(
        keeper.opening_programs(),
        [("browser".to_string(), Vec::new())]
    );
    look(&mut keeper, 3, Seen::Since(1500), Some(true), 2500);
    let opening: Vec<bool> = keeper.list().iter().map(|state| state.opening).collect();
    assert_eq!(opening, [false, false]);
}

#[test]
fn a_change_of_opening_is_news_as_a_change_of_state_is() {
    let mut pc = Pc::new();
    assert!(
        pc.browser(Seen::Not, Some(false), 1000),
        "the state appears"
    );
    assert!(
        pc.browser(Seen::Since(1500), Some(false), 2000),
        "on and opening"
    );
    assert!(
        pc.browser(Seen::Since(1500), Some(true), 3000),
        "no longer opening"
    );
    assert!(!pc.browser(Seen::Since(1500), Some(true), 3500));
}

/// Two mic buttons for one program read the program's microphone: on while its
/// recordings are live, off while they are muted, and unknown when it is not
/// recording, when its recordings are mixed and when they cannot be read.
#[test]
fn a_mic_of_one_program_is_on_live_off_muted_and_unknown_otherwise() {
    let buttons = MacroRegistry::from_toml(
        r#"
[[macros]]
id = "call"
label = "Call"
kind = "mic"

[macros.of]
command = "call-tool"

[[macros]]
id = "call-again"
label = "Call again"
kind = "mic"

[macros.of]
command = "call-tool"
"#,
    )
    .expect("buttons")
    .macros()
    .to_vec();
    let mut keeper = Keeper::default();
    let mut sequence = 0;
    let mut read = |keeper: &mut Keeper, mic: OfMic, now: u64| {
        sequence += 1;
        let mut reading = Reading::new(sequence);
        reading.mic_of.insert(("call-tool".into(), Vec::new()), mic);
        keeper.settle(&buttons, |_| None, Some(&reading), now);
    };
    let both = |keeper: &Keeper| (keeper.state_of("call"), keeper.state_of("call-again"));

    read(&mut keeper, OfMic::Live, 1);
    assert_eq!(
        both(&keeper),
        (On, On),
        "live recordings are on, for each button"
    );
    read(&mut keeper, OfMic::Muted, 2);
    assert_eq!(
        both(&keeper),
        (Off, Off),
        "a muted recording is off, for each button"
    );
    read(&mut keeper, OfMic::Not, 3);
    assert_eq!(
        both(&keeper),
        (Unknown, Unknown),
        "not recording claims nothing"
    );
    read(&mut keeper, OfMic::Live, 4);
    read(&mut keeper, OfMic::Mixed, 5);
    assert_eq!(
        both(&keeper),
        (Unknown, Unknown),
        "mixed recordings claim nothing"
    );
    read(&mut keeper, OfMic::Live, 6);
    read(&mut keeper, OfMic::Unreadable, 7);
    assert_eq!(
        both(&keeper),
        (Unknown, Unknown),
        "unreadable claims nothing"
    );

    let metadata = buttons[0].metadata();
    assert!(metadata.is_switch);
    assert_eq!(
        (metadata.on_word.as_str(), metadata.off_word.as_str()),
        ("On", "Muted")
    );
    assert!(
        metadata.warn_when_off,
        "a muted program's microphone is a warning"
    );
}
