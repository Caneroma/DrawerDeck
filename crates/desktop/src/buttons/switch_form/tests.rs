use super::*;
use crate::buttons::way::options::{set_words, words_of};
use deck_host::macros::switch::Press;
use deck_host::macros::{Interpreter, MacroKind, Switch};

/// A program of the PC's list, as the list gives it.
fn program(command: &str, args: &[&str]) -> Program {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    Program {
        name: "Tool".into(),
        command: command.into(),
        runs_as: deck_host::programs::RunsAs::default(),
        args,
        ..Program::default()
    }
}

/// A switch that turns on and off with keys, and is on while `program` records.
fn records_form(program_name: &str) -> MacroForm {
    MacroForm {
        label: "Dictate".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "alt".into(), "x".into()],
        switch: Some(Switch {
            when: Some(When::Records {
                program: program_name.into(),
            }),
            ..Switch::default()
        }),
        ..MacroForm::default()
    }
}

fn ready(form: &MacroForm) -> bool {
    form.validate(&[]).is_empty()
}

#[test]
fn switched_on_it_knows_by_what_was_seen_or_else_by_the_last_press() {
    let mut form = MacroForm {
        label: "Dictate".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "x".into()],
        ..MacroForm::default()
    };
    know(&mut form, None);
    assert_eq!(way_index(&form), Some(5));
    assert_eq!(words_of(&form), ("On".to_string(), "Off".to_string()));
    assert!(ready(&form));
}

#[test]
fn the_way_is_one_of_six_and_changing_it_drops_what_the_old_one_had() {
    let mut form = records_form("tool");
    assert_eq!(way_index(&form), Some(0));
    set_way(&mut form, 0);
    assert_eq!(
        way_program_name(&form).as_deref(),
        Some("tool"),
        "same way keeps its program"
    );

    set_way(&mut form, 2);
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::Running {
            command: String::new(),
            args: Vec::new()
        })
    );
    set_way(&mut form, 5);
    assert_eq!(way_index(&form), Some(5));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::LastPress)
    );
    assert!(ready(&form), "last press with keys is a complete switch");
}

#[test]
fn a_switch_made_without_a_way_is_stored_as_last_press_and_is_finished() {
    let mut form = MacroForm {
        label: "Dictate".into(),
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "x".into()],
        ..MacroForm::default()
    };
    fill_words(&mut form);
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::LastPress),
        "a switch with no way yet remembers its last press"
    );
    assert_eq!(way_index(&form), Some(5));
    assert!(ready(&form), "the press is the whole of it");
}

#[test]
fn a_camera_or_a_playing_program_is_chosen_for_its_way_and_read_back() {
    let mut form = records_form("");
    set_way(&mut form, 1);
    set_way_program(&mut form, &program("/opt/tools/call-tool", &[]));
    assert_eq!(way_index(&form), Some(1));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::Camera {
            program: "call-tool".into()
        }),
        "a camera way names the program by the name the way finds again"
    );
    assert_eq!(way_program_name(&form).as_deref(), Some("call-tool"));

    set_way(&mut form, 3);
    set_way_program(&mut form, &program("/opt/tools/player", &[]));
    assert_eq!(way_index(&form), Some(3));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::Plays {
            program: "player".into()
        })
    );
    assert_eq!(way_program_name(&form).as_deref(), Some("player"));
    assert!(ready(&form));
}

#[test]
fn a_program_chosen_for_the_way_is_what_the_way_reads_back() {
    let mut form = records_form("");
    set_way(&mut form, 0);
    let dictation = Program {
        runs_as: deck_host::programs::RunsAs {
            names: vec!["dictation-tool".into()],
            ..Default::default()
        },
        ..program("/opt/tools/dictation-tool", &[])
    };
    set_way_program(&mut form, &dictation);
    assert_eq!(way_program_name(&form).as_deref(), Some("dictation-tool"));
    assert!(ready(&form), "the stored way is one the registry accepts");

    set_way(&mut form, 2);
    set_way_program(&mut form, &program("/opt/tools/runner", &["--quiet"]));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.when.clone()),
        Some(When::Running {
            command: "/opt/tools/runner".into(),
            args: vec!["--quiet".into()]
        })
    );
    assert_eq!(way_program_name(&form).as_deref(), Some("runner"));
    assert!(ready(&form));
}

#[test]
fn a_way_without_its_program_or_script_is_not_ready_yet() {
    let mut form = records_form("");
    assert!(!ready(&form), "a program is missing");
    set_way(&mut form, 4);
    assert!(!ready(&form), "a script is missing");
    form.switch.as_mut().expect("switch").when = Some(When::Check {
        interpreter: Interpreter::Sh,
        script: "exit 0".into(),
    });
    assert!(ready(&form));
}

#[test]
fn the_press_for_off_is_kept_only_when_it_is_chosen_and_is_stored_as_such() {
    let mut form = records_form("tool");
    assert_eq!(off_index(&form), None, "same press turns it off");
    set_off_press(&mut form, 0);
    assert_eq!(off_index(&form), Some(0));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.off_press.clone()),
        Some(Press::Keys(Vec::new()))
    );
    set_off_press(&mut form, 1);
    set_off_program(&mut form, &program("/opt/tools/stop", &["-q"]));
    assert_eq!(
        form.switch.as_ref().and_then(|s| s.off_press.clone()),
        Some(Press::Command {
            command: "/opt/tools/stop".into(),
            args: vec!["-q".into()]
        })
    );
    assert!(ready(&form));
    assert_eq!(off_program_shown(&form, &[]).as_deref(), Some("stop"));
    clear_off_press(&mut form);
    assert_eq!(off_index(&form), None);
    assert!(ready(&form));
}

#[test]
fn the_two_words_are_stored_on_the_switch_and_used_as_typed() {
    let mut form = records_form("tool");
    assert_eq!(
        words_of(&form),
        ("On".to_string(), "Off".to_string()),
        "the usual words"
    );
    set_words(&mut form, "Listening", "Off");
    assert_eq!(words_of(&form).0, "Listening");
    assert_eq!(words_of(&form).1, "Off");
    assert!(ready(&form), "the registry takes the words");
    let stored = tidy(&form).to_definition(&[]);
    assert_eq!(
        stored.switch.as_ref().map(|s| s.on.as_str()),
        Some("Listening")
    );
}

#[test]
fn a_way_chosen_fills_in_the_usual_words_and_keeps_words_the_person_set() {
    let mut form = MacroForm {
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "x".into()],
        ..MacroForm::default()
    };
    set_way(&mut form, 5);
    let switch = form.switch.clone().expect("a switch");
    assert_eq!((switch.on.as_str(), switch.off.as_str()), ("On", "Off"));
    set_words(&mut form, "Listening", "Off");
    set_way(&mut form, 0);
    assert_eq!(
        words_of(&form).0,
        "Listening",
        "a word the person set stays"
    );
    assert_eq!(words_of(&form).1, "Off");
}

#[test]
fn the_words_are_stored_trimmed_when_the_button_is_stored() {
    let mut form = records_form("tool");
    set_words(&mut form, "  Listening ", "Off");
    assert_eq!(
        words_of(&form).0,
        "  Listening ",
        "the field keeps what is typed"
    );
    let tidy = tidy(&form);
    assert_eq!(words_of(&tidy).0, "Listening");
    assert!(ready(&tidy));
}

#[test]
fn the_check_is_a_script_whose_language_is_the_one_its_text_looks_like() {
    let mut form = records_form("");
    set_way(&mut form, 4);
    assert_eq!(check_script(&form), "");
    set_check_script(&mut form, "#!/bin/sh\nexit 0\n");
    assert_eq!(check_script(&form), "#!/bin/sh\nexit 0\n");
    assert!(ready(&form));
}

#[test]
fn the_keys_and_the_script_for_off_are_kept_with_their_press() {
    let mut form = records_form("tool");
    set_off_press(&mut form, 0);
    assert!(off_keys(&form).is_empty());
    set_off_keys(&mut form, vec!["ctrl".into(), "q".into()]);
    assert_eq!(off_keys(&form), ["ctrl", "q"]);
    assert!(ready(&form));

    set_off_press(&mut form, 2);
    assert_eq!(
        off_script(&form),
        "",
        "a script that is not written is not ready"
    );
    assert!(!ready(&form));
    set_off_script(&mut form, "exit 0");
    assert_eq!(off_script(&form), "exit 0");
    assert!(ready(&form));
}

#[test]
fn the_way_shows_the_name_of_its_program_in_the_list_when_it_is_one() {
    let listed = Program {
        name: "Dictation Tool".into(),
        command: "/home/a/bin/dictation-tool".into(),
        runs_as: deck_host::programs::RunsAs {
            names: vec!["dictation-tool".into()],
            ..Default::default()
        },
        ..Program::default()
    };
    let list = [listed];
    assert_eq!(
        way_program_shown(&records_form("dictation-tool"), &list).as_deref(),
        Some("Dictation Tool")
    );
    assert_eq!(
        way_program_shown(&records_form("other-tool"), &list).as_deref(),
        Some("other-tool"),
        "a program that is not in the list is shown by its name"
    );
    assert_eq!(way_program_shown(&records_form(""), &list), None);
}

#[test]
fn the_program_for_off_shows_the_name_of_its_entry_in_the_list() {
    let listed = Program {
        name: "Dictation Tool".into(),
        command: "/home/a/bin/dictation-tool".into(),
        ..Program::default()
    };
    let mut form = records_form("tool");
    set_off_program(&mut form, &listed);
    assert_eq!(
        off_program_shown(&form, std::slice::from_ref(&listed)).as_deref(),
        Some("Dictation Tool")
    );
    assert_eq!(
        off_program_shown(&form, &[]).as_deref(),
        Some("dictation-tool")
    );
}
