use super::*;
use crate::buttons::way::made;

fn chord(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_common_shortcut_is_named_as_the_common_list_names_it() {
    let (choice, form) = keys_form(&chord(&["ctrl", "c"]));
    assert_eq!(choice, Choice::Keys);
    assert_eq!(form.label, "Copy");
    assert_eq!(form.chord, chord(&["ctrl", "c"]));
    assert_eq!(form.icon, ":keyboard");
    assert_eq!(form.colour, results::BLUE);
    assert!(!made::needs_name(choice, &form));
}

#[test]
fn any_other_keys_are_my_shortcut_and_need_a_name() {
    let (choice, form) = keys_form(&chord(&["ctrl", "shift", "f9"]));
    assert_eq!(choice, Choice::Keys);
    assert_eq!(form.label, MY_SHORTCUT);
    assert_eq!(form.chord, chord(&["ctrl", "shift", "f9"]));
    assert!(made::needs_name(choice, &form));
}

#[test]
fn a_chord_that_is_a_common_one_in_another_order_is_still_not_one() {
    let (_, form) = keys_form(&chord(&["c", "ctrl"]));
    assert_eq!(
        form.label, MY_SHORTCUT,
        "the chord is what the list compares"
    );
}

#[test]
fn the_six_common_shortcuts_each_make_their_own_button() {
    for (name, keys) in results::COMMON_KEYS {
        let (_, form) = keys_form(&chord(&keys));
        assert_eq!(form.label, name);
        assert!(!made::needs_name(Choice::Keys, &form), "{name}");
    }
}

/// The waiting dot is full at the start and the end of a blink and a quarter at its middle.
#[test]
fn the_waiting_dot_blinks_like_the_mock_up_recording_dot() {
    assert!((blink_opacity(0.0, false) - 1.0).abs() < 1e-6);
    assert!((blink_opacity(BLINK_SECS / 2.0, false) - 0.25).abs() < 1e-6);
    assert!((blink_opacity(BLINK_SECS, false) - 1.0).abs() < 1e-6);
    assert!((blink_opacity(BLINK_SECS * 3.0 + BLINK_SECS / 2.0, false) - 0.25).abs() < 1e-6);
}

/// Reduced motion holds the dot still, as the sheet's slides do.
#[test]
fn reduced_motion_holds_the_waiting_dot_still() {
    for secs in [0.0, 0.3, BLINK_SECS / 2.0, 1.7] {
        assert_eq!(blink_opacity(secs, true), 1.0, "at {secs}s");
    }
}
