//! The deck as a grid, frame by frame: dragging a button to any free place,
//! making one on a free place, the tablet's grid beside the phone's, and what
//! is written.

use deck_host::macros::places::Grid;
use eframe::egui::{Key, Pos2, vec2};

use super::model::{CELL_GAP, CELL_HEIGHT};
use super::screen_tests::*;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two")];
const ROW: f32 = CELL_HEIGHT + CELL_GAP;

fn file(screen: &Screen) -> String {
    std::fs::read_to_string(&screen.path).expect("read")
}

/// How far one place is from the next, sideways.
fn step(screen: &Screen) -> f32 {
    screen.at("bb").x - screen.at("aa").x
}

fn drag(screen: &mut Screen, from: Pos2, to: Pos2) {
    screen.drag_to(from, to);
    screen.drop_at(to);
}

#[test]
fn a_button_is_dragged_to_any_free_place_and_the_gaps_stay() {
    let mut screen = Screen::with(DECK);
    assert!(
        !file(&screen).contains("[macros.place]"),
        "nothing was moved"
    );
    let (from, one) = (screen.at("aa"), step(&screen));
    // Two places right and one row down, which is the empty row.
    drag(&mut screen, from, from + vec2(2.0 * one, ROW));
    assert_eq!(screen.place_of("aa"), Some((1, 2)));
    assert_eq!(
        screen.place_of("bb"),
        Some((0, 1)),
        "written where it stood"
    );
    assert_eq!(screen.place_of("xx"), None, "another deck is left alone");
    assert_eq!(screen.ids(), ["aa", "bb", "xx"]);
    // The first place is free now: Add stands there.
    let add = screen.view.keyboard.cells.add;
    assert_eq!((add.row, add.column), (0, 0));
}

#[test]
fn a_drag_that_ends_where_it_started_writes_nothing() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    let from = screen.at("aa");
    screen.drag_to(from, from + vec2(20.0, 10.0));
    screen.drop_at(from);
    assert_eq!(file(&screen), before);
}

#[test]
fn a_press_on_a_free_place_makes_the_button_there() {
    let mut screen = Screen::with(DECK);
    let (first, one) = (screen.at("aa"), step(&screen));
    screen.click(first + vec2(one, ROW));
    assert!(screen.view.way.is_some(), "the way opens");
    screen.type_text("youtube.com");
    screen.press(Key::Enter);
    screen.click_on("Add to my deck");
    assert_eq!(screen.place_of("youtube"), Some((1, 1)));
    assert_eq!(screen.place_of("aa"), Some((0, 0)));
}

#[test]
fn the_tablet_has_four_places_in_a_row_and_places_of_its_own() {
    let mut screen = Screen::with(DECK);
    screen.click_on("Tablet");
    assert_eq!(screen.view.grid, Grid::Tablet);
    assert_eq!(screen.view.keyboard.cells.columns, 4);
    let (from, one) = (screen.at("aa"), step(&screen));
    drag(&mut screen, from, from + vec2(3.0 * one, 0.0));
    let stored = screen.handles.store.list();
    assert_eq!(
        stored[0].place.tablet.map(|at| (at.row, at.column)),
        Some((0, 3))
    );
    assert_eq!(stored[0].place.phone, None, "the phone fills in order");
    screen.click_on("Phone");
    assert_eq!(screen.read_order(), ["aa", "bb"]);
}

#[test]
fn a_button_taken_to_another_deck_gets_the_first_free_place_there() {
    let mut screen = Screen::with(DECK);
    let (from, one) = (screen.at("aa"), step(&screen));
    drag(&mut screen, from, from + vec2(2.0 * one, ROW));
    let (held, tab) = (screen.at("aa"), screen.at("Two"));
    drag(&mut screen, held, tab);
    let moved = ("aa".to_string(), "Two".to_string());
    assert!(
        screen.decks_of().contains(&moved),
        "{:?}",
        screen.decks_of()
    );
    assert_eq!(screen.place_of("aa"), None);
}
