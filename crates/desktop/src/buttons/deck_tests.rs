//! "Your Decks" as a person uses it, frame by frame and without a screen: the
//! tabs of the decks, the deck and its buttons, the column on the right, with
//! the pointer and with the keyboard alone, against a real store in a temporary
//! folder. The harness is in `screen_tests`.

use super::screen_tests::*;
use super::*;
use eframe::egui::{Event, Key, Modifiers, PointerButton, pos2, vec2};

#[test]
fn the_section_opens_with_the_open_deck_chosen() {
    let screen = Screen::with(THREE);
    assert_eq!(screen.open(), "One");
    assert!(screen.deck_is_chosen(), "{:?}", screen.view.chosen);
    assert!(screen.find("This deck").is_some(), "{:?}", screen.shown());
    assert!(
        screen
            .find("2 buttons. No passwords, no sign-ins.")
            .is_some()
    );
}

#[test]
fn a_click_on_a_tab_opens_the_deck_and_chooses_it_and_a_click_on_a_button_chooses_that() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    assert_eq!(screen.open(), "Two");
    assert!(screen.deck_is_chosen());
    screen.click_on("xx");
    assert_eq!(screen.chosen(), Some("xx"));
    assert!(screen.find("Change").is_some());
    screen.click_on("Three");
    assert!(screen.deck_is_chosen(), "another deck: the deck is chosen");
    assert!(screen.find("This deck").is_some());
}

#[test]
fn a_tab_dragged_to_another_place_writes_the_new_order_once_on_letting_go() {
    let mut screen = Screen::with(THREE);
    let before = std::fs::read_to_string(&screen.path).expect("read");
    let (from, to) = (screen.at("Three"), screen.at("One") - vec2(40.0, 0.0));
    screen.drag_to(from, to);
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"], "nothing while held");
    assert_eq!(std::fs::read_to_string(&screen.path).expect("read"), before);
    screen.drop_at(to);
    assert_eq!(screen.view.order, ["Three", "One", "Two"]);
    assert_eq!(screen.ids(), ["yy", "aa", "bb", "xx"]);
    let kept = std::fs::read_to_string(screen.path.with_extension("toml.bak")).expect("backup");
    assert_eq!(
        kept, before,
        "one write: the backup is the file from before"
    );
}

#[test]
fn a_dragged_tab_stays_where_it_was_after_escape() {
    let mut screen = Screen::with(THREE);
    let (from, to) = (screen.at("Three"), screen.at("One") - vec2(40.0, 0.0));
    screen.drag_to(from, to);
    screen.press(Key::Escape);
    screen.drop_at(to);
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"]);
}

#[test]
fn a_button_dropped_on_a_tab_moves_to_that_deck_and_the_decks_keep_their_order() {
    let mut screen = Screen::with(THREE);
    let (from, to) = (screen.at("aa"), screen.at("Three"));
    screen.drag_to(from, to);
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"], "nothing while held");
    screen.drop_at(to);
    assert_eq!(
        screen.decks_of(),
        pairs(&[
            ("bb", "One"),
            ("xx", "Two"),
            ("yy", "Three"),
            ("aa", "Three")
        ])
    );
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert_eq!(screen.open(), "One", "the window stays on the deck");
    assert_eq!(screen.chosen(), Some("bb"), "the neighbour is chosen");
}

#[test]
fn the_last_button_dragged_to_another_tab_leaves_its_deck_empty_and_chosen() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    let (from, to) = (screen.at("xx"), screen.at("One"));
    screen.drag_to(from, to);
    screen.drop_at(to);
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert_eq!(screen.open(), "Two");
    assert!(screen.deck_is_chosen());
}

#[test]
fn escape_in_the_deck_name_field_gives_back_the_old_name_and_enter_saves() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::Enter);
    assert!(screen.text_field_has_the_keyboard(), "Enter on the tab");
    screen.type_text("Work");
    screen.press(Key::Escape);
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert_eq!(screen.decks_of()[0].1, "One");
    assert!(!screen.text_field_has_the_keyboard());

    screen.press(Key::Enter);
    screen.type_text("Work");
    screen.press(Key::Enter);
    assert_eq!(screen.view.order, ["Work", "Two", "Three"]);
    assert_eq!(screen.decks_of()[0].1, "Work");
    assert!(!screen.text_field_has_the_keyboard());
}

#[test]
fn an_empty_deck_name_gives_back_the_old_one() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::Enter);
    screen.press(Key::Backspace);
    screen.press(Key::Enter);
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
}

#[test]
fn escape_in_a_button_name_gives_back_the_old_one_even_when_it_was_already_saved() {
    let mut screen = Screen::with(THREE);
    screen.click_on("bb");
    screen.press(Key::Enter);
    assert!(screen.text_field_has_the_keyboard());
    screen.type_text("Renamed");
    // Longer than the pause after which typing is stored.
    screen.settle();
    assert_eq!(screen.label_of("bb"), "Renamed");
    screen.press(Key::Escape);
    assert_eq!(screen.label_of("bb"), "bb");
    assert!(!screen.text_field_has_the_keyboard());
    assert_eq!(screen.chosen(), Some("bb"), "Esc goes back to the button");
}

#[test]
fn an_emptied_button_name_gives_back_the_old_one_and_is_never_stored() {
    let mut screen = Screen::with(THREE);
    screen.click_on("bb");
    screen.press(Key::Enter);
    screen.press(Key::Backspace);
    screen.settle();
    assert_eq!(screen.label_of("bb"), "bb", "not stored while empty");
    screen.press(Key::Enter);
    assert_eq!(screen.label_of("bb"), "bb");
    assert!(screen.find("Button").is_none(), "{:?}", screen.shown());
}

#[test]
fn deleting_a_button_chooses_its_neighbour_and_undo_chooses_it_again() {
    let mut screen = Screen::with(THREE);
    screen.click_on("aa");
    screen.click_on("Delete");
    assert_eq!(screen.chosen(), Some("bb"));
    screen.click_on("Undo");
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"]);
    assert_eq!(screen.chosen(), Some("aa"));
}

#[test]
fn deleting_the_only_button_of_a_deck_chooses_the_deck() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    screen.click_on("xx");
    screen.click_on("Delete");
    assert_eq!(screen.open(), "Two", "the deck stays");
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert!(screen.deck_is_chosen());
    assert!(
        screen
            .find("No buttons. No passwords, no sign-ins.")
            .is_some(),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn delete_deck_chooses_the_next_deck_and_undo_chooses_the_one_that_came_back() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    screen.click_on("Delete deck");
    assert_eq!(screen.view.order, ["One", "Three"]);
    assert_eq!(screen.open(), "Three");
    assert!(screen.deck_is_chosen());
    screen.click_on("Undo");
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    assert_eq!(screen.open(), "Two");
    assert!(screen.deck_is_chosen());
}

#[test]
fn the_buttons_of_the_column_move_the_deck_and_are_grey_at_the_ends() {
    let mut screen = Screen::with(THREE);
    screen.click_on("To the left");
    assert_eq!(screen.view.order, ["One", "Two", "Three"], "the first deck");
    screen.click_on("To the right");
    assert_eq!(screen.view.order, ["Two", "One", "Three"]);
    assert_eq!(screen.ids(), ["xx", "aa", "bb", "yy"]);
}

#[test]
fn a_new_deck_is_opened_chosen_and_its_name_is_ready_to_type() {
    let mut screen = Screen::with(THREE);
    screen.click_on("New deck");
    screen.click_on("Empty deck");
    assert_eq!(screen.open(), "New deck");
    assert!(screen.deck_is_chosen());
    assert!(screen.text_field_has_the_keyboard());
    screen.type_text("Music");
    screen.press(Key::Enter);
    assert_eq!(screen.view.order, ["One", "Two", "Three", "Music"]);
}

#[test]
fn arrows_go_between_the_buttons_up_to_the_tabs_and_down_again() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::ArrowDown);
    assert_eq!(screen.chosen(), Some("aa"), "down from the tab");
    screen.press(Key::ArrowRight);
    assert_eq!(screen.chosen(), Some("bb"));
    screen.press(Key::ArrowUp);
    assert!(screen.deck_is_chosen(), "up from the first row");
    screen.press(Key::ArrowRight);
    assert_eq!(screen.open(), "Two");
    assert!(screen.deck_is_chosen());
    screen.press(Key::ArrowDown);
    assert_eq!(screen.chosen(), Some("xx"));
}

#[test]
fn page_keys_change_the_deck_and_home_and_end_go_to_the_first_and_last_button() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::End);
    assert_eq!(screen.chosen(), Some("bb"));
    screen.press(Key::Home);
    assert_eq!(screen.chosen(), Some("aa"));
    screen.press(Key::PageDown);
    assert_eq!(screen.open(), "Two");
    assert!(screen.deck_is_chosen());
    screen.press(Key::PageDown);
    screen.press(Key::PageDown);
    assert_eq!(screen.open(), "Three", "the last deck stays");
    screen.press(Key::PageUp);
    assert_eq!(screen.open(), "Two");
}

#[test]
fn shift_or_alt_with_arrows_moves_the_button_or_the_deck() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::ArrowDown);
    screen.shift(Key::ArrowRight);
    assert_eq!(screen.read_order(), ["bb", "aa"]);
    assert_eq!(screen.chosen(), Some("aa"));
    screen.press_with(Key::ArrowLeft, Modifiers::ALT);
    assert_eq!(screen.read_order(), ["aa", "bb"]);
    // Down into the gap under it, which stays.
    screen.shift(Key::ArrowDown);
    assert_eq!(screen.place_of("aa"), Some((1, 0)));
    assert_eq!(screen.place_of("bb"), Some((0, 1)));
    screen.shift(Key::ArrowUp);
    assert_eq!(screen.place_of("aa"), Some((0, 0)));
    assert_eq!(
        screen.ids(),
        ["aa", "bb", "xx", "yy"],
        "the file keeps its order"
    );
    screen.press(Key::ArrowUp);
    screen.shift(Key::ArrowRight);
    assert_eq!(screen.view.order, ["Two", "One", "Three"]);
    assert_eq!(screen.open(), "One");
    assert!(screen.deck_is_chosen());
}

#[test]
fn n_makes_a_new_button_delete_deletes_it_and_a_button_and_undo_is_reached_by_arrows() {
    let mut screen = Screen::with(THREE);
    // A website typed in full, made in the way and added: it stands last in the deck.
    screen.press(Key::N);
    screen.type_text("youtube.com");
    screen.press(Key::Enter);
    screen.click_on("Add to my deck");
    assert_eq!(
        screen.ids(),
        ["aa", "bb", "youtube", "xx", "yy"],
        "it stands behind the chosen button"
    );
    assert_eq!(screen.chosen(), Some("youtube"));
    screen.press(Key::Delete);
    assert_eq!(screen.chosen(), Some("bb"), "the neighbour");
    screen.press(Key::Delete);
    assert_eq!(screen.ids(), ["aa", "xx", "yy"]);
    assert_eq!(screen.chosen(), Some("aa"));
    // Down through the empty row to the bar.
    screen.press(Key::ArrowDown);
    screen.press(Key::ArrowDown);
    screen.press(Key::Enter);
    assert_eq!(
        screen.ids(),
        ["aa", "bb", "xx", "yy"],
        "Undo brings back the last one deleted"
    );
    assert_eq!(screen.chosen(), Some("bb"));
}

#[test]
fn only_one_white_frame_stands_and_it_is_where_the_keyboard_is() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::ArrowDown);
    assert_eq!(screen.frames(), 1, "round the button");
    screen.press(Key::ArrowDown);
    assert_eq!(screen.frames(), 1, "round Add");
    screen.press(Key::ArrowUp);
    screen.press(Key::Delete);
    screen.press(Key::ArrowDown);
    screen.press(Key::ArrowDown);
    assert_eq!(screen.frames(), 1, "round Undo");
    screen.press(Key::ArrowUp);
    screen.press(Key::ArrowUp);
    for _ in 0..3 {
        screen.press(Key::ArrowRight);
    }
    assert_eq!(screen.frames(), 1, "round New deck");
}

#[test]
fn the_list_of_all_decks_is_used_with_the_keys_and_shows_where_they_are() {
    let names: Vec<String> = (1..=12).map(|n| format!("Deck {n}")).collect();
    let ids: Vec<String> = (1..=12).map(|n| format!("b{n}")).collect();
    let buttons: Vec<(&str, &str)> = ids
        .iter()
        .zip(&names)
        .map(|(id, deck)| (id.as_str(), deck.as_str()))
        .collect();
    let mut screen = Screen::with(&buttons);
    for _ in 0..12 {
        screen.press(Key::ArrowRight);
    }
    assert_eq!(screen.open(), "Deck 12");
    screen.press(Key::Enter);
    assert!(screen.view.all_decks.is_some(), "Enter on All decks");
    assert_eq!(screen.frames(), 1, "in the list");
    let on_the_last = screen.outlines[0];
    assert!(on_the_last.top() > 170.0, "below the tabs: {on_the_last:?}");
    screen.press(Key::ArrowUp);
    screen.press(Key::ArrowLeft);
    assert_eq!(screen.frames(), 1);
    assert_ne!(screen.outlines[0], on_the_last, "it went with the arrows");
    screen.press(Key::Enter);
    assert!(screen.view.all_decks.is_none());
    assert_eq!(screen.open(), "Deck 9");
    assert_eq!(screen.frames(), 1, "on the tab of the picked deck");

    screen.press(Key::ArrowRight);
    screen.press(Key::ArrowRight);
    screen.press(Key::ArrowRight);
    screen.press(Key::ArrowRight);
    screen.press(Key::Enter);
    screen.press(Key::Escape);
    assert!(screen.view.all_decks.is_none(), "Esc closes the list");
    assert_eq!(screen.open(), "Deck 12");
}

#[test]
fn a_button_held_at_the_end_of_a_long_row_reaches_the_last_deck_and_the_row_comes_back() {
    let names: Vec<String> = (1..=12).map(|n| format!("Deck {n}")).collect();
    let ids: Vec<String> = (1..=12).map(|n| format!("b{n}")).collect();
    let buttons: Vec<(&str, &str)> = ids
        .iter()
        .zip(&names)
        .map(|(id, deck)| (id.as_str(), deck.as_str()))
        .collect();
    let mut screen = Screen::with(&buttons);
    assert!(screen.find("Deck 12").is_none(), "out of view");
    let slot = screen.view.tabs.slot().expect("tabs");
    let end = pos2(slot.right() - 10.0, slot.center().y);
    let from = screen.at("b1");
    screen.drag_to(from, end);
    for _ in 0..200 {
        screen.frame(Vec::new());
    }
    let last = screen.at("Deck 12");
    screen.move_to(last);
    screen.drop_at(last);
    assert_eq!(
        screen
            .decks_of()
            .last()
            .map(|(id, deck)| (id.as_str(), deck.as_str())),
        Some(("b1", "Deck 12"))
    );
    assert!(
        screen.find("Deck 1").is_some_and(|at| at.x < COLUMN),
        "the open deck is in view again"
    );
}

#[test]
fn a_list_of_the_column_gives_the_keyboard_back_to_its_button_and_esc_again_to_the_deck_button() {
    let mut screen = Screen::with(THREE);
    screen.click_on("bb");
    // Enter goes into the name field, Tab on to "Move to ...", which lists the other decks.
    screen.press(Key::Enter);
    // The column's picks, colours and options come before the foot: more steps.
    screen.tab_to_within("buttons-edit-move", 80);
    let move_to = screen.ctx.memory(|m| m.focused());
    screen.press(Key::Enter);
    assert!(screen.view.edit.moving, "the other decks are listed");
    screen.press(Key::Delete);
    assert_eq!(screen.ids().len(), 4, "no deck key acts in a list");
    screen.press(Key::Escape);
    assert!(!screen.view.edit.moving, "Esc closes the list");
    assert_eq!(screen.ctx.memory(|m| m.focused()), move_to);
    screen.press(Key::Escape);
    assert_eq!(screen.chosen(), Some("bb"));
    screen.press(Key::ArrowLeft);
    assert_eq!(
        screen.chosen(),
        Some("aa"),
        "the keyboard is on the deck again"
    );

    // Picking with Enter moves the button to that deck: its first deck has the keyboard.
    screen.press(Key::Enter);
    screen.tab_to_within("buttons-edit-move", 80);
    screen.press(Key::Enter);
    assert_eq!(
        screen.ctx.memory(|m| m.focused()),
        Some(crate::buttons::edit::move_id("Two"))
    );
    screen.press(Key::Enter);
    assert_eq!(screen.open(), "Two");
    assert_eq!(screen.chosen(), Some("aa"));
}

#[test]
fn delete_on_a_tab_deletes_the_deck() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::ArrowRight);
    screen.press(Key::Delete);
    assert_eq!(screen.view.order, ["One", "Three"]);
    assert_eq!(screen.ids(), ["aa", "bb", "yy"]);
}

#[test]
fn no_key_of_the_deck_acts_while_a_name_is_typed() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::ArrowDown);
    screen.press(Key::Enter);
    assert!(screen.text_field_has_the_keyboard());
    for key in [
        Key::N,
        Key::Delete,
        Key::PageDown,
        Key::Home,
        Key::ArrowDown,
        Key::ArrowRight,
    ] {
        screen.press(key);
    }
    screen.shift(Key::ArrowRight);
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"]);
    assert_eq!(screen.open(), "One");
    assert_eq!(screen.chosen(), Some("aa"));
}

#[test]
fn right_from_the_last_tab_reaches_new_deck_and_enter_makes_one() {
    let mut screen = Screen::with(THREE);
    for _ in 0..3 {
        screen.press(Key::ArrowRight);
    }
    assert_eq!(screen.open(), "Three");
    screen.press(Key::Enter);
    screen.click_on("Empty deck");
    assert_eq!(screen.open(), "New deck");
    assert!(screen.text_field_has_the_keyboard());
}

#[test]
fn nothing_breaks_with_no_deck_and_every_key_pressed() {
    let mut screen = Screen::with(&[]);
    for key in [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Enter,
        Key::PageUp,
        Key::PageDown,
        Key::Home,
        Key::End,
        Key::Delete,
        Key::Escape,
    ] {
        screen.press(key);
        screen.shift(key);
    }
    assert!(screen.view.order.is_empty());
    screen.press(Key::N);
    assert!(screen.view.order.is_empty(), "nothing before a choice");
    screen.press(Key::Escape);
    assert!(
        screen.view.order.is_empty(),
        "Esc closes the way with nothing made"
    );
}

#[test]
fn undo_after_the_emptied_deck_was_renamed_puts_the_button_back_into_it() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    screen.click_on("xx");
    screen.click_on("Delete");
    // The bar with Undo stays six seconds only.
    screen.patience = 6;
    screen.press(Key::ArrowUp);
    screen.press(Key::Enter);
    screen.type_text("Work");
    screen.press(Key::Enter);
    screen.click_on("Undo");
    assert_eq!(screen.view.order, ["One", "Work", "Three"]);
    assert_eq!(screen.decks_of()[2], ("xx".to_string(), "Work".to_string()));
}

#[test]
fn undo_after_the_emptied_deck_was_moved_keeps_the_file_in_the_order_of_the_row() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    screen.click_on("xx");
    screen.click_on("Delete");
    screen.press(Key::ArrowUp);
    screen.shift(Key::ArrowLeft);
    assert_eq!(screen.view.order, ["Two", "One", "Three"]);
    screen.click_on("Undo");
    assert_eq!(screen.ids(), ["xx", "aa", "bb", "yy"]);
}

#[test]
fn a_name_typed_just_before_a_quick_tap_on_new_deck_is_kept() {
    let mut screen = Screen::with(THREE);
    screen.press(Key::Enter);
    screen.type_text("Work");
    let at = screen.at("New deck");
    screen.move_to(at);
    // A tap on a touchpad can press and let go within one frame.
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    screen.frame(vec![press(true), press(false)]);
    screen.settle();
    screen.click_on("Empty deck");
    assert_eq!(screen.view.order, ["Work", "Two", "Three", "New deck"]);
}

/// The app quit and started again: a new view, told which decks were empty.
fn restarted(screen: &mut Screen) {
    let kept = screen
        .view
        .empty_decks()
        .expect("the store was read")
        .to_vec();
    screen.view = view();
    screen.view.restore_empty_decks(kept);
    screen.settle();
}

#[test]
fn a_deck_without_buttons_is_there_again_after_a_restart_in_its_place() {
    let mut screen = Screen::with(THREE);
    screen.click_on("New deck");
    screen.click_on("Empty deck");
    screen.type_text("Music");
    screen.press(Key::Enter);
    screen.click_on("To the left");
    screen.click_on("To the left");
    assert_eq!(screen.view.order, ["One", "Music", "Two", "Three"]);
    restarted(&mut screen);
    assert_eq!(screen.view.order, ["One", "Music", "Two", "Three"]);
    assert_eq!(screen.ids(), ["aa", "bb", "xx", "yy"], "nothing is written");
}

#[test]
fn a_deck_that_was_emptied_stays_over_a_restart_until_it_is_deleted() {
    let mut screen = Screen::with(THREE);
    screen.click_on("Two");
    screen.click_on("xx");
    screen.click_on("Delete");
    restarted(&mut screen);
    assert_eq!(screen.view.order, ["One", "Two", "Three"]);
    screen.click_on("Two");
    screen.click_on("Delete deck");
    restarted(&mut screen);
    assert_eq!(screen.view.order, ["One", "Three"]);
}

#[test]
fn a_remembered_deck_that_has_buttons_in_the_file_is_not_shown_twice() {
    let mut screen = Screen::with(THREE);
    screen.view = view();
    screen.view.restore_empty_decks(vec![
        EmptyDeck {
            name: "Two".into(),
            place: 0,
        },
        EmptyDeck {
            name: "Later".into(),
            place: 99,
        },
    ]);
    assert_eq!(screen.view.empty_decks(), None, "the store is not read yet");
    screen.settle();
    assert_eq!(screen.view.order, ["One", "Two", "Three", "Later"]);
    let kept: Vec<&str> = screen
        .view
        .empty_decks()
        .expect("read")
        .iter()
        .map(|d| d.name.as_str())
        .collect();
    assert_eq!(kept, ["Later"]);
}

#[test]
fn a_deck_lists_the_programs_that_bring_it_to_the_front_and_a_click_takes_one_off() {
    let mut screen = Screen::with(THREE);
    let layout = std::sync::Arc::new(deck_host::layout::LayoutStore::load(
        screen.path.with_file_name("layout.toml"),
    ));
    layout.set_follow("Two", "OBS Studio").expect("saved");
    screen.view.layout = Some(layout.clone());
    screen.click_on("Two");
    assert!(screen.words.iter().any(|(word, _)| word == "OBS Studio"));
    screen.click_named("Take it away", egui::Role::Button);
    assert!(layout.follows().is_empty());
}

#[test]
fn a_button_not_allowed_yet_is_dimmed_and_says_so_on_the_deck() {
    let screen = Screen::with_text(
        r#"
[[macros]]
id = "start"
label = "Start"
group = "Stream"
command = "obs"
allowed = false
"#,
    );
    assert!(screen.find("Not allowed yet").is_some());
}

#[test]
fn allow_in_the_editor_comes_after_seeing_the_whole_command() {
    let mut screen = Screen::with_text(
        r#"
[[macros]]
id = "start"
label = "Start"
group = "Stream"
command = "obs"
allowed = false
"#,
    );
    screen.click_on("Start");
    screen.click_on("See it");
    screen.click_on("Allow");
    let kept = screen.handles.store.list();
    assert!(kept.iter().any(|def| def.id == "start" && def.allowed));
}

#[test]
fn a_button_not_allowed_yet_has_no_try_it_and_runs_nothing() {
    let mut screen = Screen::with_text(
        r#"
[[macros]]
id = "start"
label = "Start"
group = "Stream"
command = "obs"
allowed = false
"#,
    );
    screen.click_on("Start");
    assert!(screen.find("Try it").is_none(), "{:?}", screen.shown());
    assert!(screen.find("Allow").is_some());
}

#[test]
fn the_note_that_the_front_is_unknown_keeps_8px_from_the_key_below_at_the_smallest_window() {
    deck_panel::answer_front_for_this_test(false);
    let mut screen = Screen::with(THREE);
    // The smallest size the window can have (run.rs WINDOW_MIN_SIZE).
    screen.size = vec2(1000.0, 640.0);
    screen.settle();
    let note = screen
        .words
        .iter()
        .find(|(text, _)| text.starts_with("This desktop does not tell"))
        .map(|(_, rect)| *rect)
        .expect("the note is shown");
    let key = screen
        .boxes
        .iter()
        .find(|(label, _, _)| label == "Choose a program")
        .map(|(_, _, rect)| *rect)
        .expect("the key is shown");
    assert!(
        key.top() - note.bottom() >= 8.0,
        "note {note:?}, key {key:?}"
    );
}
