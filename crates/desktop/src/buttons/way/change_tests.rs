//! The rules of "Change": what a choice keeps of a stored button, which page
//! its kind is changed on, and which result is the one the button has now.

use super::*;
use crate::buttons::choices::{Choice, Filled};
use crate::buttons::switch_form;
use crate::macros::model::MacroForm;
use deck_host::macros::registry::MacroKind;
use deck_host::macros::switch::{Switch, When};

/// What the app fills in for a website named Example: its name, picture and colour.
fn website_filled() -> Filled {
    Filled {
        name: "Example".into(),
        picture: "globe",
        colour: "blue",
    }
}

/// A stored website button as the column shows it, with the app's own look.
fn website(url: &str) -> MacroForm {
    MacroForm {
        id: "shop".into(),
        group: "Work".into(),
        description: "Opens the shop".into(),
        label: "Example".into(),
        icon: ":globe".into(),
        colour: "blue".into(),
        kind: MacroKind::Url,
        url: url.into(),
        ..MacroForm::default()
    }
}

/// What the way makes for a new website: its own name, picture and colour.
fn taken_website(url: &str) -> MacroForm {
    MacroForm {
        label: "Other".into(),
        icon: ":star".into(),
        colour: "violet".into(),
        kind: MacroKind::Url,
        url: url.into(),
        ..MacroForm::default()
    }
}

#[test]
fn a_change_keeps_the_id_group_and_description_of_the_stored_button() {
    let current = website("https://example.com");
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(made.id, "shop");
    assert_eq!(made.group, "Work");
    assert_eq!(made.description, "Opens the shop");
    assert_eq!(
        made.url, "https://other.test",
        "the new address is what the way took"
    );
}

#[test]
fn a_name_the_app_filled_in_is_replaced_by_the_new_choices_name() {
    let current = website("https://example.com");
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(made.label, "Other");
    assert_eq!(
        made.icon, ":star",
        "a picture the app filled in is the new choice's"
    );
    assert_eq!(
        made.colour, "violet",
        "a colour the app filled in is the new choice's"
    );
}

#[test]
fn a_name_the_person_typed_is_kept_when_the_choice_changes() {
    let mut current = website("https://example.com");
    current.label = "My shop".into();
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(made.label, "My shop");
}

#[test]
fn a_picture_and_a_colour_the_person_chose_are_kept() {
    let mut current = website("https://example.com");
    current.icon = ":heart".into();
    current.colour = "coral".into();
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(made.icon, ":heart");
    assert_eq!(made.colour, "coral");
}

#[test]
fn a_site_picture_the_person_chose_is_kept_with_its_hash() {
    let mut current = website("https://example.com");
    current.icon = ":star".into();
    current.site_icon = Some("abc123".into());
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(made.site_icon.as_deref(), Some("abc123"));
}

#[test]
fn ask_me_first_is_kept_for_a_choice_that_is_not_sleep_or_lock() {
    let mut current = website("https://example.com");
    current.confirm = true;
    let made = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert!(made.confirm);
}

#[test]
fn sleep_asks_first_when_it_is_chosen_and_lock_never_does() {
    let mut current = website("https://example.com");
    current.confirm = false;
    let mut taken = taken_website("");
    taken.kind = MacroKind::Sleep;
    taken.confirm = true;
    let asleep = made_form(&current, &website_filled(), &taken, Choice::Sleep);
    assert!(
        asleep.confirm,
        "a new Sleep asks first, as the choice makes it"
    );
    taken.kind = MacroKind::Lock;
    taken.confirm = false;
    current.confirm = true;
    let locked = made_form(&current, &website_filled(), &taken, Choice::Lock);
    assert!(!locked.confirm, "a new Lock never asks first");
}

#[test]
fn hold_them_down_is_kept_only_by_keys() {
    let mut current = website("https://example.com");
    current.hold = true;
    let mut taken = taken_website("");
    taken.kind = MacroKind::Hotkey;
    taken.chord = vec!["ctrl".into(), "k".into()];
    let for_keys = made_form(&current, &website_filled(), &taken, Choice::Keys);
    assert!(for_keys.hold, "the keys keep holding down");
    let for_website = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert!(!for_website.hold, "a website has no holding down");
}

#[test]
fn a_script_keeps_its_limit_when_it_stays_a_script() {
    let mut current = website("");
    current.kind = MacroKind::Script;
    current.timeout = "5 minutes".into();
    let mut taken = taken_website("");
    taken.kind = MacroKind::Script;
    taken.script = "echo new".into();
    taken.timeout = "none".into();
    let kept = made_form(&current, &website_filled(), &taken, Choice::Script);
    assert_eq!(kept.timeout, "5 minutes");
    assert_eq!(
        kept.script, "echo new",
        "the script text is the one the way took"
    );
    let other = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert_eq!(
        other.timeout,
        taken_website("").timeout,
        "a website takes no limit from the script"
    );
}

#[test]
fn the_extra_words_of_a_program_are_kept_for_the_same_program_only() {
    let mut current = website("");
    current.kind = MacroKind::Command;
    current.program = "player --fullscreen".into();
    let mut same = taken_website("");
    same.kind = MacroKind::Command;
    same.program = "player".into();
    let kept = made_form(&current, &website_filled(), &same, Choice::Program);
    assert_eq!(kept.program, "player --fullscreen");
    let mut other = same.clone();
    other.program = "calc".into();
    let replaced = made_form(&current, &website_filled(), &other, Choice::Program);
    assert_eq!(replaced.program, "calc");
}

#[test]
fn a_button_that_shows_on_and_off_keeps_that_while_it_stays_what_it_was() {
    let mut current = website("");
    current.kind = MacroKind::Hotkey;
    current.chord = vec!["ctrl".into(), "m".into()];
    current.switch = Some(Switch {
        on: "Listening".into(),
        off: "Silent".into(),
        ..Switch::default()
    });
    let mut taken = taken_website("");
    taken.kind = MacroKind::Hotkey;
    taken.chord = vec!["ctrl".into(), "n".into()];
    let made = made_form(&current, &website_filled(), &taken, Choice::Keys);
    assert_eq!(made.switch, current.switch, "other keys, the same switch");
    let not_keys = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert!(not_keys.switch.is_none());
}

#[test]
fn a_program_that_is_on_while_it_runs_is_the_program_now_chosen() {
    let mut current = command_form("player");
    switch_form::set_way(&mut current, 2);
    current.switch.as_mut().expect("a switch").when = Some(When::Running {
        command: "player".into(),
        args: Vec::new(),
    });
    let made = made_form(
        &current,
        &website_filled(),
        &command_form("calculator --x"),
        Choice::Program,
    );
    assert_eq!(
        made.switch.and_then(|switch| switch.when),
        Some(When::Running {
            command: "calculator".into(),
            args: vec!["--x".into()],
        })
    );
    // A way that a watch found is left as it is, also one that runs another program.
    current.switch.as_mut().expect("a switch").when = Some(When::Running {
        command: "daemon".into(),
        args: Vec::new(),
    });
    let made = made_form(
        &current,
        &website_filled(),
        &command_form("calculator"),
        Choice::Program,
    );
    assert_eq!(made.switch, current.switch);
    let way = Some(When::Records {
        program: "tool".into(),
    });
    current
        .switch
        .as_mut()
        .expect("a switch")
        .when
        .clone_from(&way);
    let made = made_form(
        &current,
        &website_filled(),
        &command_form("calculator"),
        Choice::Program,
    );
    assert_eq!(made.switch.and_then(|switch| switch.when), way);
}

#[test]
fn the_same_target_is_the_same_keys_address_or_program() {
    let keys = |chord: &[&str]| MacroForm {
        kind: MacroKind::Hotkey,
        chord: chord.iter().map(|k| k.to_string()).collect(),
        ..MacroForm::default()
    };
    assert!(same_target(&keys(&["ctrl", "k"]), &keys(&["ctrl", "k"])));
    assert!(!same_target(&keys(&["ctrl", "k"]), &keys(&["ctrl", "j"])));
    assert!(same_target(
        &website("https://a.test"),
        &website("https://a.test")
    ));
    assert!(!same_target(
        &website("https://a.test"),
        &website("https://b.test")
    ));
    let mut program = keys(&[]);
    program.kind = MacroKind::Command;
    program.program = "calc".into();
    let mut other = program.clone();
    other.program = "player".into();
    assert!(same_target(&program, &program));
    assert!(!same_target(&program, &other));
    assert!(
        !same_target(&program, &website("")),
        "a program is not a website"
    );
}

#[test]
fn each_choice_is_changed_on_the_page_of_its_kind_and_its_tab() {
    assert_eq!(page_of(Choice::Program), (Page::Open, Some(Tab::Programs)));
    assert_eq!(page_of(Choice::Website), (Page::Open, Some(Tab::Websites)));
    assert_eq!(page_of(Choice::Folder), (Page::Open, Some(Tab::Files)));
    let keys = Page::Keys {
        only: None,
        then: None,
    };
    assert_eq!(page_of(Choice::Keys), (keys, None));
    assert_eq!(page_of(Choice::Lock), (Page::Pc, None));
    assert_eq!(page_of(Choice::Sleep), (Page::Pc, None));
    assert_eq!(page_of(Choice::Screenshot), (Page::Pc, None));
    assert_eq!(page_of(Choice::Volume), (Page::Speaker(None), None));
    assert_eq!(page_of(Choice::Mic), (Page::Mic, None));
    assert_eq!(page_of(Choice::Talk), (Page::Mic, None));
    assert_eq!(page_of(Choice::Sound), (Page::Speaker(None), None));
    assert_eq!(page_of(Choice::PlayPause), (Page::Media, None));
    assert_eq!(page_of(Choice::Script), (Page::Script, None));
}

/// A command button whose program is `line`, as the file writes it.
fn command_form(line: &str) -> MacroForm {
    MacroForm {
        kind: MacroKind::Command,
        label: "App".into(),
        program: line.into(),
        ..MacroForm::default()
    }
}

#[test]
fn a_program_path_with_a_space_is_one_word_for_the_now_mark() {
    let stored = command_form(r#""/opt/My App/app" --x"#);
    assert!(same_target(&command_form(r#""/opt/My App/app""#), &stored));
    assert!(
        !same_target(&command_form(r#""/opt/Other App/app""#), &stored),
        "a different program with a space in its path is another program"
    );
    assert!(
        !same_target(&command_form("/opt/My"), &stored),
        "the first word alone is not the program"
    );
}

#[test]
fn a_line_that_cannot_be_split_has_no_now() {
    let broken = r#""/opt/My App/app"#;
    assert!(!same_target(&command_form(broken), &command_form(broken)));
}

#[test]
fn the_extra_words_of_a_quoted_program_are_kept_for_the_same_program() {
    let mut current = command_form(r#""/opt/My App/app" --fullscreen"#);
    current.kind = MacroKind::Command;
    let taken = command_form(r#""/opt/My App/app""#);
    let kept = made_form(&current, &website_filled(), &taken, Choice::Program);
    assert_eq!(kept.program, r#""/opt/My App/app" --fullscreen"#);
    let other = command_form(r#""/opt/Other App/app""#);
    let replaced = made_form(&current, &website_filled(), &other, Choice::Program);
    assert_eq!(replaced.program, r#""/opt/Other App/app""#);
}

#[test]
fn an_address_with_or_without_its_scheme_is_the_same_website() {
    assert!(same_target(
        &website("https://youtube.com"),
        &website("youtube.com")
    ));
    assert!(!same_target(
        &website("https://youtube.com"),
        &website("https://other.test")
    ));
}

#[test]
fn the_settings_the_window_cannot_show_are_kept_whatever_is_chosen() {
    // A folder the program starts in, its environment, a description and its time limit: the window
    // has no field for them, so no choice takes them away.
    let mut current = command_form("calculator");
    current.description = "Opens the sums".into();
    current.cwd = Some("/work".into());
    current.env.insert("A".into(), "1".into());
    current.program_limit = 30;
    let mut other = command_form("browser");
    other.label = "Browser".into();
    let changed = made_form(&current, &website_filled(), &other, Choice::Program);
    assert_eq!(changed.description, "Opens the sums");
    assert_eq!(changed.cwd.as_deref(), Some("/work"));
    assert_eq!(changed.env.get("A").map(String::as_str), Some("1"));
    assert_eq!(changed.program_limit, 30);
    let back = made_form(
        &changed,
        &website_filled(),
        &command_form("calculator"),
        Choice::Program,
    );
    assert_eq!(
        back.cwd.as_deref(),
        Some("/work"),
        "back to the first program keeps them too"
    );
    assert_eq!(back.program, "calculator");
}

#[test]
fn the_program_keys_go_to_is_the_one_the_keys_page_says() {
    let mut current = taken_website("");
    current.kind = MacroKind::Hotkey;
    current.chord = vec!["ctrl".into(), "k".into()];
    current.to = Some(deck_host::macros::KeysTo {
        command: "discord".into(),
        args: vec!["--start-minimized".into()],
    });
    let again = made_form(&current, &website_filled(), &current, Choice::Keys);
    assert_eq!(again.to, current.to, "the program stays with the keys");
    let mut everywhere = current.clone();
    everywhere.to = None;
    let now = made_form(&current, &website_filled(), &everywhere, Choice::Keys);
    assert_eq!(now.to, None);
    let website = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert!(website.to.is_none(), "a website has no program for keys");
}

#[test]
fn a_program_of_a_mic_is_kept_while_the_button_stays_a_mic_and_not_for_another_kind() {
    // The program a mic button mutes is kept as the form has it, like a keys button's.
    let mut current = taken_website("");
    current.kind = MacroKind::Mic;
    current.of = Some(deck_host::macros::KeysTo {
        command: "call-tool".into(),
        args: vec!["--room".into(), "1".into()],
    });
    let mut taken = current.clone();
    taken.of = None;
    let mut mic_filled = website_filled();
    mic_filled.picture = "mic";
    let again = made_form(&current, &mic_filled, &taken, Choice::Mic);
    assert_eq!(again.of, current.of, "the mic stays with its program");

    let mut taken_sound = taken.clone();
    taken_sound.kind = MacroKind::Sound;
    let sound = made_form(&current, &mic_filled, &taken_sound, Choice::Sound);
    assert!(sound.of.is_none(), "a sound button has no program of a mic");
    let website = made_form(
        &current,
        &website_filled(),
        &taken_website("https://other.test"),
        Choice::Website,
    );
    assert!(website.of.is_none(), "a website has no program of a mic");
}

/// A program for keys is kept while the button stays keys, and dropped when the
/// keys become a volume key or anything else; a mic's program is kept only while
/// the button stays a mic.
#[test]
fn a_program_for_keys_or_a_mic_is_kept_only_while_the_button_stays_that_kind() {
    let to = deck_host::macros::KeysTo {
        command: "/opt/sample/player".into(),
        args: Vec::new(),
    };
    let mut current = taken_website("");
    current.kind = MacroKind::Hotkey;
    current.chord = vec!["ctrl".into(), "c".into()];
    current.to = Some(to.clone());
    let mut taken = current.clone();
    let kept = made_form(&current, &website_filled(), &taken, Choice::Keys);
    assert_eq!(
        kept.to,
        Some(to.clone()),
        "keys stay keys: the program stays"
    );
    taken.to = None;
    let mut volume = taken.clone();
    volume.chord = vec!["volume_up".into()];
    let quieter = made_form(&current, &website_filled(), &volume, Choice::Volume);
    assert_eq!(quieter.to, None, "a volume key is not for one program");

    let mut mic = website("https://example.com");
    mic.kind = MacroKind::Mic;
    mic.of = Some(to.clone());
    let mut mic_taken = mic.clone();
    mic_taken.of = None;
    let kept_mic = made_form(&mic, &website_filled(), &mic_taken, Choice::Mic);
    assert_eq!(
        kept_mic.of,
        Some(to),
        "a mic stays a mic: its program stays"
    );
    let sound = made_form(&mic, &website_filled(), &taken_website(""), Choice::Sound);
    assert_eq!(sound.of, None, "a sound is not for one program");
}

/// A logo is not a look the person chose: another website drops it with its colour, the same one
/// keeps it.
#[test]
fn a_logo_stays_with_its_website_only() {
    let mut current = website("https://one.example");
    current.look_from = Some(deck_host::macros::registry::LookFrom::Site);
    current.site_icon = Some("abc123".into());
    current.icon.clear();
    current.colour = "#AC93FF".into();
    let from = website_filled();

    let taken = website("https://two.example");
    let made = made_form(&current, &from, &taken, Choice::Website);
    assert_eq!((made.look_from, made.site_icon), (None, None));
    assert_eq!((&made.icon, &made.colour), (&taken.icon, &taken.colour));

    let same = website("https://one.example");
    let made = made_form(&current, &from, &same, Choice::Website);
    assert_eq!(made.look_from, current.look_from);
    assert_eq!(
        (made.site_icon, made.icon.as_str()),
        (current.site_icon, "")
    );
    assert_eq!(made.colour, "#AC93FF");
}

/// A logo under an own colour is not refreshed (`look_from` is empty), and stays all the same
/// while the address is the same.
#[test]
fn a_logo_under_an_own_colour_stays_with_its_website() {
    let mut current = website("https://one.example");
    current.site_icon = Some("abc123".into());
    current.icon.clear();
    current.colour = "#FF7A66".into();

    let same = website("https://one.example");
    let made = made_form(&current, &website_filled(), &same, Choice::Website);
    assert_eq!((made.icon.as_str(), made.look_from), ("", None));
    assert_eq!(made.site_icon.as_deref(), Some("abc123"));
    assert_eq!(made.colour, "#FF7A66");
}
