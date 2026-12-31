//! "Copy this button" and Ctrl + D, frame by frame: the copy has everything the button has but its
//! id and place, stands on the first free place of its deck, is chosen with its name in the
//! keyboard, and a deck's one Music tile has no such button.

use deck_host::macros::MacroDefinition;
use eframe::egui::{Key, Modifiers};

use super::model::Item;
use super::screen_tests::Screen;

/// A button with everything a copy must take along, on a set place, and one that is not allowed.
const BUTTONS: &str = "[[macros]]\nid = \"notes\"\nlabel = \"Notes\"\ngroup = \"One\"\ncommand = \"prog\"\nargs = [\"--new\"]\ncwd = \"/tmp\"\nicon = \":heart\"\ncolor = \"#FF7A66\"\nconfirm = true\ndescription = \"Mine\"\n[macros.place]\nat = [0, 0]\nsize = [2, 1]\n\n[[macros]]\nid = \"old\"\nlabel = \"Old\"\ngroup = \"One\"\ncommand = \"prog\"\nallowed = false\n";

fn screen(text: &str, chosen: &str) -> Screen {
    let mut screen = Screen::with_text(text);
    screen.view.chosen = Some(Item::Stored(chosen.into()));
    screen.settle();
    screen
}

fn of(screen: &Screen, id: &str) -> MacroDefinition {
    screen
        .handles
        .store
        .list()
        .into_iter()
        .find(|definition| definition.id == id)
        .unwrap_or_else(|| panic!("no {id}: {:?}", screen.ids()))
}

/// The copy of `id` differs from it in its id and place only.
fn assert_same_but(screen: &Screen, id: &str, copy: &str) {
    let (mut original, mut made) = (of(screen, id), of(screen, copy));
    original.id = String::new();
    made.id = String::new();
    assert_eq!(made.place.size, original.place.size, "the size stays");
    original.place = Default::default();
    made.place = Default::default();
    assert_eq!(made, original);
}

fn name_has_the_keyboard(screen: &Screen) -> bool {
    screen.ctx.text_edit_focused()
}

#[test]
fn copy_this_button_makes_the_same_button_on_a_free_place_and_chooses_it() {
    let mut screen = screen(BUTTONS, "notes");
    screen.click_on("Copy this button");
    screen.settle();
    assert_eq!(screen.ids().len(), 3, "{:?}", screen.ids());
    assert_same_but(&screen, "notes", "notes-2");
    assert_eq!(screen.chosen(), Some("notes-2"));
    assert!(name_has_the_keyboard(&screen), "{:?}", screen.shown());
    assert_ne!(
        of(&screen, "notes-2").place,
        of(&screen, "notes").place,
        "it stands on a place of its own"
    );
}

#[test]
fn a_copy_of_a_button_that_is_not_allowed_is_not_allowed_either() {
    let mut screen = screen(BUTTONS, "old");
    screen.click_on("Copy this button");
    screen.settle();
    assert!(!of(&screen, "old-2").allowed);
    assert_same_but(&screen, "old", "old-2");
}

#[test]
fn ctrl_d_copies_the_chosen_button_but_not_while_a_name_is_typed() {
    let mut screen = screen(BUTTONS, "notes");
    screen.press_with(Key::D, Modifiers::COMMAND);
    screen.settle();
    assert_eq!(screen.chosen(), Some("notes-2"), "{:?}", screen.ids());
    assert!(name_has_the_keyboard(&screen));
    screen.press_with(Key::D, Modifiers::COMMAND);
    screen.settle();
    assert_eq!(screen.ids().len(), 3, "the name field keeps the key");
}

#[test]
fn a_change_that_is_not_stored_yet_stays_in_the_column_and_is_not_copied() {
    let mut screen = screen(BUTTONS, "notes");
    screen.view.edit.form.label = "Draft".into();
    // A typed name waits a moment before it is stored.
    screen.view.edit.dirty_at = Some(f64::MAX);
    screen.click_on("Copy this button");
    screen.settle();
    assert_eq!(of(&screen, "notes-2").label, "Notes");
    assert_eq!(screen.chosen(), Some("notes"));
    assert_eq!(screen.view.edit.form.label, "Draft");
}

#[test]
fn a_music_tile_has_no_copy() {
    let text =
        "[[macros]]\nid = \"music\"\nlabel = \"Music player\"\ngroup = \"One\"\nkind = \"music\"\n";
    let mut screen = screen(text, "music");
    assert!(screen.find("Delete").is_some(), "{:?}", screen.shown());
    assert!(screen.find("Copy this button").is_none());
    screen.press_with(Key::D, Modifiers::COMMAND);
    screen.settle();
    assert_eq!(screen.ids(), ["music"]);
}
