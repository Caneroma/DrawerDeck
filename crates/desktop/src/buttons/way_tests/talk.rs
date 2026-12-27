//! The hold-to-talk tile on the way: "Hold to talk" in "Sound and mic" after "Mute the sound", found by its words,
//! its page "What should holding the button do?" with the two switches and "Add to my deck", "Only in one program"
//! asking for a program, the tile stored as `kind = "talk"`, and a stored talk tile changed in its column.

use super::*;
use crate::buttons::way::reach::{Reach, answer_for_this_test};
use deck_host::levels::Offers;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One")];

fn mic_offered() {
    answer_for_this_test(Reach {
        keys: true,
        mic: true,
        levels: Offers::default(),
    });
}

fn shows(screen: &Screen, text: &str) -> bool {
    screen.find(text).is_some()
}

/// A way of new buttons, with "Hold to talk" found by typing its words and taken.
fn talk_page() -> Screen {
    mic_offered();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("cough");
    screen.settle();
    screen.click_on("Hold to talk");
    screen.settle();
    screen
}

/// A stored talk tile, muted while held or not, in a deck of two.
fn stored(while_held: &str) -> String {
    format!(
        "{}[[macros]]\nid = \"talk\"\nlabel = \"Hold to talk\"\ngroup = \"One\"\nkind = \"talk\"\n{while_held}\n",
        DECK.iter()
            .map(|(id, group)| format!(
                "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n"
            ))
            .collect::<String>()
    )
}

/// The talk tile's words are found by typing, and its page asks what holding does, with the two switches.
#[test]
fn hold_to_talk_is_found_by_typing_and_its_page_asks_what_holding_does() {
    let screen = talk_page();
    assert!(
        shows(&screen, "What should holding the button do?"),
        "{:?}",
        screen.shown()
    );
    assert!(
        shows(
            &screen,
            "Hold it to talk. Let go, and the mic closes at once."
        ),
        "{:?}",
        screen.shown()
    );
    for word in [
        "While I hold it",
        "My mic is open",
        "My mic is muted",
        "Where it works",
        "Everywhere",
        "Only in one program",
        "Add to my deck",
    ] {
        assert!(
            shows(&screen, word),
            "{word} is not shown: {:?}",
            screen.shown()
        );
    }
    for gone in [
        "Picture",
        "Color",
        "Size",
        "Try it",
        "Ask me first",
        "If you want",
    ] {
        assert!(
            !shows(&screen, gone),
            "{gone} is shown: {:?}",
            screen.shown()
        );
    }
}

/// "Add to my deck" on the open mic makes `kind = "talk"`, with no `while_held` (the mic is open while held).
#[test]
fn adding_the_open_talk_tile_stores_a_talk_tile_that_opens_the_mic() {
    let mut screen = talk_page();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"talk\""), "{text}");
    assert!(!text.contains("while_held"), "{text}");
}

/// Muting while held, everywhere: `while_held = "muted"`, and the tile is named by the way.
#[test]
fn a_talk_tile_that_mutes_everywhere_is_stored_as_muted_while_held() {
    let mut screen = talk_page();
    screen.click_on("My mic is muted");
    screen.settle();
    assert!(
        shows(&screen, "Hold it to mute. Let go, and the mic opens again."),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"talk\""), "{text}");
    assert!(text.contains("while_held = \"muted\""), "{text}");
}

/// "Only in one program" asks for the program first; the program is then stored with the tile as `of`.
#[test]
fn a_talk_tile_muted_in_one_program_asks_for_the_program_and_stores_it() {
    let mut screen = talk_page();
    screen.click_on("My mic is muted");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    assert!(
        matches!(
            screen.view.way.as_ref().map(|way| way.page().clone()),
            Some(crate::buttons::way::Page::ProgramOf(_))
        ),
        "the program is asked for: {:?}",
        screen.shown()
    );
    screen.click_on("Calculator");
    screen.settle();
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"talk\""), "{text}");
    assert!(text.contains("while_held = \"muted\""), "{text}");
    assert!(text.contains("[macros.of]"), "{text}");
}

/// Until a program is chosen, "Add to my deck" does nothing and the page says so.
#[test]
fn one_program_without_a_program_cannot_be_added_yet() {
    let mut screen = talk_page();
    screen.click_on("My mic is muted");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    screen.click_on("Back");
    screen.settle();
    assert!(
        shows(&screen, "Choose a program first."),
        "{:?}",
        screen.shown()
    );
    let before = file(&screen);
    screen.click_on("Add to my deck");
    screen.settle();
    assert_eq!(file(&screen), before, "nothing is added without a program");
}

/// A stored talk tile: its column says what it does, has the two rows, and a change is stored at once.
#[test]
fn a_stored_talk_tile_changes_in_its_column_and_is_stored_at_once() {
    mic_offered();
    let mut screen = Screen::with_text(&stored(""));
    screen.click_on("Hold to talk");
    screen.settle();
    assert!(
        said(
            &screen,
            "While you hold it, your mic is open in every program."
        ),
        "{:?}",
        screen.shown()
    );
    screen.click_on("My mic is muted");
    screen.settle();
    // "Saved" shows for a moment after the write; the harness runs on past that, so the write is what is checked.
    assert!(
        screen.view.edit.saved_at.is_some(),
        "Saved shows after a write"
    );
    let text = file(&screen);
    assert!(text.contains("while_held = \"muted\""), "{text}");
    assert!(text.contains("kind = \"talk\""), "{text}");
}

/// A stored talk tile in one program: the column says so, and "Change" asks the program again.
#[test]
fn a_stored_talk_tile_in_one_program_says_so_in_its_column() {
    mic_offered();
    let text = stored("while_held = \"muted\"\n[macros.of]\ncommand = \"calc\"\nargs = []\n");
    let mut screen = Screen::with_text(&text);
    screen.click_on("Hold to talk");
    screen.settle();
    assert!(
        said(&screen, "your mic is muted only in Calculator"),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
    for gone in ["Try it", "Picture", "Color", "Ask me first", "If you want"] {
        assert!(
            !shows(&screen, gone),
            "{gone} is shown: {:?}",
            screen.shown()
        );
    }
}

/// A talk tile written before it had a choice of its own (no `while_held`) opens as one that opens the mic.
#[test]
fn an_older_talk_tile_opens_as_one_that_opens_the_mic() {
    mic_offered();
    let mut screen = Screen::with_text(&stored(""));
    screen.click_on("Hold to talk");
    screen.settle();
    assert!(
        said(&screen, "your mic is open in every program"),
        "{:?}",
        screen.shown()
    );
}

/// Said with the spaces taken out, as the sentence is drawn in pieces.
fn said(screen: &Screen, words: &str) -> bool {
    let joined: String = screen.shown().concat();
    let spaceless = |text: &str| text.split_whitespace().collect::<String>();
    spaceless(&joined).contains(&spaceless(words))
}

/// The keyboard alone makes a muting tile: N, "cough", Enter takes it, Tab and Enter on "My mic is muted",
/// then Tab to "Add to my deck" and Enter.
#[test]
fn a_muting_tile_is_made_with_the_keyboard_alone() {
    mic_offered();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("cough");
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "What should holding the button do?"),
        "{:?}",
        screen.shown()
    );
    let muted = eframe::egui::Id::NULL
        .with(("way-talk", "talk-while"))
        .with(1usize);
    for _ in 0..12 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(muted) {
            break;
        }
        screen.press(Key::Tab);
    }
    assert_eq!(
        screen.ctx.memory(|memory| memory.focused()),
        Some(muted),
        "{:?}",
        screen.shown()
    );
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "Hold it to mute. Let go, and the mic opens again."),
        "{:?}",
        screen.shown()
    );
    screen.tab_to_within("way-add", 14);
    screen.press(Key::Enter);
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"talk\""), "{text}");
    assert!(text.contains("while_held = \"muted\""), "{text}");
}

/// Where this PC cannot hold one program's mic, the page has no "Where it works": the tile is everywhere.
#[test]
fn where_this_pc_has_no_one_program_mic_the_page_has_no_where_it_works() {
    answer_for_this_test(Reach {
        keys: true,
        mic: false,
        levels: Offers::default(),
    });
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("cough");
    screen.settle();
    screen.click_on("Hold to talk");
    screen.settle();
    assert!(shows(&screen, "My mic is muted"), "{:?}", screen.shown());
    assert!(!shows(&screen, "Where it works"), "{:?}", screen.shown());
    assert!(
        !shows(&screen, "Only in one program"),
        "{:?}",
        screen.shown()
    );
}

/// A name of 80 characters, which a program's name may be: it is cut with "…" where its row has no room.
const _: () = assert!(LONG.len() == 80);
const LONG: &str =
    "A program with a name that is far too long to fit in one row of the page at all.";

/// "Only in one program", then Back without a choice: the row says "No program yet" and offers "Choose", by mouse.
#[test]
fn one_program_then_back_without_a_choice_offers_choose_by_mouse() {
    let mut screen = talk_page();
    screen.click_on("Only in one program");
    screen.settle();
    assert!(
        matches!(
            screen.view.way.as_ref().map(|way| way.page().clone()),
            Some(crate::buttons::way::Page::ProgramOf(_))
        ),
        "the program is asked for: {:?}",
        screen.shown()
    );
    screen.click_on("Back");
    screen.settle();
    assert!(shows(&screen, "No program yet"), "{:?}", screen.shown());
    assert!(shows(&screen, "Choose"), "{:?}", screen.shown());
    screen.click_on("Choose");
    screen.settle();
    assert!(
        matches!(
            screen.view.way.as_ref().map(|way| way.page().clone()),
            Some(crate::buttons::way::Page::ProgramOf(_))
        ),
        "Choose asks for the program: {:?}",
        screen.shown()
    );
    screen.click_on("Calculator");
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("[macros.of]"), "{text}");
    assert!(text.contains("kind = \"talk\""), "{text}");
}

/// The same by the keyboard alone: Tab to "Only in one program" and Enter, Tab to Back and Enter, Tab to "Choose"
/// and Enter, type the program and Enter, then Tab to "Add to my deck" and Enter.
#[test]
fn one_program_then_back_without_a_choice_offers_choose_by_keyboard() {
    mic_offered();
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.type_text("cough");
    screen.press(Key::Enter);
    screen.settle();
    let side = eframe::egui::Id::NULL
        .with(("way-talk", "talk-where"))
        .with(1usize);
    tab_to_id(&mut screen, side);
    screen.press(Key::Enter);
    screen.settle();
    screen.tab_to_within("way-back", 40);
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "No program yet"), "{:?}", screen.shown());
    let choose = eframe::egui::Id::NULL.with(("way-talk", "talk-change"));
    tab_to_id(&mut screen, choose);
    screen.press(Key::Enter);
    screen.settle();
    screen.type_text("calc");
    screen.press(Key::Enter);
    screen.settle();
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
    screen.tab_to_within("way-add", 40);
    screen.press(Key::Enter);
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("[macros.of]"), "{text}");
}

fn tab_to_id(screen: &mut Screen, target: eframe::egui::Id) {
    for _ in 0..60 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(target) {
            return;
        }
        screen.press(Key::Tab);
    }
    panic!("not reached: {:?}", screen.shown());
}

/// A program's name too long for its row is cut with "…" on the page, and the row keeps "Change".
#[test]
fn a_long_program_name_is_cut_on_the_page() {
    let mut screen = talk_page();
    screen.click_on("My mic is muted");
    screen.settle();
    if let Some(way) = screen.view.way.as_mut()
        && let Some(made) = way.made.as_mut()
    {
        made.form.of = Some(deck_host::macros::KeysTo {
            command: format!("/usr/bin/{LONG}"),
            args: Vec::new(),
        });
    }
    screen.settle();
    assert!(
        screen.shown().iter().any(|word| word.ends_with('…')),
        "{:?}",
        screen.shown()
    );
    assert!(!screen.shown().contains(&LONG), "{:?}", screen.shown());
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
}

/// The same in the column of a stored tile.
#[test]
fn a_long_program_name_is_cut_in_the_column() {
    mic_offered();
    let text = stored(&format!(
        "while_held = \"muted\"\n[macros.of]\ncommand = \"/usr/bin/{LONG}\"\nargs = []\n"
    ))
    .replace("label = \"Hold to talk\"", "label = \"Hold to mute\"");
    let mut screen = Screen::with_text(&text);
    screen.click_on("Hold to mute");
    screen.settle();
    assert!(
        screen.shown().iter().any(|word| word.ends_with('…')),
        "{:?}",
        screen.shown()
    );
    assert!(!screen.shown().contains(&LONG), "{:?}", screen.shown());
    assert!(shows(&screen, "Change"), "{:?}", screen.shown());
}

/// A stored tile in a deck of two decks: the column has "Move to ..." and Delete; and neither the column nor the way's
/// page shows a name, a picture, a colour, a size, "Ask me first" or "Try it".
#[test]
fn a_stored_talk_tile_has_move_and_delete_and_no_look_of_its_own() {
    mic_offered();
    let text = format!(
        "[[macros]]\nid = \"aa\"\nlabel = \"aa\"\ngroup = \"One\"\ncommand = \"prog\"\n\n[[macros]]\nid = \"bb\"\nlabel = \"bb\"\ngroup = \"Two\"\ncommand = \"prog\"\n\n{}",
        "[[macros]]\nid = \"talk\"\nlabel = \"Hold to talk\"\ngroup = \"One\"\nkind = \"talk\"\n"
    );
    let mut screen = Screen::with_text(&text);
    screen.click_on("Hold to talk");
    screen.settle();
    assert!(shows(&screen, "Move to ..."), "{:?}", screen.shown());
    assert!(shows(&screen, "Delete"), "{:?}", screen.shown());
    for gone in [
        "Picture",
        "Color",
        "Size",
        "Try it",
        "Ask me first",
        "Name",
        "If you want",
    ] {
        assert!(
            !shows(&screen, gone),
            "{gone} is shown: {:?}",
            screen.shown()
        );
    }
}

/// The picture a tile shows, as the glyph the window draws for it.
fn glyph(name: &str) -> char {
    crate::look::icons::glyph(name).expect("a picture of the library")
}

/// A stored talk tile with `extra` lines (its look as the file holds it, and the mute setting).
fn stored_talk(extra: &str) -> String {
    format!(
        "{}[[macros]]\nid = \"talk\"\nlabel = \"Hold to talk\"\ngroup = \"One\"\nkind = \"talk\"\n{extra}\n",
        DECK.iter()
            .map(|(id, group)| format!(
                "[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\ngroup = \"{group}\"\ncommand = \"prog\"\n\n"
            ))
            .collect::<String>()
    )
}

/// The way's tile of an open talk tile is slate with the mic crossed out, as the drawing has it.
#[test]
fn the_way_tile_of_an_open_talk_tile_is_slate_with_the_mic_crossed_out() {
    let screen = talk_page();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("the tile is made");
    assert_eq!(made.form.icon, ":microphone-slash");
    assert_eq!(
        made.form.colour,
        crate::buttons::choices::info(crate::buttons::choices::Choice::Talk).colour
    );
}

/// Muting while held makes the tile green with the mic, and the file holds that look.
#[test]
fn the_way_tile_of_a_muting_talk_tile_is_green_with_the_mic() {
    let mut screen = talk_page();
    screen.click_on("My mic is muted");
    screen.settle();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.clone())
        .expect("the tile is made");
    assert_eq!(made.form.icon, ":microphone");
    assert_eq!(made.form.colour, "#4FD69A");
    assert_eq!(made.form.label, "Hold to mute");
}

/// The file holds the look of each choice: slate with the crossed mic for an open tile, green with the
/// mic for a muting one.
#[test]
fn the_file_holds_the_look_of_each_talk_choice() {
    let mut open = talk_page();
    open.click_on("Add to my deck");
    open.settle();
    let text = file(&open);
    assert!(text.contains("icon = \":microphone-slash\""), "{text}");
    assert!(text.contains("color = \"#D5DDEE\""), "{text}");

    let mut muting = talk_page();
    muting.click_on("My mic is muted");
    muting.settle();
    muting.click_on("Add to my deck");
    muting.settle();
    let text = file(&muting);
    assert!(text.contains("icon = \":microphone\""), "{text}");
    assert!(text.contains("color = \"#4FD69A\""), "{text}");
}

/// The chosen talk tile on the deck and the same tile at rest draw the look of its choice, whatever the
/// file holds: an open tile slate with the crossed mic, a muting one green with the mic. A tile stored
/// with the green look of earlier is drawn slate while it is open.
#[test]
fn the_deck_draws_the_look_of_the_talk_choice_chosen_or_not() {
    for (extra, picture) in [
        ("", "microphone-slash"),
        (
            "icon = \":microphone\"\ncolor = \"#4FD69A\"",
            "microphone-slash",
        ),
        (
            "while_held = \"muted\"\nicon = \":microphone\"\ncolor = \"#4FD69A\"",
            "microphone",
        ),
    ] {
        let mut screen = Screen::with_text(&stored_talk(extra));
        let tile = |screen: &Screen| {
            screen
                .boxes
                .iter()
                .find(|(name, role, _)| {
                    name == "Hold to talk" && *role == eframe::egui::Role::Button
                })
                .map(|(_, _, at)| *at)
                .expect("the talk tile")
        };
        let inside = |screen: &Screen| -> Vec<String> {
            let at = tile(screen);
            screen
                .words
                .iter()
                .filter(|(_, rect)| at.contains_rect(*rect))
                .map(|(words, _)| words.clone())
                .collect()
        };
        let want = glyph(picture).to_string();
        assert!(
            inside(&screen).contains(&want),
            "at rest, {extra:?}: {:?}",
            inside(&screen)
        );
        screen.click_on("Hold to talk");
        screen.settle();
        assert!(
            inside(&screen).contains(&want),
            "chosen, {extra:?}: {:?}",
            inside(&screen)
        );
    }
}
