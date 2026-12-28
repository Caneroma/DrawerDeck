//! The controls of the way: "Speakers or headset" and a wheel of keys are offered
//! only where this PC offers them, their words and pictures are fixed, and
//! what a wheel of keys does on the last page is to be shown, never turned.

use deck_host::macros::level::{LevelHow, LevelOf};

use super::change::Change;
use super::few_pick;
use super::find::{Found, Scope};
use super::hero_control;
use super::hero_few;
use super::level;
use super::reach::Reach;
use super::results::{self, BLUE};
use super::sentence::{self, Piece};
use super::sound;
use super::{Made, find};
use crate::buttons::choices::Choice;
use crate::buttons::model::Item;
use deck_host::levels::Offers;
use deck_host::macros::few::FewOutput;

fn few_offered() -> Reach {
    Reach {
        keys: true,
        mic: true,
        levels: Offers {
            few: true,
            ..Offers::default()
        },
    }
}

fn text_of(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Plain(text) | Piece::Strong(text) => text.as_str(),
            Piece::Gap => "_",
        })
        .collect()
}

fn outputs() -> Vec<FewOutput> {
    vec![
        FewOutput {
            name: "a".into(),
            port: None,
            label: "Speakers".into(),
            icon: ":speaker-high".into(),
        },
        FewOutput {
            name: "b".into(),
            port: None,
            label: "Headset".into(),
            icon: ":headphones".into(),
        },
    ]
}

/// "Speakers or headset" is on the page of "What should it do?" only where the PC lists
/// outputs to choose from, after the levels.
#[test]
fn speakers_or_headset_is_a_tile_only_where_the_pc_lists_outputs() {
    let titles = |reach: Reach| -> Vec<&'static str> {
        sound::groups_for(reach)
            .into_iter()
            .find(|(heading, _, _)| *heading == "Louder and quieter")
            .map(|(_, tiles, _)| tiles.iter().map(|thing| thing.title).collect())
            .unwrap_or_default()
    };
    let without = titles(Reach {
        levels: Offers {
            pc: true,
            ..Offers::default()
        },
        ..Reach::default()
    });
    assert!(!without.contains(&few_pick::TILE));
    let with = titles(Reach {
        levels: Offers {
            pc: true,
            few: true,
            ..Offers::default()
        },
        ..Reach::default()
    });
    assert_eq!(with.last(), Some(&few_pick::TILE), "after the levels");
}

/// The search finds "Speakers or headset" by everyday words, and only where it is offered.
#[test]
fn the_search_finds_speakers_or_headset_by_its_words_only_where_it_is_offered() {
    let found = |query: &str, reach: Reach| -> Vec<String> {
        find::find_counted(query, &[], &[], Scope::Everything, reach)
            .0
            .into_iter()
            .map(|found: Found| found.title)
            .collect()
    };
    assert!(found("headphones", few_offered()).contains(&few_pick::TILE.to_string()));
    assert!(found("output", few_offered()).contains(&few_pick::TILE.to_string()));
    assert!(!found("headphones", Reach::default()).contains(&few_pick::TILE.to_string()));
}

/// A wheel of keys is found by "knob" and "zoom", and only where this PC presses keys.
#[test]
fn the_search_finds_a_wheel_of_keys_only_where_keys_can_be_pressed() {
    let titles = |reach: Reach| -> Vec<String> {
        find::find_counted("zoom", &[], &[], Scope::Everything, reach)
            .0
            .into_iter()
            .map(|found: Found| found.title)
            .collect()
    };
    assert!(
        titles(Reach {
            levels: Offers {
                keys: true,
                ..Offers::default()
            },
            ..Reach::default()
        })
        .contains(&"Press keys as a wheel".to_string())
    );
    assert!(!titles(Reach::default()).contains(&"Press keys as a wheel".to_string()));
}

/// The one of a few that is made is named "Sound goes to" with the headphones, in blue.
#[test]
fn a_one_of_a_few_is_named_and_pictured_as_the_mock_up_has_it() {
    let form = results::few_form(outputs());
    assert_eq!(form.label, few_pick::NAME);
    assert_eq!(form.icon, ":headphones");
    assert_eq!(form.colour, BLUE);
    assert_eq!(form.few.as_ref().map(|spec| spec.outputs.len()), Some(2));
    assert_eq!(
        text_of(&sentence::sentence(&form, Choice::Few, &[], None)),
        "Tap to switch between Speakers and Headset."
    );
}

/// A wheel of keys: no number, a sentence with both shortcuts, and no options of its own.
#[test]
fn your_own_wheel_says_both_shortcuts_and_has_no_how_or_ask() {
    // `+` on a US keyboard is Shift and the `=` key: the host's names for it.
    let form = level::wheel_of_keys_form(
        vec!["ctrl".into(), "shift".into(), "equal".into()],
        vec!["ctrl".into(), "minus".into()],
    );
    let level = form.level.clone().expect("a level");
    assert_eq!(level.of, LevelOf::Keys);
    assert_eq!(level.how, LevelHow::Wheel);
    assert_eq!(form.label, "My wheel");
    assert_eq!(
        text_of(&sentence::sentence(&form, Choice::Level, &[], None)),
        "Turning it right presses Ctrl + Shift + =, left Ctrl + -."
    );
    let wishes = super::options::wishes_of_at(Choice::Level, &form, few_offered());
    assert!(!wishes.contains(&super::options::Wish::How));
    assert!(!wishes.contains(&super::options::Wish::Ask));
}

/// A new one of a few is the control being made: it is read as "Way-Preview", never as a stored button.
#[test]
fn a_one_of_a_few_being_made_is_read_under_the_preview_until_it_is_stored() {
    let made = Made::new(Choice::Few, results::few_form(outputs()));
    let (id, spec) = hero_few::control_of(&made, None).expect("a one of a few");
    assert_eq!(id, hero_control::PREVIEW);
    assert_eq!(spec.outputs.len(), 2);
    assert!(hero_few::preview_of(&made, None).is_some());
}

/// A changed one of a few with the same outputs keeps its stored id: nothing is read twice.
#[test]
fn a_stored_one_of_a_few_with_the_same_outputs_keeps_its_id() {
    let form = {
        let mut form = results::few_form(outputs());
        form.id = "few-7".into();
        form
    };
    let change = Change {
        item: Item::Stored("few-7".into()),
        choice: Choice::Few,
        form: form.clone(),
    };
    let made = Made::new(Choice::Few, form);
    assert_eq!(
        hero_few::control_of(&made, Some(&change)).map(|(id, _)| id),
        Some("few-7".to_string())
    );
    assert!(hero_few::preview_of(&made, Some(&change)).is_none());
}

/// A wheel of keys is never read or turned on the last page: it has no preview, so the PC is not asked for it.
#[test]
fn a_wheel_of_keys_on_the_last_page_is_never_registered_with_the_pc() {
    let form = level::wheel_of_keys_form(vec!["ctrl".into()], vec!["alt".into()]);
    let made = Made::new(Choice::Level, form);
    assert!(
        hero_control::control_of(&made, None).is_some(),
        "it is shown"
    );
    assert!(
        hero_control::preview_of(&made, None).is_none(),
        "but nothing is read or sent for it"
    );
}

/// The turn and the key of a level are the same for a wheel of PC volume: the wheel the way makes is a PC wheel.
#[test]
fn a_pc_wheel_is_still_registered_as_a_control_being_made() {
    let made = Made::new(Choice::Level, results::blank_form(Choice::Level));
    assert!(
        hero_control::preview_of(&made, None).is_none(),
        "no level, no control"
    );
    let pick = level::kind_pick(LevelOf::Pc);
    let made = Made::new(Choice::Level, level::form_of(&pick, LevelHow::Wheel));
    assert!(hero_control::preview_of(&made, None).is_some());
}

#[test]
fn the_discord_buttons_say_what_they_do_in_the_words_of_the_drawing() {
    use super::app_pick::form;
    use crate::buttons::choices::Choice;
    use deck_host::apps::Does;
    let said = |does, target: &str| {
        let made = form(does, target, target).expect("a form");
        text_of(&sentence::sentence(&made, Choice::App, &[], None))
    };
    assert_eq!(
        said(Does::Mute, ""),
        "When you press it, your mic in Discord is muted or open."
    );
    assert_eq!(
        said(Does::Deafen, ""),
        "When you press it, you hear Discord or not."
    );
    assert_eq!(
        said(Does::Join, "Game night"),
        "When you press it, you join Game night."
    );
    // The channel is said by its name, never by its id.
    let work = form(Does::Join, "work", "Work").expect("a form");
    assert_eq!(
        text_of(&sentence::sentence(&work, Choice::App, &[], None)),
        "When you press it, you join Work."
    );
    assert_eq!(
        said(Does::Leave, ""),
        "When you press it, you leave the voice channel."
    );
    assert_eq!(
        said(Does::Voice, ""),
        "It shows your voice channel in Discord."
    );
}
