//! The note "Experimental. It may not work in all programs." on every way of a
//! button for one program: the keys page under its switch, the program page under
//! its title, the mic under its switch, a keys button and a volume of one program
//! on the last page and in the column, and the typing that finds them. A button
//! that works everywhere has none, and the note covers nothing at 1200 x 760 and
//! at 1000 x 640.

use super::*;
use crate::buttons::way::parts::EXPERIMENTAL;
use crate::buttons::way::reach::{self, Reach};
use deck_host::levels::Offers;
use eframe::egui::Rect;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two"), ("yy", "Three")];
const CHAT_KEYS: &str = "[[macros]]\nid = \"chat\"\nlabel = \"Mute in chat\"\ngroup = \"Buttons\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"shift\", \"m\"]\n\n[macros.to]\ncommand = \"calculator\"\n";
const CHAT_VOLUME: &str = "[[macros]]\nid = \"chat_volume\"\nlabel = \"Chat volume\"\ngroup = \"Buttons\"\nkind = \"level\"\n\n[macros.level]\nof = \"program\"\nhow = \"slider\"\ncommand = \"calculator\"\n";

/// This PC presses keys in one program, has the mic of one program, and offers a
/// volume of one program.
fn all_work() -> Reach {
    let mut levels = reach::NOT_OFFERED;
    levels.keys = true;
    levels.program = true;
    Reach {
        keys: true,
        mic: true,
        levels,
    }
}

fn start() -> Screen {
    reach::answer_for_this_test(all_work());
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen
}

fn title_shown(screen: &Screen, title: &str) -> bool {
    screen.find(title).is_some()
}

/// How many notes are drawn on the screen.
fn notes(screen: &Screen) -> usize {
    screen
        .words
        .iter()
        .filter(|(words, _)| words == EXPERIMENTAL)
        .count()
}

fn note_in_column(screen: &Screen) -> bool {
    screen
        .words
        .iter()
        .any(|(words, rect)| words == EXPERIMENTAL && rect.center().x > COLUMN)
}

/// Scrolls the sheet's page to its end, where the later options are.
fn to_the_end(screen: &mut Screen) {
    screen.move_to(pos2(700.0, 450.0));
    screen.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }]);
    screen.settle();
}

fn way_page(screen: &Screen) -> crate::buttons::way::Page {
    screen.view.way.as_ref().expect("open").page().clone()
}

/// The words the sheet draws over the note: those drawn after the sheet's title.
/// The deck behind the sheet is drawn first, so its words are not seen.
fn covered_by_the_note(screen: &Screen, title: &str) -> Vec<String> {
    let from = screen
        .words
        .iter()
        .position(|(words, _)| words == title)
        .expect("the title is shown");
    let sheet = &screen.words[from..];
    let note: Vec<Rect> = sheet
        .iter()
        .filter(|(words, _)| words == EXPERIMENTAL)
        .map(|(_, rect)| *rect)
        .collect();
    sheet
        .iter()
        .filter(|(words, rect)| words != EXPERIMENTAL && note.iter().any(|n| n.intersects(*rect)))
        .map(|(words, _)| words.clone())
        .collect()
}

#[test]
fn the_keys_page_says_it_under_both_sides_of_the_switch_and_on_the_program_page() {
    let mut screen = start();
    screen.click_on("Press keys for me");
    screen.settle();
    assert_eq!(notes(&screen), 1, "{:?}", screen.shown());
    screen.click_on("Only in one program");
    screen.settle();
    assert!(title_shown(&screen, "In which program?"));
    assert_eq!(notes(&screen), 1, "under the title: {:?}", screen.shown());
    screen.click_on("Calculator");
    screen.settle();
    assert!(matches!(
        way_page(&screen),
        crate::buttons::way::Page::Keys { only: Some(_), .. }
    ));
    assert_eq!(notes(&screen), 1, "{:?}", screen.shown());
    screen.click_on("Everywhere");
    screen.settle();
    assert_eq!(notes(&screen), 1, "{:?}", screen.shown());
}

#[test]
fn the_volume_of_one_program_says_it_under_its_title_and_on_its_last_page() {
    let mut screen = start();
    screen.click_on("Sound and mic");
    screen.settle();
    screen.click_on("Volume of one program");
    screen.settle();
    assert!(
        title_shown(&screen, "Which program?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(notes(&screen), 1, "{:?}", screen.shown());
    screen.click_last_on("Calculator");
    screen.settle();
    screen.click_on("Slider");
    screen.settle();
    assert!(
        title_shown(&screen, "This is your slider"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(notes(&screen), 1, "last page: {:?}", screen.shown());
}

#[test]
fn a_new_keys_button_for_one_program_says_it_on_its_last_page() {
    let mut screen = start();
    screen.click_on("Press keys for me");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    screen.press_with(Key::X, Modifiers::CTRL | Modifiers::ALT);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    assert_eq!(notes(&screen), 1, "{:?}", screen.shown());
}

#[test]
fn a_keys_button_with_no_program_does_not_say_it_on_its_last_page() {
    let mut screen = start();
    screen.click_on("Press keys for me");
    screen.settle();
    screen.press_with(Key::X, Modifiers::CTRL | Modifiers::ALT);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    assert_eq!(notes(&screen), 0, "{:?}", screen.shown());
}

#[test]
fn a_website_button_does_not_say_it() {
    let mut screen = start();
    screen.type_text("youtube.com");
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    assert_eq!(notes(&screen), 0, "{:?}", screen.shown());
}

#[test]
fn a_mic_of_one_program_says_it_once_under_its_switch() {
    let mut screen = start();
    screen.click_on("Sound and mic");
    screen.settle();
    screen.click_on("Mute my mic");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    assert_eq!(way_page(&screen), crate::buttons::way::Page::Last);
    to_the_end(&mut screen);
    assert_eq!(notes(&screen), 1, "once, not twice: {:?}", screen.shown());
}

#[test]
fn a_stored_keys_button_for_one_program_says_it_in_the_column() {
    let mut screen = written(CHAT_KEYS);
    screen.click_on("Mute in chat");
    screen.settle();
    assert!(note_in_column(&screen), "{:?}", screen.shown());
}

#[test]
fn a_stored_volume_of_one_program_says_it_in_the_column() {
    let mut screen = written(CHAT_VOLUME);
    screen.click_on("Chat volume");
    screen.settle();
    assert!(note_in_column(&screen), "{:?}", screen.shown());
}

#[test]
fn a_stored_button_that_works_everywhere_has_no_note_in_the_column() {
    let mut screen = Screen::with(DECK);
    screen.click_on("aa");
    screen.settle();
    assert!(!note_in_column(&screen), "{:?}", screen.shown());
}

/// The keys page with its switch, and the program page, cover no other words at
/// 1200 x 760 and at 1000 x 640; Back and the buttons at the bottom stay free.
#[test]
fn the_note_covers_nothing_at_both_sizes() {
    for size in [vec2(1200.0, 760.0), vec2(1000.0, 640.0)] {
        let mut screen = start();
        screen.size = size;
        screen.settle();
        screen.click_on("Press keys for me");
        screen.settle();
        let title = "Press the keys now";
        assert_eq!(notes(&screen), 1, "{size:?}: {:?}", screen.shown());
        assert!(
            covered_by_the_note(&screen, title).is_empty(),
            "{size:?}: {:?}",
            covered_by_the_note(&screen, title)
        );
        screen.click_on("Only in one program");
        screen.settle();
        let title = "In which program?";
        assert!(
            covered_by_the_note(&screen, title).is_empty(),
            "{size:?}: {:?}",
            covered_by_the_note(&screen, title)
        );
        assert!(screen.find("Back").is_some(), "{size:?}: Back is shown");
    }
}

/// A line of the volume of one program on the sound page carries the note too.
#[test]
fn the_sound_page_tile_of_one_program_says_it_too() {
    reach::answer_for_this_test(Reach {
        keys: true,
        mic: true,
        levels: Offers {
            program: true,
            pc: true,
            mic: true,
            ..Offers::default()
        },
    });
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Sound and mic");
    screen.settle();
    assert!(
        screen
            .find("Experimental. Game louder, voice chat quieter")
            .is_some(),
        "{:?}",
        screen.shown()
    );
}
