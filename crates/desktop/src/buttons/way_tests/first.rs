//! "Your Decks" with no button at all: the first page with its four to start
//! with, the tips under the title after the first buttons, and Undo after the
//! last button is deleted. The four start a button that is ready to add.

use super::*;
use eframe::egui::Role;

const FIRST: &str = "Make your first button";
const LINE: &str = "Or start with one of these";
const STARTERS: [&str; 4] = [
    "Mute my mic",
    "Open YouTube",
    "Play and pause",
    "Lock my PC",
];

/// Adds a program found by its name, as a person does with the way.
fn add_calculator(screen: &mut Screen) {
    screen.press(Key::N);
    screen.type_text("calculator");
    screen.press(Key::Enter);
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
}

#[test]
fn with_no_button_the_first_page_shows_the_four_and_no_tabs_or_column() {
    let screen = Screen::with(&[]);
    for text in [
        FIRST,
        LINE,
        "New button",
        STARTERS[0],
        STARTERS[1],
        STARTERS[2],
        STARTERS[3],
    ] {
        assert!(
            screen.find(text).is_some(),
            "{text:?} is shown: {:?}",
            screen.shown()
        );
    }
    assert!(
        screen.find("This deck").is_none(),
        "no column: {:?}",
        screen.shown()
    );
    assert!(
        screen.find("New deck").is_none(),
        "no tabs: {:?}",
        screen.shown()
    );
    assert!(
        screen.find("Your Decks").is_none(),
        "no title: {:?}",
        screen.shown()
    );
}

#[test]
fn the_four_starters_are_named_for_a_screen_reader_too() {
    let screen = Screen::with(&[]);
    for name in STARTERS {
        assert!(
            screen
                .boxes
                .iter()
                .any(|(label, role, _)| label == name && *role == Role::Button),
            "{name:?} is a named button: {:?}",
            screen.names
        );
    }
}

#[test]
fn new_button_on_the_first_page_opens_the_way() {
    let mut screen = Screen::with(&[]);
    screen.click_on("New button");
    assert!(
        screen.find("What should your button do?").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(screen.view.way.is_some());
}

#[test]
fn each_starter_leads_to_this_is_your_button_with_everything_filled_in() {
    for (at, name) in STARTERS.iter().enumerate() {
        let mut screen = Screen::with(&[]);
        screen.click_on(name);
        assert!(
            screen.find("This is your button").is_some(),
            "{name}: the last page: {:?}",
            screen.shown()
        );
        let made = screen.view.way.as_ref().and_then(|way| way.made.clone());
        let made = made.unwrap_or_else(|| panic!("{name} has a button made"));
        assert!(!made.nameless, "{name} needs no name typed");
        assert!(!made.form.label.is_empty(), "{name} has its name");
        assert!(!made.form.icon.is_empty(), "{name} has its picture");
        screen.click_on("Add to my deck");
        screen.settle();
        assert!(
            screen.view.way.is_none(),
            "{name}: the way closes once added"
        );
        assert_eq!(screen.ids().len(), 1, "{name}: one button stored");
        assert!(
            screen.find(FIRST).is_none(),
            "{name}: the usual page now: {:?}",
            screen.shown()
        );
        let stored = last(&screen);
        match at {
            1 => assert_eq!(stored.url, "https://youtube.com"),
            _ => assert!(!stored.label.is_empty()),
        }
    }
}

#[test]
fn once_a_button_is_there_the_usual_page_is_shown() {
    let mut screen = Screen::with(&[]);
    screen.click_on("Lock my PC");
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(screen.find("Your Decks").is_some(), "{:?}", screen.shown());
    assert!(screen.find(FIRST).is_none());
}

#[test]
fn a_tip_shows_under_the_title_after_each_of_the_first_four_buttons_then_none() {
    let mut screen = Screen::with(&[]);
    screen.click_on("Mute my mic");
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(
        screen
            .find("There it is. Now press it on your phone.")
            .is_some(),
        "after the first: {:?}",
        screen.shown()
    );
    add_calculator(&mut screen);
    assert!(
        screen.find("Drag buttons to sort them.").is_some(),
        "{:?}",
        screen.shown()
    );
    add_calculator(&mut screen);
    assert!(
        screen
            .find("Faster: press N, type what you want, press Enter.")
            .is_some(),
        "{:?}",
        screen.shown()
    );
    add_calculator(&mut screen);
    assert!(
        screen
            .find("Tip: a deck for work, one for games. Your phone swipes between them.")
            .is_some(),
        "the fourth button has the fourth tip: {:?}",
        screen.shown()
    );
    add_calculator(&mut screen);
    assert!(
        screen.find("Click a button to change it.").is_some(),
        "from the fifth button on the line is the usual one: {:?}",
        screen.shown()
    );
    assert!(
        screen
            .find("Tip: a deck for work, one for games. Your phone swipes between them.")
            .is_none(),
        "and no tip is left: {:?}",
        screen.shown()
    );
}

#[test]
fn a_count_kept_from_the_last_start_shows_its_tip() {
    let mut screen = Screen::with(&[("aa", "One")]);
    screen.view.restore_made(2);
    screen.settle();
    assert!(
        screen.find("Drag buttons to sort them.").is_some(),
        "{:?}",
        screen.shown()
    );
    assert_eq!(screen.view.made_count(), 2);
}

#[test]
fn deleting_the_last_button_shows_the_first_page_and_undo_brings_it_back() {
    let mut screen = written(
        "[[macros]]\nid = \"only\"\nlabel = \"Only\"\ngroup = \"Buttons\"\ncommand = \"prog\"\n",
    );
    screen.click_on("Only");
    screen.click_on("Delete");
    screen.settle();
    assert!(
        screen.find(FIRST).is_some(),
        "the first page: {:?}",
        screen.shown()
    );
    assert!(
        screen.find("Undo").is_some(),
        "Undo is still there: {:?}",
        screen.shown()
    );
    screen.click_on("Undo");
    screen.settle();
    assert!(
        screen.find(FIRST).is_none(),
        "the usual page: {:?}",
        screen.shown()
    );
    assert_eq!(screen.ids(), vec!["only".to_string()]);
}
