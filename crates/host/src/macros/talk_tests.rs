//! The bookkeeping of the talk buttons' holds, per microphone: what the mic must be
//! depends on the holds on it and on the talk buttons that use it, and a closed
//! hold is the last one of its button only when no other hold of it is left.

use super::super::registry::WhileHeld;
use super::{Mic, Talks};

fn program() -> Mic {
    Some(("chat-tool".to_string(), Vec::new()))
}

#[test]
fn a_talk_button_that_opens_the_mic_while_held_rests_muted() {
    let talks = Talks::default();
    let rest = [WhileHeld::Open];
    assert!(!talks.mic_open(&None, &rest), "rests muted");
    let token = talks.add("talk", WhileHeld::Open, None);
    assert!(talks.mic_open(&None, &rest), "open while held");
    assert!(talks.remove(token).is_some());
    assert!(!talks.mic_open(&None, &rest), "muted again");
}

#[test]
fn a_talk_button_that_mutes_while_held_rests_open() {
    let talks = Talks::default();
    let rest = [WhileHeld::Muted];
    assert!(talks.mic_open(&None, &rest), "rests open");
    let token = talks.add("quiet", WhileHeld::Muted, None);
    assert!(!talks.mic_open(&None, &rest), "muted while held");
    talks.remove(token);
    assert!(talks.mic_open(&None, &rest));
}

/// Two holders keep the mic open until the last one lets go.
#[test]
fn two_holders_keep_the_mic_until_the_last_lets_go() {
    let talks = Talks::default();
    let rest = [WhileHeld::Open];
    let first = talks.add("talk", WhileHeld::Open, None);
    let second = talks.add("talk", WhileHeld::Open, None);
    talks.remove(first);
    assert!(talks.mic_open(&None, &rest), "the other still holds it");
    talks.remove(second);
    assert!(!talks.mic_open(&None, &rest));
}

/// Two talk buttons on one mic count together: letting go of one does not mute
/// the mic while the other is held.
#[test]
fn two_buttons_on_one_mic_count_together() {
    let talks = Talks::default();
    let rest = [WhileHeld::Open, WhileHeld::Open];
    let one = talks.add("one", WhileHeld::Open, None);
    let two = talks.add("two", WhileHeld::Open, None);
    talks.remove(one);
    assert!(talks.mic_open(&None, &rest), "two still holds the mic open");
    talks.remove(two);
    assert!(!talks.mic_open(&None, &rest));
}

/// While held, a `muted` hold wins over an `open` one.
#[test]
fn muted_while_held_wins_over_open_while_held() {
    let talks = Talks::default();
    let rest = [WhileHeld::Open, WhileHeld::Muted];
    let open = talks.add("talk", WhileHeld::Open, None);
    assert!(talks.mic_open(&None, &rest));
    let muted = talks.add("quiet", WhileHeld::Muted, None);
    assert!(!talks.mic_open(&None, &rest), "the muted hold wins");
    talks.remove(muted);
    assert!(
        talks.mic_open(&None, &rest),
        "open again with only the open hold"
    );
    talks.remove(open);
}

/// With no hold, the mic rests muted when any of its buttons is an `open` one.
#[test]
fn an_open_button_on_the_mic_rests_it_muted() {
    let talks = Talks::default();
    assert!(!talks.mic_open(&None, &[WhileHeld::Muted, WhileHeld::Open]));
    assert!(talks.mic_open(&None, &[WhileHeld::Muted]));
}

/// A hold ends once, only for its own button, and says whether another hold of
/// the same button is left.
#[test]
fn a_hold_ends_once_and_says_whether_its_button_has_others() {
    let talks = Talks::default();
    let token = talks.add("talk", WhileHeld::Open, None);
    let other = talks.add("other", WhileHeld::Open, None);
    let again = talks.add("talk", WhileHeld::Open, None);
    assert!(talks.holds(token));
    let removed = talks.remove(token).expect("ends");
    assert!(removed.button_has_others, "the same button is held again");
    assert!(talks.remove(token).is_none(), "ends once");
    let last = talks.remove(again).expect("ends");
    assert!(!last.button_has_others);
    assert!(talks.holds(other));
}

/// The mic of a program's talk button is that program's, and not the PC's.
#[test]
fn a_talk_button_of_a_program_holds_that_programs_mic_only() {
    let talks = Talks::default();
    let rest = [WhileHeld::Open];
    let token = talks.add("chat", WhileHeld::Open, program());
    assert!(talks.mic_open(&program(), &rest));
    assert!(!talks.mic_open(&None, &rest), "the PC's mic is not held");
    talks.remove(token);
}

/// Setting a mic is counted, so that a try that is no longer the newest gives up.
#[test]
fn every_change_of_a_mic_is_counted_for_that_mic_only() {
    let talks = Talks::default();
    let before = talks.change_count(&None);
    let token = talks.add("talk", WhileHeld::Open, None);
    assert_eq!(talks.change_count(&None), before + 1);
    assert_eq!(talks.change_count(&program()), 0);
    talks.remove(token);
    assert_eq!(talks.change_count(&None), before + 2);
}

mod file {
    use deck_protocol::Control;

    use super::super::super::MacroSettings;
    use super::super::super::registry::{MacroKind, MacroRegistry, WhileHeld};
    use super::super::super::service::MacroService;
    use super::super::super::tiles::{Size, size_of, sizes_for};

    fn talk(body: &str) -> String {
        format!("[[macros]]\nid = \"talk\"\nlabel = \"Talk\"\nkind = \"talk\"\n{body}")
    }

    fn error_of(text: &str) -> String {
        MacroRegistry::from_toml(text)
            .expect_err("the file is refused")
            .to_string()
    }

    #[test]
    fn a_talk_tile_is_one_tile_held_and_never_run() {
        let registry = MacroRegistry::from_toml(&talk("")).expect("valid macros");
        let definition = registry.get("talk").expect("button");
        assert_eq!(definition.kind, MacroKind::Talk);
        assert_eq!(sizes_for(definition), [Size::new(1, 1)]);
        assert_eq!(size_of(definition), Size::new(1, 1));

        let metadata = &registry.metadata()[0];
        assert_eq!(metadata.control, Control::Talk as i32);
        assert_eq!(Control::Talk as i32, 7);
        assert!(metadata.holds_keys, "a finger holds it");
        assert!(!metadata.warn_when_off, "a muted mic is what it is for");
        assert!(metadata.is_switch, "its state is the mic");

        let service = MacroService::new(registry, MacroSettings::default());
        let refused = service
            .run("talk", false)
            .expect_err("a talk tile is not run");
        assert!(refused.to_string().contains("held, not run"), "{refused}");
    }

    #[test]
    fn while_held_is_open_or_muted_and_open_when_it_is_not_written() {
        let registry = MacroRegistry::from_toml(&talk("")).expect("valid macros");
        assert_eq!(registry.get("talk").expect("button").while_held, None);
        let muted = MacroRegistry::from_toml(&talk("while_held = \"muted\"\n")).expect("valid");
        assert_eq!(
            muted.get("talk").expect("button").while_held,
            Some(WhileHeld::Muted)
        );
        let error = error_of(&talk("while_held = \"loud\"\n"));
        assert!(error.contains("open or muted"), "{error}");
    }

    #[test]
    fn while_held_is_for_a_talk_tile_only() {
        let text =
            "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\nwhile_held = \"open\"\n";
        let error = error_of(text);
        assert!(error.contains("while_held"), "{error}");
    }

    #[test]
    fn a_device_is_told_that_a_talk_tile_mutes_while_held_only_when_it_does() {
        let held = |body: &str| {
            MacroRegistry::from_toml(&talk(body))
                .expect("valid macros")
                .metadata()[0]
                .held_mutes
        };
        assert!(held("while_held = \"muted\"\n"), "muted while held");
        assert!(!held("while_held = \"open\"\n"), "open while held");
        assert!(!held(""), "open while held when nothing is written");
        let mic =
            MacroRegistry::from_toml("[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n")
                .expect("valid macros")
                .metadata()[0]
                .held_mutes;
        assert!(!mic, "a mic tile is not a talk tile");
    }

    #[test]
    fn a_talk_tile_takes_no_command_keys_device_or_confirm() {
        for body in [
            "command = \"app\"\n",
            "keys = [\"a\"]\n",
            "device = \"out\"\n",
            "hold = true\n",
            "switch = { when = \"x\" }\n",
            "timeout_secs = 5\n",
        ] {
            let problem = error_of(&talk(body));
            assert!(problem.contains("not valid"), "{body}: {problem}");
        }
        let confirm = error_of(&talk("confirm = true\n"));
        assert!(confirm.contains("confirm"), "{confirm}");
    }

    #[test]
    fn a_talk_tile_keeps_its_mic_of_one_program_and_its_mode_and_writes_back_the_same() {
        let text = talk(
            "while_held = \"muted\"\ngroup = \"Calls\"\n[macros.of]\ncommand = \"chat-tool\"\nargs = [\"--call\"]\n[macros.place]\nat = [1, 2]\n",
        );
        let registry = MacroRegistry::from_toml(&text).expect("valid macros");
        let written = registry.to_toml();
        assert!(written.contains("kind = \"talk\""), "{written}");
        assert!(written.contains("while_held = \"muted\""), "{written}");
        let again = MacroRegistry::from_toml(&written).expect("the written file loads");
        assert_eq!(again.macros(), registry.macros());
        let of = again.get("talk").expect("talk").of.as_ref().expect("of");
        assert_eq!(of.command, "chat-tool");
        assert_eq!(of.args, ["--call"]);
    }
}
