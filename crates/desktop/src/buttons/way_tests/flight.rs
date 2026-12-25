//! "Add to my deck" flies the button from the sheet to its place in the deck
//! while the sheet fades. Nobody waits for it: a press on the deck during the
//! flight is taken, and once the flight is over nothing is left behind.

use super::*;

/// Makes a program button through the way, and presses "Add to my deck" without
/// letting the frames settle: the flight is then still on its way.
fn add_and_start_the_flight(screen: &mut Screen) {
    screen.press(Key::N);
    screen.type_text("calculator");
    screen.press(Key::Enter);
    screen.settle();
    let at = screen.at("Add to my deck");
    screen.move_to(at);
    screen.pointer(at, true);
    screen.pointer(at, false);
}

#[test]
fn adding_a_button_flies_it_while_the_sheet_fades_and_then_both_are_gone() {
    let mut screen = Screen::with(&[("aa", "One")]);
    add_and_start_the_flight(&mut screen);
    assert!(screen.view.flight.is_some(), "the button flies");
    assert!(screen.view.leaving.is_some(), "the sheet fades");
    assert!(
        screen.find("This is your button").is_some(),
        "the sheet is still there while it fades: {:?}",
        screen.shown()
    );
    screen.settle();
    assert!(screen.view.flight.is_none(), "the flight is over");
    assert!(screen.view.leaving.is_none(), "the sheet is gone");
    assert!(
        screen.find("This is your button").is_none(),
        "{:?}",
        screen.shown()
    );
    assert_eq!(screen.ids().len(), 2, "the button is stored");
}

#[test]
fn a_press_on_the_deck_during_the_flight_is_taken() {
    let mut screen = Screen::with(&[("aa", "One")]);
    add_and_start_the_flight(&mut screen);
    assert!(screen.view.flight.is_some(), "still on its way");
    screen.click_on("aa");
    assert!(screen.view.flight.is_some() || screen.view.leaving.is_none());
    assert_eq!(
        screen.chosen(),
        Some("aa"),
        "the press counts: {:?}",
        screen.shown()
    );
}

#[test]
fn the_flying_button_has_its_place_in_the_deck_once_the_deck_is_drawn() {
    let mut screen = Screen::with(&[("aa", "One")]);
    add_and_start_the_flight(&mut screen);
    screen.frame(Vec::new());
    let to = screen
        .view
        .flight
        .as_ref()
        .and_then(|flight| flight.to)
        .expect("its place in the deck is known");
    let new_id = screen.ids().last().cloned().expect("a button was added");
    assert_eq!(screen.chosen(), Some(new_id.as_str()));
    assert!(to.width() > 0.0 && to.height() > 0.0, "{to:?}");
}

#[test]
fn the_flying_button_has_no_chosen_ring_in_its_place_until_it_lands() {
    let mut screen = Screen::with(&[("aa", "One")]);
    add_and_start_the_flight(&mut screen);
    screen.frame(Vec::new());
    let to = screen
        .view
        .flight
        .as_ref()
        .and_then(|flight| flight.to)
        .expect("its place in the deck is known");
    let ringed = |screen: &Screen| {
        screen
            .outlines
            .iter()
            .any(|rect| (rect.center() - to.center()).length() < 12.0)
    };
    assert!(
        !ringed(&screen),
        "no ring in its place while it flies: {:?}",
        screen.outlines
    );
    screen.settle();
    assert!(
        ringed(&screen),
        "the ring is there once it has landed: {:?}",
        screen.outlines
    );
}

#[test]
fn while_the_button_flies_the_hero_place_in_the_sheet_is_left_empty() {
    let mut screen = Screen::with(&[("aa", "One")]);
    add_and_start_the_flight(&mut screen);
    let leaving = screen.view.leaving.as_ref().expect("the sheet fades");
    assert!(leaving.way.flying, "the sheet knows its button has left");
    screen.settle();
    assert!(
        screen.view.leaving.is_none(),
        "and the sheet is gone when the flight is over"
    );
}

#[test]
fn the_landed_key_is_drawn_down_for_110_milliseconds_and_then_springs_up() {
    let mut screen = Screen::with(&[("aa", "One")]);
    screen.press(Key::N);
    screen.type_text("calculator");
    screen.press(Key::Enter);
    screen.settle();
    let at = screen.at("Add to my deck");
    screen.move_to(at);
    screen.pointer(at, true);
    screen.pointer(at, false);
    let started = screen
        .view
        .flight
        .as_ref()
        .expect("the flight starts")
        .started;
    // The name of the new key in the deck, the column's own name field is further right.
    let name_y = |screen: &Screen| {
        screen
            .words
            .iter()
            .filter(|(words, rect)| words == "Calculator" && rect.center().x < COLUMN)
            .map(|(_, rect)| rect.center().y)
            .next()
            .expect("the key's name is drawn in the deck")
    };
    while screen.time - started < 0.50 {
        screen.frame(Vec::new());
    }
    let pressed = name_y(&screen);
    while screen.time - started < 0.70 {
        screen.frame(Vec::new());
    }
    let rest = name_y(&screen);
    assert!(
        pressed > rest + 1.0,
        "the key is down while it is pressed: {pressed} against {rest}"
    );
}
