use super::*;

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_recorder_that_is_not_listening_takes_nothing() {
    let mut rec = Recorder::default();
    let committed = rec.frame(&[key(Key::C, true, ctrl())], ctrl());
    assert_eq!(committed, None);
    assert!(rec.keys().is_empty());
}

#[test]
fn a_modifier_held_alone_shows_its_caps_while_it_is_down_and_nothing_is_recorded() {
    let mut rec = Recorder::listening();
    assert_eq!(rec.frame(&[], ctrl()), None);
    assert_eq!(rec.keys(), words(&["ctrl"]).as_slice());
    assert!(!rec.recorded());
    // Let go without another key: the caps go, and the page is still listening.
    assert_eq!(rec.frame(&[], Modifiers::NONE), None);
    assert!(rec.keys().is_empty());
    assert!(rec.is_listening());
}

#[test]
fn a_key_with_its_modifiers_shows_while_down_and_is_recorded_when_let_go() {
    let mut rec = Recorder::listening();
    assert_eq!(rec.frame(&[key(Key::C, true, ctrl())], ctrl()), None);
    assert_eq!(rec.keys(), words(&["ctrl", "c"]).as_slice());
    assert!(!rec.recorded());
    let committed = rec.frame(&[key(Key::C, false, ctrl())], ctrl());
    assert_eq!(committed, Some(words(&["ctrl", "c"])));
    assert!(rec.recorded());
    assert!(!rec.is_listening());
}

#[test]
fn a_plain_key_is_recorded_on_its_own() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::F4, true, Modifiers::NONE)], Modifiers::NONE);
    let committed = rec.frame(&[key(Key::F4, false, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(committed, Some(words(&["f4"])));
}

#[test]
fn the_chord_is_the_one_pressed_even_when_a_modifier_is_let_go_first() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::C, true, ctrl())], ctrl());
    // Ctrl is let go before C: the chord stays Ctrl + C.
    assert_eq!(rec.frame(&[], Modifiers::NONE), None);
    assert_eq!(rec.keys(), words(&["ctrl", "c"]).as_slice());
    assert_eq!(
        rec.frame(&[key(Key::C, false, Modifiers::NONE)], Modifiers::NONE),
        Some(words(&["ctrl", "c"]))
    );
}

#[test]
fn modifiers_are_named_in_the_host_order_ctrl_alt_shift() {
    let mut rec = Recorder::listening();
    let all = Modifiers {
        ctrl: true,
        alt: true,
        shift: true,
        ..Modifiers::NONE
    };
    rec.frame(&[key(Key::ArrowLeft, true, all)], all);
    assert_eq!(
        rec.keys(),
        words(&["ctrl", "alt", "shift", "left"]).as_slice()
    );
}

#[test]
fn escape_with_a_modifier_is_a_chord_and_a_plain_escape_is_not_taken() {
    let mut rec = Recorder::listening();
    assert_eq!(
        rec.frame(&[key(Key::Escape, true, Modifiers::NONE)], Modifiers::NONE),
        None,
        "a plain Esc goes back: the sheet takes it first"
    );
    assert!(rec.keys().is_empty());
    rec.frame(&[key(Key::Escape, true, ctrl())], ctrl());
    assert_eq!(
        rec.frame(&[key(Key::Escape, false, ctrl())], ctrl()),
        Some(words(&["ctrl", "escape"]))
    );
}

#[test]
fn enter_and_the_arrows_are_recorded_like_any_key() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::Enter, true, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(
        rec.frame(&[key(Key::Enter, false, Modifiers::NONE)], Modifiers::NONE),
        Some(words(&["enter"]))
    );
}

#[test]
fn a_key_the_host_does_not_know_is_refused_in_a_sentence_and_nothing_is_recorded() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::Colon, true, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(rec.refused(), Some(CANNOT_RECORD));
    assert_eq!(
        rec.frame(&[key(Key::Colon, false, Modifiers::NONE)], Modifiers::NONE),
        None
    );
    assert!(!rec.recorded());
    assert!(rec.is_listening());
}

#[test]
fn a_repeat_of_a_held_key_is_not_a_new_press() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::A, true, Modifiers::NONE)], Modifiers::NONE);
    let repeat = Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(rec.frame(&[repeat], Modifiers::NONE), None);
    assert_eq!(
        rec.frame(&[key(Key::A, false, Modifiers::NONE)], Modifiers::NONE),
        Some(words(&["a"]))
    );
}

#[test]
fn a_release_of_a_key_that_was_not_pressed_here_records_nothing() {
    let mut rec = Recorder::listening();
    assert_eq!(
        rec.frame(&[key(Key::C, false, ctrl())], ctrl()),
        None,
        "a Ctrl + C from before the page was there"
    );
    assert!(rec.is_listening());
}

#[test]
fn listening_again_clears_what_was_recorded() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::C, true, ctrl())], ctrl());
    rec.frame(&[key(Key::C, false, ctrl())], ctrl());
    assert!(rec.recorded());
    rec.listen();
    assert!(rec.is_listening());
    assert!(!rec.recorded());
    assert!(rec.keys().is_empty());
    assert_eq!(rec.refused(), None);
}

#[test]
fn a_key_taken_after_the_recording_is_done_changes_nothing() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::C, true, ctrl())], ctrl());
    rec.frame(&[key(Key::C, false, ctrl())], ctrl());
    assert_eq!(rec.frame(&[key(Key::V, true, ctrl())], ctrl()), None);
    assert_eq!(rec.keys(), words(&["ctrl", "c"]).as_slice());
}

#[test]
fn a_tab_with_ctrl_is_recorded_though_a_plain_tab_is_the_keyboard_of_the_page() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::Tab, true, ctrl())], ctrl());
    assert_eq!(
        rec.frame(&[key(Key::Tab, false, ctrl())], ctrl()),
        Some(words(&["ctrl", "tab"]))
    );
}

/// Ctrl + C, Ctrl + X and Ctrl + V reach the page as copy, cut and paste events, with no key
/// event and no modifiers, so the modifiers held in the frame make the chord.
#[test]
fn copy_cut_and_paste_events_record_ctrl_with_the_keys_of_the_frame() {
    for (event, key) in [
        (Event::Copy, "c"),
        (Event::Cut, "x"),
        (Event::Paste(String::new()), "v"),
    ] {
        let mut rec = Recorder::listening();
        assert_eq!(
            rec.frame(std::slice::from_ref(&event), ctrl()),
            Some(words(&["ctrl", key])),
            "{event:?}"
        );
        assert!(rec.recorded());
        assert!(!rec.is_listening());
    }
}

/// With nothing to paste, Ctrl + V sends no event when pressed, only a release of V:
/// that release is Ctrl + V when Ctrl is held.
#[test]
fn a_release_of_v_with_ctrl_held_is_ctrl_v_when_nothing_was_pressed_here() {
    let mut rec = Recorder::listening();
    assert_eq!(
        rec.frame(&[key(Key::V, false, ctrl())], ctrl()),
        Some(words(&["ctrl", "v"]))
    );
}

#[test]
fn a_release_of_v_without_ctrl_records_nothing() {
    let mut rec = Recorder::listening();
    assert_eq!(
        rec.frame(&[key(Key::V, false, Modifiers::NONE)], Modifiers::NONE),
        None
    );
    assert!(rec.is_listening());
}

/// The modifier keys come as key events of their own (egui's ControlLeft and the rest): they are
/// shown as caps while held, and are never refused.
#[test]
fn a_modifier_key_pressed_on_its_own_is_not_refused_and_shows_its_caps() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::ControlLeft, true, ctrl())], ctrl());
    assert_eq!(rec.refused(), None);
    assert_eq!(rec.keys(), words(&["ctrl"]).as_slice());
    assert_eq!(
        rec.frame(
            &[key(Key::ControlLeft, false, Modifiers::NONE)],
            Modifiers::NONE
        ),
        None
    );
    assert_eq!(rec.refused(), None);
    assert!(rec.keys().is_empty());
}

/// The Windows or Super key cannot be recorded here: the page says so, in a sentence.
#[test]
fn the_super_key_is_said_not_to_record() {
    let mut rec = Recorder::listening();
    rec.frame(
        &[key(Key::SuperLeft, true, Modifiers::NONE)],
        Modifiers::NONE,
    );
    assert_eq!(rec.refused(), Some(CANNOT_RECORD_SUPER));
    assert_eq!(
        rec.frame(
            &[key(Key::SuperLeft, false, Modifiers::NONE)],
            Modifiers::NONE
        ),
        None
    );
    assert!(!rec.recorded());
}

/// A recording that works says nothing of an earlier key that could not be recorded.
#[test]
fn a_chord_that_is_recorded_clears_the_sentence_of_an_earlier_refusal() {
    let mut rec = Recorder::listening();
    rec.frame(&[key(Key::Colon, true, Modifiers::NONE)], Modifiers::NONE);
    assert_eq!(rec.refused(), Some(CANNOT_RECORD));
    rec.frame(&[Event::Copy], ctrl());
    assert_eq!(rec.refused(), None);
    assert!(rec.recorded());
}

#[test]
fn keys_a_button_has_stay_while_no_key_is_pressed_and_a_key_replaces_them() {
    let mut recorder = Recorder::with_keys(vec!["ctrl".into(), "k".into()]);
    assert!(recorder.frame(&[], Modifiers::NONE).is_none());
    assert_eq!(
        recorder.keys(),
        &["ctrl".to_string(), "k".to_string()][..],
        "nothing held: the keys stay"
    );
    assert!(
        !recorder.recorded(),
        "nothing is recorded until a key is pressed"
    );
    let held = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    recorder.frame(&[], held);
    assert_eq!(
        recorder.keys(),
        ["shift".to_string()],
        "a modifier held replaces them, as a new recording shows it"
    );
    recorder.frame(&[], Modifiers::NONE);
    assert!(
        recorder.keys().is_empty(),
        "let go, nothing is shown until a key is recorded"
    );
}

#[test]
fn a_key_pressed_and_let_go_records_its_chord_over_the_keys_a_button_has() {
    let mut recorder = Recorder::with_keys(vec!["ctrl".into(), "k".into()]);
    let ctrl_m = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    recorder.frame(&[key(Key::M, true, ctrl_m)], ctrl_m);
    recorder.frame(&[key(Key::M, false, ctrl_m)], ctrl_m);
    assert!(recorder.recorded());
    assert_eq!(recorder.keys(), &["ctrl".to_string(), "m".to_string()][..]);
}

/// The key's release can carry another logical key than its press (Plus is pressed as Equals
/// with Shift held): the release ends the press of the same key place, so the chord is recorded.
#[test]
fn a_chord_is_recorded_when_its_key_is_let_go_with_another_logical_key_at_the_same_place() {
    let mut recorder = Recorder::listening();
    let ctrl_shift = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    let press = Event::Key {
        key: Key::Plus,
        physical_key: Some(Key::Equals),
        pressed: true,
        repeat: false,
        modifiers: ctrl_shift,
    };
    assert!(recorder.frame(&[press], ctrl_shift).is_none());
    let release = Event::Key {
        key: Key::Equals,
        physical_key: Some(Key::Equals),
        pressed: false,
        repeat: false,
        modifiers: ctrl_shift,
    };
    assert_eq!(
        recorder.frame(&[release], ctrl_shift),
        Some(words(&["ctrl", "shift", "equal"]))
    );
}
