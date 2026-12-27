use super::*;
use crate::buttons::way::Only;
use deck_host::macros::MacroKind;
use deck_host::macros::Switch;
use deck_host::programs::OPENER;

use crate::macros::command_line::join_line as join;

/// A folder path that is absolute on this PC.
fn absolute(rest: &str) -> String {
    if cfg!(windows) {
        format!(r"C:\{}", rest.replace('/', r"\"))
    } else {
        format!("/{rest}")
    }
}

fn program(name: &str, command: &str, args: &[&str]) -> Program {
    Program {
        name: name.into(),
        command: command.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        ..Program::default()
    }
}

fn form(kind: MacroKind) -> MacroForm {
    MacroForm {
        kind,
        ..MacroForm::default()
    }
}

fn text(pieces: &[Piece]) -> String {
    plain(pieces)
}

#[test]
fn a_program_is_named_as_the_list_names_it() {
    let list = [program("Sample Player", "/opt/sample/player", &["--fast"])];
    let mut form = form(MacroKind::Command);
    form.program = join("/opt/sample/player", &["--fast".to_string()]);
    let pieces = sentence(&form, Choice::Program, &list, None);
    assert_eq!(text(&pieces), "When you press it, Sample Player opens.");
    assert!(pieces.contains(&Piece::Strong("Sample Player".into())));
}

#[test]
fn a_program_not_in_the_list_is_named_by_its_file_name() {
    let mut form = form(MacroKind::Command);
    form.program = "/opt/tools/mytool --flag".into();
    assert_eq!(
        text(&sentence(&form, Choice::Program, &[], None)),
        "When you press it, mytool opens."
    );
}

#[test]
fn an_empty_or_broken_program_line_is_a_gap() {
    let mut form = form(MacroKind::Command);
    assert_eq!(
        text(&sentence(&form, Choice::Program, &[], None)),
        "When you press it, something opens."
    );
    form.program = "\"unclosed quote".into();
    assert_eq!(
        text(&sentence(&form, Choice::Program, &[], None)),
        "When you press it, something opens."
    );
}

#[test]
fn a_folder_is_named_by_its_last_part() {
    let mut form = form(MacroKind::Command);
    form.program = join(OPENER, &[absolute("srv/projects/Albums")]);
    assert_eq!(
        text(&sentence(&form, Choice::Folder, &[], None)),
        "When you press it, the folder Albums opens."
    );
    form.program = String::new();
    assert_eq!(
        text(&sentence(&form, Choice::Folder, &[], None)),
        "When you press it, the folder something opens."
    );
}

#[test]
fn a_website_is_its_address_without_the_scheme_and_www() {
    let mut form = form(MacroKind::Url);
    form.url = "https://www.youtube.com/watch?v=1".into();
    assert_eq!(
        text(&sentence(&form, Choice::Website, &[], None)),
        "When you press it, youtube.com/watch?v=1 opens in your browser."
    );
    form.url = "youtube.com".into();
    assert_eq!(
        text(&sentence(&form, Choice::Website, &[], None)),
        "When you press it, youtube.com opens in your browser."
    );
}

#[test]
fn a_website_that_is_not_a_valid_address_is_a_gap() {
    let mut form = form(MacroKind::Url);
    for url in ["", "https://", "ftp://example.com", "my site.com"] {
        form.url = url.into();
        assert_eq!(
            text(&sentence(&form, Choice::Website, &[], None)),
            "When you press it, something opens in your browser.",
            "for {url:?}"
        );
    }
}

#[test]
fn keys_are_named_as_the_window_names_them() {
    let mut form = form(MacroKind::Hotkey);
    form.chord = vec!["ctrl".into(), "c".into()];
    assert_eq!(
        text(&sentence(&form, Choice::Keys, &[], None)),
        "When you press it, your PC presses Ctrl + C."
    );
}

#[test]
fn held_keys_stay_down_while_the_finger_is_on_the_button() {
    let mut form = form(MacroKind::Hotkey);
    form.chord = vec!["ctrl".into(), "c".into()];
    form.hold = true;
    assert_eq!(
        text(&sentence(&form, Choice::Keys, &[], None)),
        "Your PC holds Ctrl + C for as long as you keep the button down."
    );
}

#[test]
fn keys_with_nothing_chosen_are_a_gap() {
    let form = form(MacroKind::Hotkey);
    assert_eq!(
        text(&sentence(&form, Choice::Keys, &[], None)),
        "When you press it, your PC presses something."
    );
}

#[test]
fn keys_and_a_mic_in_one_program_name_that_program() {
    let mut keys = form(MacroKind::Hotkey);
    keys.chord = vec!["alt".into(), "f4".into()];
    assert_eq!(
        text(&sentence(&keys, Choice::Keys, &[], Some("Pretend Call"))),
        "When you press it, Pretend Call gets Alt + F4."
    );
    assert_eq!(
        text(&sentence(
            &form(MacroKind::Mic),
            Choice::Mic,
            &[],
            Some("Pretend Call")
        )),
        "Each press turns your mic off and on, only in Pretend Call."
    );
}

/// The program a keys button or a mic is for is read from its form: the sentence
/// names it from the program list, or by its file name when the list has no such
/// program, and nothing has to be passed in.
#[test]
fn a_program_the_form_holds_is_named_in_the_sentence() {
    let to = deck_host::macros::KeysTo {
        command: "/opt/sample/pretend-call".into(),
        args: Vec::new(),
    };
    let list = [Program {
        name: "Pretend Call".into(),
        command: "/opt/sample/pretend-call".into(),
        ..Program::default()
    }];
    let mut keys = form(MacroKind::Hotkey);
    keys.chord = vec!["ctrl".into(), "c".into()];
    keys.to = Some(to.clone());
    assert_eq!(
        text(&sentence(&keys, Choice::Keys, &list, None)),
        "When you press it, Pretend Call gets Ctrl + C."
    );
    let mut mic = form(MacroKind::Mic);
    mic.of = Some(to);
    assert_eq!(
        text(&sentence(&mic, Choice::Mic, &list, None)),
        "Each press turns your mic off and on, only in Pretend Call."
    );
    assert_eq!(
        text(&sentence(&mic, Choice::Mic, &[], None)),
        "Each press turns your mic off and on, only in pretend-call."
    );
}

#[test]
fn the_mic_and_the_sound_turn_off_and_on() {
    assert_eq!(
        text(&sentence(&form(MacroKind::Mic), Choice::Mic, &[], None)),
        "Each press turns your mic off and on."
    );
    assert_eq!(
        text(&sentence(&form(MacroKind::Sound), Choice::Sound, &[], None)),
        "Each press turns the sound off and on."
    );
}

#[test]
fn the_pc_things_read_as_their_sentences() {
    let lock = form(MacroKind::Lock);
    let sleep = form(MacroKind::Sleep);
    let mut shot = form(MacroKind::Hotkey);
    shot.chord = vec!["print_screen".into()];
    assert_eq!(
        text(&sentence(&lock, Choice::Lock, &[], None)),
        "When you press it, your PC locks."
    );
    assert_eq!(
        text(&sentence(&sleep, Choice::Sleep, &[], None)),
        "When you press it, your PC goes to sleep."
    );
    assert_eq!(
        text(&sentence(&shot, Choice::Screenshot, &[], None)),
        "When you press it, your PC takes a screenshot."
    );
}

#[test]
fn the_music_keys_read_as_their_sentences() {
    let mut play = form(MacroKind::Hotkey);
    play.chord = vec!["play_pause".into()];
    let mut next = form(MacroKind::Hotkey);
    next.chord = vec!["next_track".into()];
    let mut previous = form(MacroKind::Hotkey);
    previous.chord = vec!["prev_track".into()];
    assert_eq!(
        text(&sentence(&play, Choice::PlayPause, &[], None)),
        "Each press plays or pauses your music or video."
    );
    assert_eq!(
        text(&sentence(&next, Choice::Next, &[], None)),
        "When you press it, the next song plays."
    );
    assert_eq!(
        text(&sentence(&previous, Choice::Previous, &[], None)),
        "When you press it, the previous song plays."
    );
}

#[test]
fn louder_and_quieter_follow_the_key_the_button_presses() {
    let mut up = form(MacroKind::Hotkey);
    up.chord = vec!["volume_up".into()];
    let mut down = form(MacroKind::Hotkey);
    down.chord = vec!["volume_down".into()];
    assert_eq!(
        text(&sentence(&up, Choice::Volume, &[], None)),
        "Each press makes it a little louder."
    );
    assert_eq!(
        text(&sentence(&down, Choice::Volume, &[], None)),
        "Each press makes it a little quieter."
    );
    assert_eq!(
        text(&sentence(
            &form(MacroKind::Hotkey),
            Choice::Volume,
            &[],
            None
        )),
        "Each press makes it a little something."
    );
}

#[test]
fn a_switch_turns_on_and_off_once_its_press_is_chosen() {
    let mut switch = form(MacroKind::Hotkey);
    switch.chord = vec!["ctrl".into(), "d".into()];
    switch.switch = Some(Switch::default());
    assert_eq!(
        text(&sentence(&switch, Choice::Keys, &[], None)),
        "Each press turns it on or off, with Ctrl + D."
    );
    let mut unchosen = form(MacroKind::Hotkey);
    unchosen.switch = Some(Switch::default());
    assert_eq!(
        text(&sentence(&unchosen, Choice::Keys, &[], None)),
        "When you press it, your PC presses something."
    );
}

#[test]
fn a_script_runs_when_it_has_text_and_is_a_gap_without() {
    let mut script = form(MacroKind::Script);
    script.script = "echo hi".into();
    assert_eq!(
        text(&sentence(&script, Choice::Script, &[], None)),
        "When you press it, your script runs."
    );
    script.script = "   ".into();
    assert_eq!(
        text(&sentence(&script, Choice::Script, &[], None)),
        "When you press it, something runs."
    );
    script.script = "x".repeat(deck_host::macros::script::MAX_SCRIPT_BYTES + 1);
    assert_eq!(
        text(&sentence(&script, Choice::Script, &[], None)),
        "When you press it, something runs."
    );
}

#[test]
fn a_form_of_another_kind_never_claims_the_choice_it_is_not() {
    let lock = form(MacroKind::Lock);
    assert_eq!(
        text(&sentence(&lock, Choice::Keys, &[], None)),
        "When you press it, your PC presses something."
    );
}

#[test]
fn every_kind_of_macro_has_a_sentence_for_its_choice() {
    let kinds = [
        (MacroKind::Command, Choice::Program),
        (MacroKind::Hotkey, Choice::Keys),
        (MacroKind::Url, Choice::Website),
        (MacroKind::Script, Choice::Script),
        (MacroKind::Mic, Choice::Mic),
        (MacroKind::Sound, Choice::Sound),
        (MacroKind::Lock, Choice::Lock),
        (MacroKind::Sleep, Choice::Sleep),
    ];
    for (kind, choice) in kinds {
        let pieces = sentence(&form(kind), choice, &[], None);
        assert!(!pieces.is_empty(), "{kind:?}");
        assert!(pieces.iter().any(|piece| matches!(piece, Piece::Plain(_))));
    }
}

#[test]
fn the_unfinished_page_sentences_have_gaps_where_the_answer_goes() {
    assert_eq!(
        text(&unfinished(&Page::What)),
        "When you press it, something"
    );
    // The page's own sentence has no full stop yet: it reads "presses" and a gap.
    assert_eq!(
        text(&unfinished(&Page::Keys {
            only: None,
            then: None
        })),
        "When you press it, your PC presses something"
    );
    assert_eq!(
        text(&unfinished(&Page::Keys {
            only: Some(Only {
                name: "Pretend Call".into(),
                to: deck_host::macros::KeysTo {
                    command: "/opt/sample/pretend-call".into(),
                    args: Vec::new(),
                },
            }),
            then: None
        })),
        "When you press it, Pretend Call gets something."
    );
    assert_eq!(
        text(&unfinished(&Page::Script)),
        "When you press it, something runs."
    );
}

#[test]
fn the_plain_text_reads_a_gap_as_something() {
    let pieces = [
        Piece::Plain("a ".into()),
        Piece::Strong("bold".into()),
        Piece::Gap,
    ];
    assert_eq!(plain(&pieces), "a boldsomething");
    assert_eq!(plain(&[]), "");
}

#[test]
fn an_address_text_drops_the_scheme_and_www_whatever_their_case() {
    assert_eq!(address_text("HTTPS://WWW.example.org/a"), "example.org/a");
    assert_eq!(address_text("http://example.org"), "example.org");
    assert_eq!(address_text("example.org"), "example.org");
}

#[test]
fn the_sound_and_the_pc_pages_say_what_is_not_answered_yet_as_a_gap() {
    assert_eq!(
        plain(&unfinished(&Page::Sound)),
        "When you press it, something"
    );
    assert_eq!(
        plain(&unfinished(&Page::Pc)),
        "When you press it, your PC something"
    );
}

/// A switch says what its press is: the keys, the program, or the script.
#[test]
fn a_switch_names_its_press_in_its_sentence() {
    let mut by_program = form(MacroKind::Command);
    by_program.program = "pretend-dictation --start".into();
    by_program.switch = Some(Switch::default());
    assert_eq!(
        text(&sentence(&by_program, Choice::Program, &[], None)),
        "Each press turns it on or off, with pretend-dictation."
    );
    let mut by_script = form(MacroKind::Script);
    by_script.script = "echo hi".into();
    by_script.switch = Some(Switch::default());
    assert_eq!(
        text(&sentence(&by_script, Choice::Script, &[], None)),
        "Each press turns it on or off, with your script."
    );
}

/// The keys page names the keys it recorded: its sentence has no gap once they are there.
#[test]
fn recorded_keys_are_named_on_the_keys_page() {
    let chord: Vec<String> = vec!["ctrl".into(), "c".into()];
    assert_eq!(
        text(&recorded_keys(&chord, None)),
        "When you press it, your PC presses Ctrl + C."
    );
    assert_eq!(
        text(&recorded_keys(&chord, Some("Pretend Call"))),
        "When you press it, Pretend Call gets Ctrl + C."
    );
}

/// One more step runs, and two or more run: the verb agrees with the count of the rest.
#[test]
fn the_steps_sentence_agrees_its_verb_with_the_count_of_the_rest() {
    use deck_host::macros::steps::{Action, Step};
    let step = || Step {
        name: String::new(),
        program: String::new(),
        action: Action::Wait { seconds: 1 },
    };
    let words = |steps: &[Step]| -> String {
        super::steps_said(steps)
            .iter()
            .map(|piece| match piece {
                super::Piece::Plain(text) | super::Piece::Strong(text) => text.clone(),
                super::Piece::Gap => String::new(),
            })
            .collect()
    };
    assert!(
        words(&[step(), step()]).ends_with("then 1 more step runs, one after another."),
        "{}",
        words(&[step(), step()])
    );
    assert!(
        words(&[step(), step(), step()]).ends_with("then 2 more steps run, one after another."),
        "{}",
        words(&[step(), step(), step()])
    );
}
