use super::*;
use crate::buttons::way::reach::NOT_OFFERED;

const BOTH: Reach = Reach {
    keys: true,
    mic: true,
    levels: NOT_OFFERED,
};
use crate::buttons::switch_form;
use crate::macros::model::MacroForm;

/// Keys and a mic are offered, and a PC that can press keys for a wheel.
const ALL: Reach = Reach {
    keys: true,
    mic: true,
    levels: deck_host::levels::Offers {
        keys: true,
        ..NOT_OFFERED
    },
};

fn shows(mut form: MacroForm) -> MacroForm {
    switch_form::know(&mut form, None);
    form
}

#[test]
fn each_kind_has_its_own_options_and_ask_first_is_always_last() {
    let plain = MacroForm::default();
    assert_eq!(
        wishes_of_at(Choice::Program, &plain, ALL),
        vec![Wish::OnOff, Wish::Ask]
    );
    assert_eq!(wishes_of_at(Choice::Website, &plain, ALL), vec![Wish::Ask]);
    assert_eq!(wishes_of_at(Choice::Folder, &plain, ALL), vec![Wish::Ask]);
    assert_eq!(
        wishes_of_at(Choice::Keys, &plain, ALL),
        vec![Wish::Hold, Wish::OnOff, Wish::Wheel, Wish::Ask]
    );
    assert_eq!(
        wishes_of_at(Choice::Script, &plain, ALL),
        vec![Wish::OnOff, Wish::Stop, Wish::Ask]
    );
    assert_eq!(
        wishes_of_at(Choice::Mic, &plain, ALL),
        vec![Wish::OneProgram, Wish::Ask]
    );
}

#[test]
fn a_button_that_shows_on_and_off_has_the_words_and_a_script_its_other_script() {
    let form = shows(MacroForm::default());
    assert_eq!(
        wishes_of_at(Choice::Keys, &form, ALL),
        vec![Wish::OnOff, Wish::Words, Wish::Ask]
    );
    assert_eq!(
        wishes_of_at(Choice::Script, &form, ALL),
        vec![
            Wish::OnOff,
            Wish::OffScript,
            Wish::Words,
            Wish::Stop,
            Wish::Ask
        ]
    );
    assert_eq!(
        wishes_of_at(Choice::Program, &form, ALL),
        vec![Wish::OnOff, Wish::Words, Wish::Ask]
    );
}

/// Keys that stay down while the finger is there have no time to ask first, and
/// they neither show on and off nor turn into a wheel.
#[test]
fn held_keys_have_only_the_holding_and_holding_clears_ask_first() {
    let mut form = MacroForm::default();
    set_ask(&mut form, true);
    set_hold(&mut form, true);
    assert!(!form.confirm, "holding the keys clears ask first");
    assert_eq!(wishes_of_at(Choice::Keys, &form, ALL), vec![Wish::Hold]);
}

#[test]
fn keys_for_one_program_are_no_wheel_and_a_wheel_is_only_a_wheel() {
    let one = MacroForm {
        to: Some(deck_host::macros::KeysTo {
            command: "/opt/sample/player".into(),
            args: Vec::new(),
        }),
        ..MacroForm::default()
    };
    assert_eq!(
        wishes_of_at(Choice::Keys, &one, ALL),
        vec![Wish::Hold, Wish::OnOff, Wish::Ask]
    );
    // Without keys to press, no wheel.
    assert_eq!(
        wishes_of_at(Choice::Keys, &MacroForm::default(), BOTH),
        vec![Wish::Hold, Wish::OnOff, Wish::Ask]
    );
    let wheel = crate::buttons::way::level::wheel_of_keys_form(
        vec!["ctrl".into(), "plus".into()],
        vec!["ctrl".into(), "minus".into()],
    );
    assert_eq!(wishes_of_at(Choice::Level, &wheel, ALL), vec![Wish::Wheel]);
}

/// A button that has its program keeps the option where this PC cannot use it,
/// so that it says so.
#[test]
fn a_mic_s_program_this_pc_cannot_use_is_not_offered_unless_the_button_has_one() {
    let plain = MacroForm::default();
    assert_eq!(
        wishes_of_at(Choice::Mic, &plain, Reach::default()),
        vec![Wish::Ask]
    );
    let has = MacroForm {
        of: Some(deck_host::macros::KeysTo {
            command: "/opt/sample/player".into(),
            args: Vec::new(),
        }),
        ..MacroForm::default()
    };
    assert_eq!(
        wishes_of_at(Choice::Mic, &has, Reach::default()),
        vec![Wish::OneProgram, Wish::Ask]
    );
}

#[test]
fn stop_after_says_never_when_it_is_off_and_is_on_for_a_time() {
    let mut form = MacroForm::default();
    assert!(!stop_on(&form), "no limit is off");
    set_stop(&mut form, 300);
    assert!(stop_on(&form));
    assert_eq!(form.timeout, "300");
    set_stop(&mut form, 0);
    assert!(!stop_on(&form));
}

#[test]
fn the_four_times_read_as_the_words_of_the_mock_up() {
    let labels: Vec<String> = STOP_TIMES.iter().map(|secs| stop_name(*secs)).collect();
    assert_eq!(labels, ["30 seconds", "1 minute", "5 minutes", "1 hour"]);
}

#[test]
fn a_stored_limit_that_is_none_of_the_four_is_kept_and_read_as_it_is() {
    let form = MacroForm {
        timeout: "90".into(),
        ..MacroForm::default()
    };
    assert!(stop_on(&form));
    assert_eq!(stop_name(90), "90 seconds");
    assert_eq!(stop_options(&form).last(), Some(&90));
    assert_eq!(form.timeout, "90", "looking at it changes nothing");
}

#[test]
fn what_it_says_is_on_and_off_and_the_usual_words_when_none_are_written() {
    let mut form = MacroForm::default();
    assert_eq!(words_of(&form), ("On".to_string(), "Off".to_string()));
    set_words(&mut form, "Listening", "Silent");
    assert_eq!(
        words_of(&form),
        ("Listening".to_string(), "Silent".to_string())
    );
}

#[test]
fn ask_first_sets_the_confirmation_of_the_button() {
    let mut form = MacroForm::default();
    set_ask(&mut form, true);
    assert!(form.confirm);
    set_ask(&mut form, false);
    assert!(!form.confirm);
}

#[test]
fn hold_sets_the_keys_held_while_the_button_is_pressed() {
    let mut form = MacroForm::default();
    set_hold(&mut form, true);
    assert!(form.hold);
}

#[test]
fn the_mic_s_program_says_what_happens_on_each_side() {
    assert_eq!(
        one_program_line(true),
        "Everywhere else your mic stays as it is."
    );
    assert_eq!(one_program_line(false), "Now it is muted everywhere.");
}
