//! "New button" as the way of three steps: N, a click on "Add" or on the deck's
//! button opens it; a program, website or folder that is taken goes to "This is
//! your button" and is stored only when "Add to my deck" is pressed; the kinds
//! that are not built yet go the old way; Esc, the X and a press beside the sheet
//! change nothing. The programs of the tests are invented; the folders of this PC
//! are not read by these tests.

use super::*;
use crate::look::icons::glyph;
use std::path::PathBuf;

const WAY_TITLE: &str = "What should your button do?";
const OPEN_TITLE: &str = "What should it open?";
const KEYS_TITLE: &str = "Press the keys now";
const SOUND_TITLE: &str = "What should it do?";
const LAST_TITLE: &str = "This is your button";

/// Presses "Add to my deck": the made button is stored at the end of the deck.
fn add(screen: &mut Screen) {
    screen.click_on("Add to my deck");
    screen.settle();
}

/// The buttons of the deck, which the way adds to.
/// This PC presses keys in one program and reads the mic of one program.
const BOTH_WORK: crate::buttons::way::reach::Reach = crate::buttons::way::reach::Reach {
    keys: true,
    mic: true,
    levels: crate::buttons::way::reach::NOT_OFFERED,
};

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two"), ("yy", "Three")];

#[test]
fn n_opens_the_way_and_nothing_is_made_before_a_choice() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    assert!(screen.view.way.is_some());
    assert!(screen.find(WAY_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before);
}

#[test]
fn the_add_button_and_the_deck_button_open_the_same_way() {
    let mut screen = Screen::with(DECK);
    screen.click_on("Add");
    assert!(screen.find(WAY_TITLE).is_some(), "{:?}", screen.shown());
}

#[test]
fn a_whole_address_typed_goes_to_this_is_your_button_and_is_stored_when_it_is_added() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    screen.type_text("youtube.com");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before, "nothing is stored before the add");
    add(&mut screen);
    assert!(
        screen.view.way.is_none(),
        "the way closes once the button is added"
    );
    let made = last(&screen);
    assert_eq!(made.url, "https://youtube.com");
    assert_eq!(made.label, "YouTube");
    assert_eq!(screen.chosen(), Some(made.id.as_str()));
}

#[test]
fn a_program_found_by_its_name_is_stored_with_its_command() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("calc");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    add(&mut screen);
    let made = last(&screen);
    assert_eq!(
        (made.command.as_str(), made.label.as_str()),
        ("calc", "Calculator")
    );
}

#[test]
fn open_something_lists_the_programs_and_a_tile_stores_the_program() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    assert!(screen.find(OPEN_TITLE).is_some(), "{:?}", screen.shown());
    assert!(screen.find("All programs").is_some());
    screen.click_on("Calculator");
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).command, "calc");
}

#[test]
fn the_websites_tab_stores_a_website_taken_from_the_table() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Websites");
    screen.settle();
    assert!(screen.find("Used a lot").is_some(), "{:?}", screen.shown());
    screen.click_on("YouTube");
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).url, "https://youtube.com");
}

#[test]
fn a_file_on_this_pc_that_nothing_is_called_leads_to_the_folders() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("zqxv");
    screen.settle();
    assert!(
        screen.find("Nothing here is called \"zqxv\".").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Is it a file on this PC?");
    screen.settle();
    assert!(screen.find(OPEN_TITLE).is_some(), "{:?}", screen.shown());
    assert!(
        screen.find("Another folder or a file").is_some(),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn is_it_a_website_fills_in_the_address_and_takes_it() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("zqxv");
    screen.settle();
    screen.click_on("Is it a website?");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).url, "https://zqxv.com");
}

#[test]
fn press_keys_for_me_opens_the_page_that_records_the_keys_at_once() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Press keys for me");
    screen.settle();
    assert!(screen.view.way.is_some());
    assert!(screen.find(KEYS_TITLE).is_some(), "{:?}", screen.shown());
    assert!(
        screen.find("Waiting for your keys ...").is_some(),
        "{:?}",
        screen.shown()
    );
}

/// "Run a script" on the first page is a page of the way now: the editor asks
/// what it should run, and nothing is made before "Use this script".
#[test]
fn run_a_script_is_a_page_of_the_way_that_asks_what_it_runs() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Run a script");
    screen.settle();
    assert!(
        screen.find("What should it run?").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(screen.view.window.is_none(), "the old chooser stays closed");
    assert!(
        screen
            .view
            .way
            .as_ref()
            .is_some_and(|way| way.page() == &crate::buttons::way::Page::Script)
    );
    assert!(
        screen
            .view
            .way
            .as_ref()
            .is_some_and(|way| way.made.is_none())
    );
}

/// "Mute my mic in ..." is found by a program's name. A press makes the mic of
/// that program, on the last page, and nothing is stored before "Add to my deck";
/// the old chooser is never opened from here.
#[test]
fn mute_my_mic_in_a_program_is_found_and_makes_the_mic_of_that_program() {
    crate::buttons::way::reach::answer_for_this_test(BOTH_WORK);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("browser");
    screen.settle();
    assert!(
        screen.find("Mute my mic in Browser").is_some(),
        "{:?}",
        screen.shown()
    );
    let stored = screen.ids().len();
    screen.click_on("Mute my mic in Browser");
    screen.settle();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("the made button is on the last page");
    assert_eq!(
        crate::buttons::choices::of_form(&made.form),
        crate::buttons::choices::Choice::Mic
    );
    assert!(made.form.of.is_some(), "the mic is the program's");
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    assert_eq!(screen.ids().len(), stored, "nothing is stored yet");
    assert!(screen.view.window.is_none(), "no old chooser is opened");
}

#[test]
fn esc_goes_back_a_page_then_closes_with_nothing_made() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        screen.find(WAY_TITLE).is_some(),
        "Esc goes back, it does not close"
    );
    screen.press(Key::Escape);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn a_press_beside_the_sheet_closes_it_and_stores_nothing() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    screen.type_text("youtube");
    screen.settle();
    screen.click(pos2(20.0, 400.0));
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn another_folder_chosen_in_the_file_window_goes_to_this_is_your_button_and_is_added_there() {
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Ok(Some(PathBuf::from("/home/sample/Stories"))));
    let before = file(&screen);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Folders");
    screen.settle();
    screen.click_on("Another folder or a file");
    answered(&mut screen);
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(
        file(&screen),
        before,
        "the way stores nothing before the add"
    );
    add(&mut screen);
    assert!(screen.view.way.is_none());
    assert_eq!(last(&screen).label, "Stories");
}

#[test]
fn a_cancelled_file_window_from_the_way_leaves_the_page_as_it_was_and_stores_nothing() {
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Ok(None));
    let before = file(&screen);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Folders");
    screen.settle();
    screen.click_on("Another folder or a file");
    answered(&mut screen);
    assert!(screen.find(OPEN_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before);
}

#[test]
fn with_no_programs_the_way_still_makes_a_website_and_offers_to_find_one() {
    let mut screen = Screen::with(DECK);
    screen.view.programs = crate::buttons::programs::Programs::fixed(Vec::new(), Vec::new());
    screen.press(Key::N);
    screen.type_text("youtube.com");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).url, "https://youtube.com");
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    assert!(
        screen.find("Not in the list? Find it yourself").is_some(),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn with_three_hundred_programs_a_search_finds_the_one_named_and_stores_it() {
    let list: Vec<deck_host::programs::Program> = (0..300)
        .map(|n| deck_host::programs::Program {
            name: format!("Sample {n:03}"),
            command: format!("/opt/sample/{n:03}"),
            ..deck_host::programs::Program::default()
        })
        .collect();
    let mut screen = Screen::with(DECK);
    screen.view.programs = crate::buttons::programs::Programs::fixed(list, Vec::new());
    screen.press(Key::N);
    screen.type_text("sample 250");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).command, "/opt/sample/250");
}

/// The stop that has the keyboard now.
fn focused(screen: &Screen) -> Option<egui::Id> {
    screen.ctx.memory(|memory| memory.focused())
}

fn card(index: usize) -> egui::Id {
    egui::Id::NULL.with(("way-card", index))
}

fn found(index: usize) -> egui::Id {
    egui::Id::NULL.with(("way-found", index))
}

fn field() -> egui::Id {
    egui::Id::NULL.with("way-search")
}

#[test]
fn the_arrows_go_from_the_field_into_the_cards_and_by_where_they_lie() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    assert_eq!(
        focused(&screen),
        Some(field()),
        "the field has the keyboard when the way opens"
    );
    screen.press(Key::ArrowDown);
    assert_eq!(
        focused(&screen),
        Some(card(0)),
        "down from the field: the first card"
    );
    screen.press(Key::ArrowRight);
    assert_eq!(focused(&screen), Some(card(1)), "right: the card beside it");
    screen.press(Key::ArrowLeft);
    assert_eq!(
        focused(&screen),
        Some(card(0)),
        "left: back to the first card"
    );
    screen.press(Key::ArrowDown);
    assert_eq!(focused(&screen), Some(card(2)), "down: the card under it");
    screen.press(Key::ArrowRight);
    assert_eq!(focused(&screen), Some(card(3)));
    screen.press(Key::ArrowUp);
    assert_eq!(focused(&screen), Some(card(1)), "up: the card above");
    screen.press(Key::ArrowUp);
    assert_eq!(
        focused(&screen),
        Some(field()),
        "up from the top row: the field"
    );
}

#[test]
fn tab_goes_through_the_cards_in_order_and_shift_tab_goes_back() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.press(Key::Tab);
    assert_eq!(focused(&screen), Some(card(0)));
    screen.press(Key::Tab);
    assert_eq!(focused(&screen), Some(card(1)));
    screen.press_with(Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused(&screen), Some(card(0)));
}

#[test]
fn enter_takes_the_card_the_keyboard_is_on() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.press(Key::ArrowDown);
    screen.press(Key::ArrowRight);
    screen.press(Key::Enter);
    screen.settle();
    // "Sound and mic" leads to its page of the way: the sound, the mic and the music.
    assert!(screen.view.way.is_some());
    assert!(screen.find(SOUND_TITLE).is_some(), "{:?}", screen.shown());
}

#[test]
fn typing_while_a_card_has_the_keyboard_goes_to_the_search_field() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.press(Key::ArrowDown);
    assert_eq!(focused(&screen), Some(card(0)));
    screen.type_text("youtube");
    screen.settle();
    assert_eq!(focused(&screen), Some(field()));
    assert!(
        screen
            .view
            .way
            .as_ref()
            .is_some_and(|way| way.field.query == "youtube")
    );
}

#[test]
fn the_arrows_go_through_the_results_and_enter_takes_the_one_the_keyboard_is_on() {
    let list: Vec<deck_host::programs::Program> = (0..300)
        .map(|n| deck_host::programs::Program {
            name: format!("Sample {n:03}"),
            command: format!("/opt/sample/{n:03}"),
            ..deck_host::programs::Program::default()
        })
        .collect();
    let mut screen = Screen::with(DECK);
    screen.view.programs = crate::buttons::programs::Programs::fixed(list, Vec::new());
    screen.press(Key::N);
    screen.type_text("sample");
    screen.settle();
    screen.press(Key::ArrowDown);
    screen.settle();
    assert_eq!(
        focused(&screen),
        Some(found(0)),
        "down from the field: the first result"
    );
    screen.press(Key::ArrowRight);
    screen.settle();
    assert_eq!(focused(&screen), Some(found(1)));
    screen.press(Key::ArrowDown);
    screen.settle();
    assert_eq!(
        focused(&screen),
        Some(found(3)),
        "down: the result under it"
    );
    screen.press(Key::Enter);
    screen.settle();
    add(&mut screen);
    assert_eq!(last(&screen).command, "/opt/sample/003");
}

#[test]
fn the_x_closes_the_way_and_stores_nothing() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    screen.settle();
    let x = glyph("x").expect("a picture").to_string();
    screen.click_on(&x);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn a_program_find_it_yourself_that_is_cancelled_brings_the_way_back_and_stores_nothing() {
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Ok(None));
    let before = file(&screen);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Not in the list? Find it yourself");
    answered(&mut screen);
    assert!(screen.find(OPEN_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before);
}

#[test]
fn the_key_that_opens_the_way_is_not_typed_into_its_search_field() {
    let mut screen = Screen::with(DECK);
    // A real key press sends the key and its letter in one frame.
    screen.frame(vec![
        Event::Key {
            key: Key::N,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        },
        Event::Text("n".to_string()),
    ]);
    screen.settle();
    assert!(
        screen
            .view
            .way
            .as_ref()
            .is_some_and(|way| way.field.query.is_empty()),
        "the n of N is not in the field"
    );
    screen.type_text("youtube");
    screen.settle();
    assert!(
        screen
            .view
            .way
            .as_ref()
            .is_some_and(|way| way.field.query == "youtube")
    );
}

/// N, a few letters, Enter, then Enter again: the first Enter takes the first
/// result, which leads to "This is your button" with the keyboard on "Add to my
/// deck", and the second Enter adds the button.
#[test]
fn n_a_few_letters_then_two_enters_make_a_button() {
    let mut screen = Screen::with(DECK);
    let before = file(&screen);
    screen.press(Key::N);
    screen.type_text("youtube");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before, "nothing is stored before the add");
    assert_eq!(
        focused(&screen),
        Some(egui::Id::NULL.with("way-add")),
        "the keyboard is on Add to my deck"
    );
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_ne!(
        file(&screen),
        before,
        "the button is stored by the second Enter"
    );
    let made = last(&screen);
    assert_eq!(made.url, "https://youtube.com");
    assert_eq!(made.label, "YouTube");
}

/// While the way is open, the keys of the deck do nothing: no button is made,
/// removed or chosen, and the way stays where it is.
#[test]
fn the_keys_of_the_deck_do_nothing_while_the_way_is_open() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    for key in [Key::Delete, Key::PageDown, Key::Home] {
        screen.press(key);
    }
    assert_eq!(screen.ids().len(), 4);
    assert_eq!(screen.open(), "One");
    assert!(screen.view.way.is_some(), "the way is still open");
    assert_eq!(way_page(&screen), crate::buttons::way::Page::What);
}

/// Keys pressed on "Press keys for me" are recorded from the keyboard alone, and
/// "Use these keys" makes the button at its last page.
#[test]
fn keys_recorded_from_the_keyboard_alone_make_a_button_at_its_last_page() {
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Press keys for me");
    screen.settle();
    screen.press_with(Key::C, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("made");
    assert_eq!(made.form.chord, ["ctrl", "c"]);
}

fn way_page(screen: &Screen) -> crate::buttons::way::Page {
    screen.view.way.as_ref().expect("open").page().clone()
}

/// "Press keys in ..." found by a program's name records the keys, and "Use these
/// keys" makes a button whose keys go to that program, at its last page, stored by
/// nothing until "Add to my deck".
#[test]
fn press_keys_in_a_program_makes_keys_that_go_to_that_program() {
    crate::buttons::way::reach::answer_for_this_test(BOTH_WORK);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("browser");
    screen.settle();
    let stored = screen.ids().len();
    screen.click_on("Press keys in Browser");
    screen.settle();
    screen.press_with(Key::C, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("the made button is on the last page");
    assert_eq!(
        crate::buttons::choices::of_form(&made.form),
        crate::buttons::choices::Choice::Keys
    );
    assert!(made.form.to.is_some(), "the keys go to the program");
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    assert_eq!(screen.ids().len(), stored, "nothing is stored yet");
}

/// "Sound and mic" has one card for muting the mic; "Only in one program" is an
/// option of its button.
#[test]
fn muting_the_mic_in_one_program_is_an_option_of_the_mic_button() {
    crate::buttons::way::reach::answer_for_this_test(BOTH_WORK);
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Sound and mic");
    screen.settle();
    assert!(screen.find("Mute my mic in one program").is_none());
    assert!(
        screen.find("Everywhere, or only in one program").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Mute my mic");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    screen.click_on("Browser");
    screen.settle();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("the made button is on the last page");
    assert_eq!(
        crate::buttons::choices::of_form(&made.form),
        crate::buttons::choices::Choice::Mic
    );
    assert!(made.form.of.is_some(), "the mic is the program's");
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
}

/// At rest a page of the way asks for no frame at once: the list of steps (empty, four, twelve), the info
/// page, the last page and a program's page draw once and then wait, as the deck does.
#[test]
fn a_page_of_the_way_asks_for_no_frame_at_rest() {
    let rest = |screen: &mut Screen, page: &str| {
        screen.settle();
        assert!(
            !screen.repaint_now,
            "{page} asks for a frame at once while nothing happens"
        );
    };
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    rest(&mut screen, "the first page");

    screen.click_on("Open something");
    rest(&mut screen, "Open something");
    screen.click_on("Calculator");
    rest(&mut screen, "the last page");
    screen.press(Key::Escape);
    screen.press(Key::Escape);

    for count in [0usize, 4, 12] {
        let steps = (0..count)
            .map(|index| super::steps::pause(index as u64 + 1))
            .collect();
        let mut screen = super::steps::list_with(steps);
        rest(&mut screen, "the list of steps");
    }

    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("show something");
    screen.press(Key::Enter);
    rest(&mut screen, "the info page");
}

/// A card of Big, Compact or Small keeps 0.2.1's place for "Now": in the middle of its height, with the
/// room taken from both lines. Only the cards of the info page put it on the row of the name.
#[test]
fn now_stays_in_the_middle_of_the_bigger_cards() {
    let text = "[[macros]]\nid = \"lock\"\nlabel = \"Lock\"\ngroup = \"One\"\nkind = \"lock\"\n\n";
    let mut screen = Screen::with_text(text);
    screen.click_on("Lock");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    let card = screen
        .boxes
        .iter()
        .find(|(name, role, _)| name.starts_with("Lock it") && *role == eframe::egui::Role::Button)
        .map(|(_, _, at)| *at)
        .expect("the lock card");
    let now = screen
        .words
        .iter()
        .find(|(words, _)| words == "Now")
        .map(|(_, at)| *at)
        .expect("Now is shown");
    assert!(
        (now.center().y - card.center().y).abs() < 3.0,
        "Now is not in the middle of its card: {now:?} in {card:?}"
    );
}
