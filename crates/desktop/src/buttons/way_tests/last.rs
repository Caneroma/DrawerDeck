//! "This is your button", the third page of the way, and "Choose a picture" from
//! it, frame by frame: what is stored and when, the name and picture the page
//! gives, and where Back goes.

use super::*;
use crate::buttons::edit_model::group_of_page;
use crate::buttons::way::Page;

const LAST_TITLE: &str = "This is your button";
const PICTURE_TITLE: &str = "Choose a picture";
const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two"), ("yy", "Three")];

/// The way made a program button, and is on its third page.
fn on_the_last_page(screen: &mut Screen) {
    screen.press(Key::N);
    screen.type_text("calc");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
}

fn made(screen: &Screen) -> Option<&crate::buttons::way::Made> {
    screen.view.way.as_ref().and_then(|way| way.made.as_ref())
}

#[test]
fn a_program_goes_to_this_is_your_button_with_its_name_and_nothing_stored() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    on_the_last_page(&mut screen);
    assert_eq!(
        made(&screen).map(|m| m.form.label.as_str()),
        Some("Calculator")
    );
    // The sentence is drawn in pieces: the words, the name in bold, and the words after it.
    assert!(screen.find("Calculator").is_some(), "{:?}", screen.shown());
    assert!(screen.find("opens.").is_some(), "{:?}", screen.shown());
    assert!(screen.find("Add to my deck").is_some());
    assert_eq!(file(&screen), before, "nothing is stored before the add");
}

#[test]
fn add_to_my_deck_stores_the_button_at_the_end_of_the_open_deck_and_chooses_it() {
    let mut screen = Screen::with(DECK);
    on_the_last_page(&mut screen);
    let open = screen.view.open.clone();
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(screen.view.way.is_none(), "the sheet closes");
    let stored = last(&screen);
    assert_eq!(stored.label, "Calculator");
    assert_eq!(stored.command, "calc");
    let group = open.as_deref().map(group_of_page).unwrap_or_default();
    assert_eq!(stored.group, group);
    assert_eq!(screen.chosen(), Some(stored.id.as_str()));
}

#[test]
fn back_from_this_is_your_button_goes_to_the_page_before_and_keeps_nothing() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    on_the_last_page(&mut screen);
    screen.click_on("Back");
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_none());
    let way = screen.view.way.as_ref().expect("the way is open");
    assert_eq!(
        way.page(),
        &Page::What,
        "the program was found on the first page"
    );
    assert!(
        way.made.is_none(),
        "the made button is forgotten: it was not added"
    );
    assert_eq!(file(&screen), before);
}

#[test]
fn all_pictures_opens_the_library_and_a_picture_chosen_goes_back_with_the_button_as_it_was() {
    let mut screen = Screen::with(DECK);
    on_the_last_page(&mut screen);
    screen.click_on("All pictures");
    screen.settle();
    assert!(screen.find(PICTURE_TITLE).is_some(), "{:?}", screen.shown());
    screen.type_text("heart");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(made(&screen).map(|m| m.form.icon.as_str()), Some(":heart"));
    assert_eq!(
        made(&screen).map(|m| m.form.label.as_str()),
        Some("Calculator"),
        "the name stays"
    );
}

/// The keyboard alone reaches "Add to my deck" and presses it.
#[test]
fn tab_reaches_add_to_my_deck_and_enter_adds_the_button() {
    let mut screen = Screen::with(DECK);
    on_the_last_page(&mut screen);
    let add = egui::Id::NULL.with("way-add");
    let focused = |screen: &Screen| screen.ctx.memory(|memory| memory.focused());
    let mut reached = false;
    for _ in 0..40 {
        screen.press(Key::Tab);
        if focused(&screen) == Some(add) {
            reached = true;
            break;
        }
    }
    assert!(reached, "Tab reaches Add to my deck");
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(last(&screen).label, "Calculator");
}

/// The stops of the last page in the order Tab goes through them: the name, the
/// picture row and "All pictures", the colours, the options, "Add to my deck",
/// Back, "Try it" and the X. Tab goes round again after the X.
#[test]
fn tab_on_the_last_page_goes_name_pictures_colours_options_add_back_try_then_x() {
    let mut screen = Screen::with(DECK);
    on_the_last_page(&mut screen);
    let focused = |screen: &Screen| screen.ctx.memory(|memory| memory.focused());
    // The walk starts on the name, the first stop, and ends when Tab comes back to it.
    screen
        .ctx
        .memory_mut(|memory| memory.request_focus(egui::Id::NULL.with("way-name")));
    screen.settle();
    let mut order: Vec<egui::Id> = vec![egui::Id::NULL.with("way-name")];
    for _ in 0..80 {
        screen.press(Key::Tab);
        let now = focused(&screen).expect("the keyboard is on a stop");
        if order.first() == Some(&now) {
            break;
        }
        order.push(now);
    }
    let at = |id: egui::Id| -> usize {
        order
            .iter()
            .position(|stop| *stop == id)
            .unwrap_or_else(|| panic!("{id:?} is a stop of the page: {order:?}"))
    };
    let pick = at(egui::Id::NULL.with(("way-pick", "calculator")));
    let all = at(egui::Id::NULL.with("way-all-pictures"));
    let swatch = at(egui::Id::NULL.with(("way-swatch", 0)));
    let add = at(egui::Id::NULL.with("way-add"));
    let back = at(egui::Id::NULL.with("way-back"));
    let try_it = at(egui::Id::NULL.with("way-try"));
    let close = at(egui::Id::NULL.with("way-close"));
    assert!(
        pick < all,
        "the pictures come before All pictures: {order:?}"
    );
    assert!(
        all < swatch,
        "All pictures comes before the colours: {order:?}"
    );
    assert!(
        swatch < add,
        "the colours come before Add to my deck: {order:?}"
    );
    assert!(
        add < back && back < try_it && try_it < close,
        "Add, Back, Try it, X: {order:?}"
    );
}

#[test]
fn enter_in_the_name_of_a_nameless_button_adds_it() {
    let mut screen = Screen::with(&[("aa", "One")]);
    screen.press(Key::N);
    screen.type_text("run a script");
    screen.press(Key::Enter);
    screen.type_text("echo hello");
    screen.tab_to_within("way-script-use", 6);
    screen.press(Key::Enter);
    assert!(
        screen.view.way.is_some(),
        "the name is asked for: {:?}",
        screen.shown()
    );
    screen.type_text("Hello");
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        screen.view.way.is_none(),
        "Enter in the name adds the button"
    );
    assert_eq!(screen.ids().len(), 2, "one button added");
    assert_eq!(last(&screen).label, "Hello");
}
