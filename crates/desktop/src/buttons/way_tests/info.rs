//! The info tile on the way: "Show something" on "Control this PC" after the timer,
//! found by typing its kinds, the page with its eight cards and the answers under
//! the chosen one, "Add to my deck" dimmed with its reason, and a connection that is
//! off with the way to it. The disks and the connections are given by the test.

use super::*;
use crate::buttons::way::info_page::{self, DiskChoice, Links};
use crate::buttons::way::reach::{Reach, answer_for_this_test};
use crate::sections::Section;
use deck_host::levels::Offers;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One")];
const PAGE: &str = "What should the tile show?";

fn offering() {
    answer_for_this_test(Reach {
        keys: true,
        mic: true,
        levels: Offers::default(),
    });
}

fn shows(screen: &Screen, text: &str) -> bool {
    screen.find(text).is_some()
}

fn disks(list: &[(&str, &str)]) -> Vec<DiskChoice> {
    list.iter()
        .enumerate()
        .map(|(index, (mount, name))| DiskChoice {
            mount: mount.to_string(),
            name: name.to_string(),
            system: index == 0,
        })
        .collect()
}

/// Scrolls the sheet's page down, to the cards below the fold.
fn scroll_down(screen: &mut Screen) {
    screen.move_to(egui::pos2(800.0, 420.0));
    screen.frame(vec![egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -4000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    }]);
    screen.settle();
}

/// The way open on the info page, with the card of `card` pressed.
fn page_with(card: &str) -> Screen {
    offering();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.click_on("Control this PC");
    screen.settle();
    scroll_down(&mut screen);
    screen.click_on("Show something");
    screen.settle();
    assert!(shows(&screen, PAGE), "{:?}", screen.shown());
    screen.click_on(card);
    screen.settle();
    screen
}

#[test]
fn show_something_is_a_card_after_the_timer_and_opens_the_page_with_its_eight_cards() {
    offering();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.click_on("Control this PC");
    screen.settle();
    scroll_down(&mut screen);
    assert!(
        shows(&screen, "A number or a short text, always up to date"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Show something");
    screen.settle();
    assert!(shows(&screen, PAGE), "{:?}", screen.shown());
    assert!(
        shows(
            &screen,
            "Nothing is pressed here. It shows the value and updates by itself."
        ),
        "{:?}",
        screen.shown()
    );
    for card in info_page::CARDS.iter() {
        assert!(
            shows(&screen, card.title),
            "{} is not a card: {:?}",
            card.title,
            screen.shown()
        );
    }
}

#[test]
fn a_disk_is_found_by_typing_and_its_tile_is_added_to_the_name_page() {
    offering();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("disk");
    screen.settle();
    screen.click_on("Disk");
    screen.settle();
    assert!(shows(&screen, PAGE), "{:?}", screen.shown());
    // "Now" is for today's answer of a stored tile being changed; a chosen card has a ring instead.
    assert!(
        !shows(&screen, "Now"),
        "nothing is marked Now while a tile is made: {:?}",
        screen.shown()
    );
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    assert!(
        screen.view.way.is_some(),
        "nothing is stored before the name page adds it"
    );
}

#[test]
fn a_disk_list_shows_only_when_the_pc_has_more_than_one_disk() {
    info_page::answer_for_this_test(None, disks(&[("/", "512 GB, /")]));
    let screen = page_with("Disk");
    assert!(!shows(&screen, "Which disk"), "{:?}", screen.shown());
    info_page::answer_for_this_test(
        None,
        disks(&[("/", "512 GB, /"), ("/data", "2000 GB, /data")]),
    );
    let mut screen = page_with("Disk");
    assert!(shows(&screen, "Which disk"), "{:?}", screen.shown());
    assert!(
        shows(&screen, "512 GB, /"),
        "the system's disk is the value: {:?}",
        screen.shown()
    );
    assert!(
        !shows(&screen, "2000 GB, /data"),
        "the list is shut: {:?}",
        screen.shown()
    );
    // Opened, the list has each disk; a press on the other one chooses it.
    screen.click_on("512 GB, /");
    screen.settle();
    assert!(shows(&screen, "2000 GB, /data"), "{:?}", screen.shown());
    screen.click_on("2000 GB, /data");
    screen.settle();
    assert!(
        shows(&screen, "2000 GB, /data"),
        "the value is the chosen disk: {:?}",
        screen.shown()
    );
    let way = screen.view.way.as_ref().expect("the way is open");
    assert_eq!(way.info.disk.as_deref(), Some("/data"));
}

#[test]
fn an_ai_limit_asks_which_one_its_time_and_its_warning() {
    let screen = page_with("AI limit");
    for words in [
        "Which one?",
        "Claude",
        "OpenCode Go",
        "Antigravity",
        "5 hours",
        "This week",
    ] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
    // OpenCode Go reports a month too; the others do not.
    assert!(!shows(&screen, "This month"), "{:?}", screen.shown());
    // A switch's words are its accessible name, not painted text.
    assert!(
        screen
            .names
            .iter()
            .any(|(name, _)| name == "Warn me when it is over"),
        "{:?}",
        screen.names
    );
}

#[test]
fn days_until_says_what_is_missing_and_a_date_that_does_not_exist() {
    let mut screen = page_with("Days until");
    assert!(
        shows(&screen, "Write the date first."),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Date"), "{:?}", screen.shown());
    {
        let way = screen.view.way.as_mut().expect("the way is open");
        way.info.day = "31".into();
        way.info.month = Some(2);
        way.info.year = "2027".into();
    }
    screen.settle();
    assert!(
        shows(&screen, "This date does not exist."),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn a_city_is_found_while_typed_and_one_is_chosen_for_the_tile() {
    let mut screen = page_with("Time in a city");
    assert!(
        shows(&screen, "Choose a city first."),
        "{:?}",
        screen.shown()
    );
    {
        let way = screen.view.way.as_mut().expect("the way is open");
        way.info_city.query = "tok".into();
    }
    screen.settle();
    screen.click_on("Tokyo");
    screen.settle();
    assert!(
        !shows(&screen, "Choose a city first."),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Chosen: Tokyo"), "{:?}", screen.shown());
}

#[test]
fn your_own_script_needs_text_and_asks_how_often_it_runs() {
    let mut screen = page_with("Your own script");
    scroll_down(&mut screen);
    assert!(
        shows(&screen, "Write something first."),
        "{:?}",
        screen.shown()
    );
    for words in ["Every 10 seconds", "1 minute", "5 minutes", "How often"] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
}

#[test]
fn a_connection_that_is_off_says_so_and_leads_to_connections() {
    info_page::answer_for_this_test(
        Some(Links {
            github: false,
            calendar: true,
        }),
        Vec::new(),
    );
    let mut screen = page_with("Reviews (GitHub)");
    assert!(
        shows(&screen, "GitHub is off. Switch it on under Connections."),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Connections");
    screen.settle();
    assert_eq!(screen.view.go_to, Some(Section::Connections));
    assert!(screen.view.way.is_none(), "the way closes for the section");
}

#[test]
fn a_connection_that_is_on_says_nothing_about_it() {
    info_page::answer_for_this_test(
        Some(Links {
            github: true,
            calendar: true,
        }),
        Vec::new(),
    );
    let screen = page_with("Build (GitHub)");
    assert!(
        !shows(&screen, "Switch it on under Connections."),
        "{:?}",
        screen.shown()
    );
}

/// The left side of the page: the tile with its name, "One moment" while the value is asked for, and what it shows.
#[test]
fn the_left_side_shows_the_tile_one_moment_and_what_it_shows() {
    let screen = page_with("Disk");
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
    assert!(
        shows(
            &screen,
            "It shows how full your disk is. It warns you when it is over 90%."
        ),
        "{:?}",
        screen.shown()
    );
    assert!(
        !shows(&screen, "Try it"),
        "a disk has no Try it: {:?}",
        screen.shown()
    );
}

/// A script shows "Try it" once it has text. Nothing runs in a test: the preview has no host
/// here, so the value stays at "One moment".
#[test]
fn a_script_has_try_it_once_it_has_text() {
    let mut screen = page_with("Your own script");
    assert!(!shows(&screen, "Try it"), "{:?}", screen.shown());
    {
        let way = screen.view.way.as_mut().expect("the way is open");
        way.script = "echo 1".into();
    }
    screen.settle();
    assert!(shows(&screen, "Try it"), "{:?}", screen.shown());
    assert!(
        shows(
            &screen,
            "It shows the last line of your script, every minute."
        ),
        "{:?}",
        screen.shown()
    );
}

/// Said with the spaces taken out, as a sentence is drawn in pieces.
fn said(screen: &Screen, words: &str) -> bool {
    let joined: String = screen.shown().concat();
    let spaceless = |text: &str| text.split_whitespace().collect::<String>();
    spaceless(&joined).contains(&spaceless(words))
}

fn file(screen: &Screen) -> String {
    std::fs::read_to_string(&screen.path).expect("read")
}

/// A stored info tile of `shows` (its table as the file writes it), and two other buttons.
fn stored(table: &str) -> String {
    format!(
        "{}[[macros]]\nid = \"info\"\nlabel = \"Disk\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\n{table}\n",
        DECK.iter()
            .map(|(id, group)| format!(
                "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n"
            ))
            .collect::<String>()
    )
}

/// The name page: a made tile asks for its name only, and nothing else of a button.
#[test]
fn a_made_tile_asks_for_its_name_only() {
    let mut screen = page_with("Disk");
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    assert!(shows(&screen, "Name"), "{:?}", screen.shown());
    for gone in ["Picture", "Color", "Ask me first", "Try it", "If you want"] {
        assert!(
            !shows(&screen, gone),
            "{gone} is shown: {:?}",
            screen.shown()
        );
    }
}

/// "Add to my deck" on the name page stores the tile as an info table, not as a button of other kind.
#[test]
fn adding_the_tile_stores_it_as_an_info_table() {
    let mut screen = page_with("Disk");
    screen.click_on("Add to my deck");
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"info\""), "{text}");
    assert!(text.contains("shows = \"disk\""), "{text}");
    assert!(text.contains("warn_over = 90"), "{text}");
    assert!(
        screen.view.way.is_none(),
        "the way closes once the tile is added"
    );
}

/// "Days until" has its name field ready to type in: only the person knows what it is.
#[test]
fn days_until_has_its_name_field_ready() {
    let mut screen = page_with("Days until");
    {
        let way = screen.view.way.as_mut().expect("the way is open");
        way.info.day = "8".into();
        way.info.month = Some(1);
        way.info.year = "2027".into();
    }
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.as_ref())
        .expect("the tile is made");
    assert!(made.nameless, "its name field takes the keyboard");
}

/// A stored tile opens its column: its sentence, its warning, its size and Change; no picture, colour or Try it.
#[test]
fn a_stored_tile_opens_its_column_with_its_sentence_and_warning() {
    let mut screen = Screen::with_text(&stored("shows = \"disk\"\nwarn_over = 90"));
    screen.click_on("Disk");
    screen.settle();
    assert!(
        said(
            &screen,
            "It shows how full your disk is. It warns you when it is over 90%."
        ),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
    assert!(
        screen
            .names
            .iter()
            .any(|(name, _)| name == "Warn me when it is over"),
        "{:?}",
        screen.names
    );
    for gone in ["Picture", "Color", "Try it", "If you want"] {
        assert!(
            !shows(&screen, gone),
            "{gone} is shown: {:?}",
            screen.shown()
        );
    }
}

/// Change on a stored tile opens its page with today's answer marked "Now" and the answers filled in.
#[test]
fn change_opens_the_page_with_todays_answer_marked_now() {
    let mut screen = Screen::with_text(&stored("shows = \"disk\"\nwarn_over = 75"));
    screen.click_on("Disk");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    assert!(shows(&screen, PAGE), "{:?}", screen.shown());
    assert!(shows(&screen, "Now"), "{:?}", screen.shown());
    let way = screen.view.way.as_ref().expect("the way is open");
    assert_eq!(way.info.shows, Some(deck_host::macros::info::Shows::Disk));
    assert_eq!(way.info.warn, "75");
}

/// At 1000 by 640 the page still has its way back and its add button.
#[test]
fn the_page_works_at_the_small_window_size() {
    let mut screen = page_with("Disk");
    screen.size = egui::vec2(1000.0, 640.0);
    screen.settle();
    assert!(shows(&screen, "Back"), "{:?}", screen.shown());
    assert!(shows(&screen, "Add to my deck"), "{:?}", screen.shown());
    assert!(shows(&screen, PAGE), "{:?}", screen.shown());
}

/// A stored script tile of the info kind, as the file writes it.
fn stored_script() -> String {
    format!(
        "{}[[macros]]\nid = \"info\"\nlabel = \"My script\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\nshows = \"script\"\ninterpreter = \"sh\"\nscript = \"echo 1\"\nevery = 60\n\n",
        DECK.iter()
            .map(|(id, group)| format!(
                "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n"
            ))
            .collect::<String>()
    )
}

/// A script is run only by "Try it": it says "Press Try it" until then, and "One moment" while it runs.
#[test]
fn a_script_says_press_try_it_and_runs_only_when_tried() {
    let mut screen = page_with("Your own script");
    screen.view.way.as_mut().expect("the way is open").script = "echo 1".into();
    screen.settle();
    assert!(shows(&screen, "Press Try it"), "{:?}", screen.shown());
    screen.click_on("Try it");
    screen.settle();
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
    assert!(!shows(&screen, "Press Try it"), "{:?}", screen.shown());
}

/// Typing on a script ends its run and says "Press Try it" again: nothing runs by itself.
#[test]
fn a_change_of_the_text_says_press_try_it_again() {
    let mut screen = page_with("Your own script");
    screen.view.way.as_mut().expect("the way is open").script = "echo 1".into();
    screen.settle();
    screen.click_on("Try it");
    screen.settle();
    screen.view.way.as_mut().expect("the way is open").script = "echo 12".into();
    screen.settle();
    assert!(shows(&screen, "Press Try it"), "{:?}", screen.shown());
}

/// Going to the last page and back, and opening a stored script with Change, runs nothing.
#[test]
fn a_script_runs_nothing_on_the_last_page_or_when_changed() {
    let mut screen = page_with("Your own script");
    screen.view.way.as_mut().expect("the way is open").script = "echo 1".into();
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    assert!(
        !shows(&screen, "One moment"),
        "nothing ran: {:?}",
        screen.shown()
    );
    screen.click_on("Back");
    screen.settle();
    assert!(shows(&screen, "Press Try it"), "{:?}", screen.shown());

    let mut stored_screen = Screen::with_text(&stored_script());
    stored_screen.click_on("My script");
    stored_screen.settle();
    stored_screen.click_on("Change");
    stored_screen.settle();
    assert!(
        shows(&stored_screen, "Press Try it"),
        "{:?}",
        stored_screen.shown()
    );
    assert!(
        !shows(&stored_screen, "One moment"),
        "{:?}",
        stored_screen.shown()
    );
}

/// Two stored disks: the first warns over `warn`, the second has no warning.
fn two_disks(warn: &str) -> String {
    format!(
        "{}[[macros]]\nid = \"info\"\nlabel = \"Disk\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\nshows = \"disk\"\nwarn_over = {warn}\n\n[[macros]]\nid = \"info2\"\nlabel = \"Other disk\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\nshows = \"disk\"\n\n",
        DECK.iter()
            .map(|(id, group)| format!(
                "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n"
            ))
            .collect::<String>()
    )
}

/// Each tile's warning row is its own: the number of the tile before does not come to the next one.
#[test]
fn each_tile_keeps_its_own_warning_row() {
    let mut screen = Screen::with_text(&two_disks("75"));
    screen.click_on("Disk");
    screen.settle();
    assert!(shows(&screen, "75"), "{:?}", screen.shown());
    screen.click_on("Other disk");
    screen.settle();
    assert!(
        !shows(&screen, "75"),
        "the other tile shows 75: {:?}",
        screen.shown()
    );
    assert!(shows(&screen, "90"), "{:?}", screen.shown());
}

/// The switch of a stored tile stores its warning at once, and switching it off takes it out.
#[test]
fn the_warning_switch_of_a_stored_tile_is_stored_at_once() {
    let mut screen = Screen::with_text(&two_disks("75"));
    screen.click_on("Other disk");
    screen.settle();
    assert!(
        !file(&screen).contains("warn_over = 90"),
        "{}",
        file(&screen)
    );
    screen.click_named("Warn me when it is over", egui::Role::Switch);
    screen.settle();
    assert!(
        file(&screen).contains("warn_over = 90"),
        "{}",
        file(&screen)
    );
    screen.click_named("Warn me when it is over", egui::Role::Switch);
    screen.settle();
    assert!(
        !file(&screen).contains("warn_over = 90"),
        "{}",
        file(&screen)
    );
}

/// A number out of range is said under the row, and the switch does not pretend to be on.
#[test]
fn a_number_out_of_range_is_said_and_the_switch_stays_off() {
    let mut screen = Screen::with_text(&two_disks("75"));
    screen.click_on("Other disk");
    screen.settle();
    screen.click_named("Warn me when it is over", egui::Role::Switch);
    screen.settle();
    screen.click_on("90");
    screen.settle();
    screen.press(Key::End);
    screen.type_text("0");
    screen.settle();
    assert!(
        shows(&screen, "Write a number from 1 to 100."),
        "{:?}",
        screen.shown()
    );
    // Only the first tile's own warning is in the file: this one stores none, and no 900.
    assert_eq!(
        file(&screen).matches("warn_over").count(),
        1,
        "{}",
        file(&screen)
    );
    assert!(!file(&screen).contains("900"), "{}", file(&screen));
}

/// From "New button" to the page of the info tile, by the keyboard alone: N, the search for
/// "show something", and Enter takes it.
fn keyboard_to_the_page(screen: &mut Screen) {
    screen.press(Key::N);
    screen.settle();
    screen.type_text("show something");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(screen, PAGE), "{:?}", screen.shown());
}

/// A disk made by the keyboard alone: its card, then "Add to my deck" twice (the page, then the name).
#[test]
fn a_disk_is_made_by_the_keyboard_alone() {
    let mut screen = Screen::with(DECK);
    keyboard_to_the_page(&mut screen);
    screen.tab_to_within("way-info-card-Disk", 60);
    screen.press(Key::Enter);
    screen.settle();
    let chosen = screen.view.way.as_ref().and_then(|way| way.info.shows);
    assert_eq!(chosen, Some(deck_host::macros::info::Shows::Disk));
    screen.tab_to_within("way-add", 80);
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "This is your tile"), "{:?}", screen.shown());
    screen.tab_to_within("way-add", 80);
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.view.way.is_none(), "the way closes once it is added");
    assert!(
        file(&screen).contains("shows = \"disk\""),
        "{}",
        file(&screen)
    );
}

/// A city by the keyboard alone: its card, the city field typed in, the city chosen with Enter.
#[test]
fn a_city_is_found_by_typing_and_chosen_with_the_keyboard() {
    let mut screen = Screen::with(DECK);
    keyboard_to_the_page(&mut screen);
    screen.tab_to_within("way-info-card-Time in a city", 60);
    screen.press(Key::Enter);
    screen.settle();
    screen.tab_to_within("way-info-city", 60);
    screen.type_text("tok");
    screen.settle();
    screen.tab_to_within("way-info-city-row-Asia/Tokyo", 60);
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "Chosen: Tokyo"), "{:?}", screen.shown());
    screen.tab_to_within("way-add", 80);
    screen.press(Key::Enter);
    screen.settle();
    screen.tab_to_within("way-add", 80);
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        file(&screen).contains("zone = \"Asia/Tokyo\""),
        "{}",
        file(&screen)
    );
}

/// Each of the eight cards once by mouse: its answers filled in, added, and the file has its kind.
#[test]
fn each_of_the_eight_cards_is_made_by_the_mouse_and_stored() {
    use deck_host::macros::info::Shows;
    for card in info_page::CARDS.iter() {
        offering();
        let mut screen = Screen::with(DECK);
        screen.press(Key::N);
        screen.settle();
        screen.click_on("Control this PC");
        screen.settle();
        scroll_down(&mut screen);
        screen.click_on("Show something");
        screen.settle();
        screen.click_named(
            &format!("{}, {}", card.title, card.line),
            egui::Role::Button,
        );
        screen.settle();
        {
            let way = screen.view.way.as_mut().expect("the way is open");
            match card.shows {
                Shows::Days => {
                    way.info.day = "8".into();
                    way.info.month = Some(1);
                    way.info.year = "2027".into();
                }
                Shows::City => way.info_city.query = "tok".into(),
                Shows::Script => way.script = "echo 1".into(),
                _ => {}
            }
        }
        screen.settle();
        if card.shows == Shows::City {
            screen.click_on("Tokyo");
            screen.settle();
        }
        screen.click_on("Add to my deck");
        screen.settle();
        assert!(
            shows(&screen, "This is your tile"),
            "{}: {:?}",
            card.title,
            screen.shown()
        );
        screen.click_on("Add to my deck");
        screen.settle();
        let text = file(&screen);
        assert!(
            text.contains(&format!("shows = \"{}\"", card.shows.as_str())),
            "{}: {}",
            card.title,
            text
        );
    }
}

/// A warning changed through Change is the one the file keeps: the column's row does not write the old one back.
#[test]
fn a_warning_changed_through_change_stays_changed() {
    let mut screen = Screen::with_text(&two_disks("90"));
    screen.click_on("Disk");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    screen.view.way.as_mut().expect("the way is open").info.warn = "75".into();
    screen.settle();
    screen.click_on("Done");
    screen.settle();
    for _ in 0..5 {
        screen.settle();
    }
    let text = file(&screen);
    assert!(text.contains("warn_over = 75"), "{text}");
    assert!(!text.contains("warn_over = 90"), "{text}");
}

/// Changed, then another tile chosen and back: the file keeps the new warning, and the other tile writes nothing.
#[test]
fn a_changed_warning_survives_another_tile_and_back() {
    let mut screen = Screen::with_text(&two_disks("90"));
    screen.click_on("Disk");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    screen.view.way.as_mut().expect("the way is open").info.warn = "60".into();
    screen.settle();
    screen.click_on("Done");
    screen.settle();
    screen.click_on("Other disk");
    screen.settle();
    screen.click_on("Disk");
    for _ in 0..5 {
        screen.settle();
    }
    let text = file(&screen);
    assert!(text.contains("warn_over = 60"), "{text}");
    assert_eq!(text.matches("warn_over").count(), 1, "{text}");
}

/// On the last page a script not tried yet says "Not tried yet": there is no "Try it" there.
#[test]
fn a_script_on_the_last_page_says_not_tried_yet() {
    let mut screen = page_with("Your own script");
    screen.view.way.as_mut().expect("the way is open").script = "echo 1".into();
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(shows(&screen, "Not tried yet"), "{:?}", screen.shown());
    assert!(!shows(&screen, "Press Try it"), "{:?}", screen.shown());
}

/// Esc with the list of disks open closes the list and keeps the page; the next Esc goes back.
#[test]
fn esc_closes_an_open_list_before_it_goes_back() {
    info_page::answer_for_this_test(
        None,
        disks(&[("/", "512 GB, /"), ("/data", "2000 GB, /data")]),
    );
    let mut screen = page_with("Disk");
    screen.click_on("512 GB, /");
    screen.settle();
    assert!(shows(&screen, "2000 GB, /data"), "{:?}", screen.shown());
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        !shows(&screen, "2000 GB, /data"),
        "the list is still open: {:?}",
        screen.shown()
    );
    assert!(
        shows(&screen, PAGE),
        "Esc went back a page: {:?}",
        screen.shown()
    );
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        !shows(&screen, PAGE),
        "the next Esc goes back: {:?}",
        screen.shown()
    );
}

/// The sentence of the left column stands inside the sheet and is centred under the tile.
#[test]
fn the_sentence_stands_inside_the_sheet_and_centred_under_the_tile() {
    let screen = page_with("Disk");
    let tile = screen
        .words
        .iter()
        .find(|(words, _)| words == "Disk")
        .map(|(_, rect)| *rect)
        .expect("the tile's name");
    let sentence = "It shows how full your disk is. It warns you when it is over 90%.";
    let (_, rect) = screen
        .words
        .iter()
        .find(|(words, _)| words == sentence)
        .expect("the sentence");
    assert!(
        rect.left() >= 240.0,
        "the sentence stands outside the sheet: {rect:?}"
    );
    // The tile is 178 wide and its name stands 14 in from its left edge.
    let tile_centre = tile.left() - 14.0 + 89.0;
    let centre_gap = (rect.center().x - tile_centre).abs();
    assert!(
        centre_gap < 4.0,
        "the sentence is not centred under the tile: {centre_gap} {rect:?} {tile:?}"
    );
}

/// Every card of the page keeps its name and its line inside it, at 1200 by 760 and at 1000 by 640.
#[test]
fn every_card_keeps_its_words_inside_it_at_both_sizes() {
    for size in [(1200.0, 760.0), (1000.0, 640.0)] {
        offering();
        let mut screen = Screen::with(DECK);
        screen.size = eframe::egui::vec2(size.0, size.1);
        screen.press(Key::N);
        screen.settle();
        screen.type_text("show something");
        screen.press(Key::Enter);
        screen.settle();
        for card in info_page::CARDS.iter() {
            let name = format!("{}, {}", card.title, card.line);
            let cell = screen
                .boxes
                .iter()
                .find(|(label, role, _)| *label == name && *role == eframe::egui::Role::Button)
                .map(|(_, _, at)| *at)
                .unwrap_or_else(|| panic!("{name} is not a card at {size:?}"));
            for words in [card.title, card.line] {
                let near = screen
                    .words
                    .iter()
                    .filter(|(text, at)| text == words && cell.expand(60.0).contains(at.center()));
                let inside = near.clone().any(|(_, at)| cell.contains_rect(*at));
                assert!(
                    near.clone().count() > 0 && inside,
                    "{words:?} of {name:?} is not inside its card at {size:?}: cell {cell:?}, words {:?}",
                    near.map(|(_, at)| *at).collect::<Vec<_>>()
                );
            }
        }
    }
}

/// The warning row says what it is: its words are painted, and its switch has them as its name.
#[test]
fn the_warning_row_says_what_it_is() {
    let screen = page_with("Disk");
    assert!(
        shows(&screen, "Warn me when it is over"),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen
            .names
            .iter()
            .any(|(name, role)| name == "Warn me when it is over"
                && *role == eframe::egui::Role::Switch),
        "{:?}",
        screen.names
    );
}

/// The deck shows an info tile without a picture: its name at the top, its value under it, a red lamp
/// only when the value needs a look, and at every size of a tile the same.
#[test]
fn an_info_tile_on_the_deck_has_no_picture_and_the_name_above_the_value() {
    let text = "[[macros]]\nid = \"disk\"\nlabel = \"Disk\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\nshows = \"disk\"\nwarn_over = 90\n\n[[macros]]\nid = \"other\"\nlabel = \"Other\"\ngroup = \"One\"\ncommand = \"prog\"\n\n";
    let screen = Screen::with_text(text);
    let tile = screen
        .boxes
        .iter()
        .find(|(name, role, _)| name == "Disk" && *role == eframe::egui::Role::Button)
        .map(|(_, _, at)| *at)
        .expect("the info tile on the deck");
    let inside: Vec<&(String, eframe::egui::Rect)> = screen
        .words
        .iter()
        .filter(|(_, at)| tile.contains_rect(*at))
        .collect();
    let picture = inside.iter().any(|(words, _)| {
        words.chars().count() == 1
            && words
                .chars()
                .all(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
    });
    assert!(!picture, "an info tile has a picture: {inside:?}");
    let name = inside
        .iter()
        .find(|(words, _)| words == "Disk")
        .map(|(_, at)| *at)
        .expect("the name");
    let value = inside
        .iter()
        .find(|(words, _)| words == "No value yet")
        .map(|(_, at)| *at)
        .expect("the value says No value yet");
    assert!(
        name.top() < value.top(),
        "the name is not above the value: {name:?} {value:?}"
    );
    assert!(
        tile.contains_rect(name) && tile.contains_rect(value),
        "{tile:?} {name:?} {value:?}"
    );
}

/// In a change, the info tile's button says "Done" (it stores and closes), not "Add to my deck".
#[test]
fn a_change_of_an_info_tile_says_done() {
    let mut screen = Screen::with_text(&two_disks("90"));
    screen.click_on("Disk");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    assert!(shows(&screen, "Done"), "{:?}", screen.shown());
    assert!(!shows(&screen, "Add to my deck"), "{:?}", screen.shown());
}

/// A press beside the list of disks closes it, and opening it again shows it over the page: its entry
/// can be picked.
#[test]
fn the_disk_list_opens_again_after_a_press_beside_it() {
    info_page::answer_for_this_test(
        None,
        disks(&[("/", "512 GB, /"), ("/data", "2000 GB, /data")]),
    );
    let mut screen = page_with("Disk");
    screen.click_on("512 GB, /");
    screen.settle();
    click_in_one_frame(&mut screen, eframe::egui::pos2(1000.0, 250.0));
    screen.settle();
    assert!(!shows(&screen, "2000 GB, /data"), "{:?}", screen.shown());
    screen.click_on("512 GB, /");
    screen.settle();
    assert!(
        shows(&screen, "2000 GB, /data"),
        "the list did not open: {:?}",
        screen.shown()
    );
    let entry = screen.at("2000 GB, /data");
    click_in_one_frame(&mut screen, entry);
    screen.settle();
    let way = screen.view.way.as_ref().expect("the way is open");
    assert_eq!(
        way.info.disk.as_deref(),
        Some("/data"),
        "the entry was not picked"
    );
}

/// The same for the month of "Days until": closed by a press beside it, opened again, and a month picked.
#[test]
fn the_month_list_opens_again_after_a_press_beside_it() {
    let mut screen = page_with("Days until");
    screen.click_on("Month");
    screen.settle();
    click_in_one_frame(&mut screen, eframe::egui::pos2(1000.0, 250.0));
    screen.settle();
    assert!(!shows(&screen, "March"), "{:?}", screen.shown());
    screen.click_on("Month");
    screen.settle();
    assert!(
        shows(&screen, "March"),
        "the month list did not open: {:?}",
        screen.shown()
    );
    let entry = screen.at("March");
    click_in_one_frame(&mut screen, entry);
    screen.settle();
    let way = screen.view.way.as_ref().expect("the way is open");
    assert_eq!(way.info.month, Some(3), "the month was not picked");
}

/// A press and release in one frame, as a fast mouse sends them.
fn click_in_one_frame(screen: &mut Screen, at: eframe::egui::Pos2) {
    use eframe::egui::{Event, Modifiers, PointerButton};
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    screen.frame(vec![Event::PointerMoved(at), press(true), press(false)]);
}

/// The same for the kind of a script on the info page: closed by a press beside it, it opens again.
#[test]
fn the_kind_list_of_a_script_opens_again_after_a_press_beside_it() {
    let mut screen = page_with("Your own script");
    screen.view.way.as_mut().expect("the way is open").script = "echo 1".into();
    screen.settle();
    screen.click_on("Looks like Shell");
    screen.settle();
    assert!(shows(&screen, "Python"), "{:?}", screen.shown());
    click_in_one_frame(&mut screen, eframe::egui::pos2(1000.0, 250.0));
    screen.settle();
    assert!(!shows(&screen, "Python"), "{:?}", screen.shown());
    screen.click_on("Looks like Shell");
    screen.settle();
    assert!(
        shows(&screen, "Python"),
        "the kind list did not open again: {:?}",
        screen.shown()
    );
}

/// At 1000 by 640 a chosen card brings its own fields into view: the warning of a disk is on the page
/// without scrolling by hand. Opening a change starts at the top.
#[test]
fn a_chosen_card_brings_its_fields_into_view_and_a_change_starts_at_the_top() {
    info_page::answer_for_this_test(
        None,
        disks(&[("/", "512 GB, /"), ("/data", "2000 GB, /data")]),
    );
    let mut screen = Screen::with(DECK);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("show something");
    screen.press(Key::Enter);
    screen.settle();
    let heading = screen.at("Ready-made, or your own");
    assert!(
        heading.y < 260.0,
        "the page does not start at the top: {heading:?}"
    );
    screen.click_on("Disk");
    screen.settle();
    let switch = screen
        .boxes
        .iter()
        .find(|(name, role, _)| {
            name == "Warn me when it is over" && *role == eframe::egui::Role::Switch
        })
        .map(|(_, _, at)| *at)
        .expect("the warning switch");
    let back = screen
        .boxes
        .iter()
        .find(|(name, role, _)| name == "Back" && *role == eframe::egui::Role::Button)
        .map(|(_, _, at)| *at)
        .expect("the Back button");
    assert!(
        switch.bottom() <= back.top() - 8.0,
        "the warning is below the edge: {switch:?} against the foot at {back:?}"
    );

    let mut stored = Screen::with_text(&two_disks("90"));
    stored.size = eframe::egui::vec2(1000.0, 640.0);
    stored.click_on("Disk");
    stored.settle();
    stored.click_on("Change");
    stored.settle();
    let heading = stored.at("Ready-made, or your own");
    assert!(
        heading.y < 260.0,
        "a change does not start at the top: {heading:?}"
    );
}

/// A 1x1 info tile too narrow for "No value yet" shows a dash for the missing value, not a cut word.
#[test]
fn a_missing_value_that_does_not_fit_shows_a_dash() {
    let text = "[[macros]]\nid = \"disk\"\nlabel = \"Disk\"\ngroup = \"One\"\nkind = \"info\"\n[macros.info]\nshows = \"disk\"\nwarn_over = 90\n\n[[macros]]\nid = \"other\"\nlabel = \"Other\"\ngroup = \"One\"\ncommand = \"prog\"\n\n";
    let mut screen = Screen::with_text(text);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    let tile = screen
        .boxes
        .iter()
        .find(|(name, role, _)| name == "Disk" && *role == eframe::egui::Role::Button)
        .map(|(_, _, at)| *at)
        .expect("the info tile on the deck");
    let words: Vec<String> = screen
        .words
        .iter()
        .filter(|(_, at)| tile.contains_rect(*at))
        .map(|(words, _)| words.clone())
        .collect();
    assert!(
        !words.iter().any(|w| w.starts_with("No valu")),
        "a cut word: {words:?}"
    );
    assert!(
        words.iter().any(|w| w == "–"),
        "no dash for the missing value: {words:?}"
    );
}

/// Before a card is chosen nothing is asked for, so the tile's value stays empty; after a choice the
/// value's place says "One moment" until it is read.
#[test]
fn the_tile_shows_no_value_before_a_card_is_chosen() {
    offering();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("show something");
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        !shows(&screen, "One moment"),
        "a value is waited for before a choice: {:?}",
        screen.shown()
    );
    screen.click_on("Disk");
    screen.settle();
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
}
