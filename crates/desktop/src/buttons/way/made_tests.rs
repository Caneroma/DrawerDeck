use super::*;
use crate::buttons::choices::Choice;
use crate::look::icons::LIBRARY;
use crate::macros::model::MacroForm;
use deck_host::macros::registry::MacroKind;

fn library_has(name: &str) -> bool {
    LIBRARY.iter().any(|(of, _, _)| *of == name)
}

#[test]
fn a_key_press_from_the_common_list_is_named_by_the_list() {
    let form = MacroForm {
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "c".into()],
        ..MacroForm::default()
    };
    assert!(!needs_name(Choice::Keys, &form));
}

#[test]
fn keys_that_are_not_in_the_common_list_need_a_name_from_the_person() {
    let form = MacroForm {
        kind: MacroKind::Hotkey,
        chord: vec!["ctrl".into(), "shift".into(), "k".into()],
        ..MacroForm::default()
    };
    assert!(needs_name(Choice::Keys, &form));
}

#[test]
fn a_script_needs_a_name_from_the_person() {
    let script = MacroForm {
        kind: MacroKind::Script,
        ..MacroForm::default()
    };
    assert!(needs_name(Choice::Script, &script));
}

#[test]
fn a_program_a_website_and_a_folder_are_named_by_what_they_are() {
    for choice in [Choice::Program, Choice::Website, Choice::Folder] {
        assert!(!needs_name(choice, &MacroForm::default()), "{choice:?}");
    }
}

#[test]
fn the_picture_row_starts_with_the_one_the_button_has_and_then_fits_its_kind() {
    let row = picture_row("discord-logo", "discord-logo", Choice::Program, ROW);
    assert_eq!(row.len(), 7);
    assert_eq!(row[0], "discord-logo");
    assert!(row.iter().all(|name| library_has(name)), "{row:?}");
    let unique: std::collections::BTreeSet<_> = row.iter().collect();
    assert_eq!(unique.len(), row.len(), "no picture twice");
}

#[test]
fn every_picture_the_row_can_offer_is_in_the_library() {
    for choice in [
        Choice::Program,
        Choice::Mic,
        Choice::Sound,
        Choice::Keys,
        Choice::Script,
        Choice::PlayPause,
    ] {
        for name in fitting(choice) {
            assert!(
                library_has(name),
                "{name} for {choice:?} is not in the library"
            );
        }
    }
}

#[test]
fn the_stop_after_choices_are_the_four_times_and_never_and_a_stored_other_is_kept() {
    let mut form = MacroForm {
        timeout: "0".into(),
        ..MacroForm::default()
    };
    assert_eq!(stop_options(&form), vec![0, 30, 60, 300, 3600]);
    form.timeout = "90".into();
    assert_eq!(stop_options(&form), vec![0, 30, 60, 300, 3600, 90]);
    assert_eq!(
        stop_options(&form).iter().position(|secs| *secs == 90),
        Some(5),
        "a stored time that is none of the four is kept at the end"
    );
}

#[test]
fn the_colour_of_a_made_button_reads_as_its_name_in_the_seven() {
    assert_eq!(colour_name("#AC93FF"), "violet");
    assert_eq!(colour_name("#FF7A66"), "coral");
    assert_eq!(colour_name("#D5DDEE"), "slate");
}

/// A row of `count` pictures with "All pictures" after them is as wide as `row_width(count)`.
#[test]
fn seven_pictures_and_all_pictures_fit_the_wide_page_and_six_the_narrow_one() {
    assert_eq!(row_size(620.0), 7, "the 1200 window's page");
    assert_eq!(
        row_size(476.0),
        6,
        "the 1000 window's page: All pictures stays in the row"
    );
    assert_eq!(
        row_size(row_width(ROW)),
        ROW,
        "exactly enough room for seven"
    );
    assert_eq!(row_size(row_width(ROW) - 1.0), ROW - 1);
}

/// The picture row takes `count` pictures: the one the button has, then the ones that
/// fit its kind and a picture that fits nothing, so the row is never longer than asked.
#[test]
fn the_picture_row_takes_the_count_it_is_given() {
    let row = picture_row("discord-logo", "keyboard", Choice::Keys, 6);
    assert_eq!(row.len(), 6);
    assert_eq!(row[0], "discord-logo");
}

#[test]
fn a_button_with_no_picture_of_its_own_shows_the_picture_the_deck_shows() {
    // The deck draws a stored button with `picture_for`: an empty picture is the star, a site's is the globe.
    let bare = MacroForm {
        icon: String::new(),
        ..MacroForm::default()
    };
    assert_eq!(crate::buttons::deck::shown_form(&bare).0, "star");
    let site = MacroForm {
        icon: String::new(),
        site_icon: Some("abc".into()),
        ..MacroForm::default()
    };
    assert_eq!(crate::buttons::deck::shown_form(&site).0, "globe");
    let heart = MacroForm {
        icon: ":heart".into(),
        ..MacroForm::default()
    };
    assert_eq!(crate::buttons::deck::shown_form(&heart).0, "heart");
}

#[test]
fn a_mic_button_shows_the_pc_and_has_no_picture_to_choose() {
    let mic = MacroForm {
        kind: MacroKind::Mic,
        ..MacroForm::default()
    };
    let (look, words) = fixed_of(&mic).expect("a mic shows its own look");
    assert_eq!((look.icon, look.color), ("microphone", Some("#4FD69A")));
    assert!(words.starts_with("They show your real mic"));
    let hotkey = MacroForm {
        kind: MacroKind::Hotkey,
        ..MacroForm::default()
    };
    assert!(fixed_of(&hotkey).is_none());
}
