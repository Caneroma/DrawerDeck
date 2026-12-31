//! "Change" and "Show it once" from the column, frame by frame: the sheet opens
//! at the page of the button's kind, a choice changes the stored button at once,
//! and Esc, the X, a press beside the sheet and a Skip store nothing. Looking at
//! a button changes nothing in the file.

use super::*;
use crate::buttons::show_once::Looks;
use crate::look::icons::glyph;
use std::sync::mpsc::channel;

/// One button of each kind that the column changes, each as the file writes it.
const KINDS: [(&str, &str); 5] = [
    (
        "Sum",
        "[[macros]]\nid = \"sum\"\nlabel = \"Sum\"\ngroup = \"Buttons\"\ncommand = \"calc\"\nargs = []\n",
    ),
    (
        "Shop",
        "[[macros]]\nid = \"shop\"\nlabel = \"Shop\"\ngroup = \"Buttons\"\nkind = \"url\"\nurl = \"https://shop.example\"\n",
    ),
    (
        "Keys",
        "[[macros]]\nid = \"keys\"\nlabel = \"Keys\"\ngroup = \"Buttons\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"k\"]\n",
    ),
    (
        "Script",
        "[[macros]]\nid = \"script\"\nlabel = \"Script\"\ngroup = \"Buttons\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo hi\"\n",
    ),
    (
        "Lock",
        "[[macros]]\nid = \"lock\"\nlabel = \"Lock\"\ngroup = \"Buttons\"\nkind = \"lock\"\n",
    ),
];

/// A window tall enough for the whole column.
const TALL: f32 = 880.0;

/// A switch that is turned with its own keys, with the words it shows.
const SWITCH: &str = "[[macros]]\nid = \"lamp\"\nlabel = \"Lamp\"\ngroup = \"Buttons\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"alt\", \"d\"]\n[macros.switch]\nwhen = \"last_press\"\non = \"On\"\noff = \"Off\"\n";

/// Chooses the button `label` on the deck and presses Change in the column.
fn open_change(screen: &mut Screen, label: &str) {
    screen.click_on(label);
    screen.click_on("Change");
    screen.settle();
}

/// A mic of one program is what "Mute and open" does already: that card is marked
/// "Now", and pressing it keeps the program.
#[test]
fn a_stored_one_program_mic_is_now_on_mute_my_mic_and_keeps_its_program() {
    let toml = "[[macros]]\nid = \"mic\"\nlabel = \"Call\"\ngroup = \"Buttons\"\nkind = \"mic\"\n[macros.of]\ncommand = \"surf\"\n";
    let mut screen = written(toml);
    open_change(&mut screen, "Call");
    let now = screen.at("Now");
    let card = screen
        .boxes
        .iter()
        .find(|(name, _, at)| name.starts_with("Mute and open") && at.contains(now))
        .map(|(_, _, at)| at.center());
    assert!(card.is_some(), "{:?}", screen.boxes);
    screen.click_on("Mute and open");
    screen.settle();
    assert_eq!(
        stored(&screen, "mic").of.map(|of| of.command),
        Some("surf".to_string())
    );
}

/// Esc on the page a change opens on goes back to "What should your button do?",
/// and a second Esc closes the sheet.
fn esc_twice(screen: &mut Screen) {
    screen.press(Key::Escape);
    screen.press(Key::Escape);
    screen.settle();
}

/// The stored button `id`, as the file has it.
fn stored(screen: &Screen, id: &str) -> deck_host::macros::MacroDefinition {
    screen
        .handles
        .store
        .list()
        .into_iter()
        .find(|d| d.id == id)
        .expect("stored")
}

#[test]
fn looking_at_a_button_and_leaving_it_by_esc_the_x_or_a_press_beside_changes_nothing_for_any_kind()
{
    for (label, toml) in KINDS {
        let mut screen = written(toml);
        let before = file(&screen);
        open_change(&mut screen, label);
        assert!(screen.view.way.is_some(), "{label}: the sheet is open");
        esc_twice(&mut screen);
        assert!(
            screen.view.way.is_none(),
            "{label}: Esc goes back, and the next Esc closes"
        );
        assert_eq!(file(&screen), before, "{label}: Esc changes nothing");

        let mut screen = written(toml);
        open_change(&mut screen, label);
        let x = glyph("x").expect("a picture").to_string();
        screen.click_on(&x);
        screen.settle();
        assert!(screen.view.way.is_none(), "{label}: the X closes");
        assert_eq!(file(&screen), before, "{label}: the X changes nothing");

        let mut screen = written(toml);
        open_change(&mut screen, label);
        screen.click(pos2(20.0, 400.0));
        screen.settle();
        assert!(screen.view.way.is_none(), "{label}: a press beside closes");
        assert_eq!(
            file(&screen),
            before,
            "{label}: a press beside changes nothing"
        );
    }
}

#[test]
fn change_opens_at_the_page_of_the_kind_with_what_the_button_does_marked_now() {
    let mut screen = written(KINDS[0].1);
    open_change(&mut screen, "Sum");
    assert_eq!(
        screen.view.way.as_ref().map(|way| way.page().clone()),
        Some(crate::buttons::way::Page::Open)
    );
    assert!(
        screen.find("What should it open?").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen.find("Now").is_some(),
        "the calculator is what the button does now: {:?}",
        screen.shown()
    );
}

#[test]
fn a_choice_changes_the_button_at_once_and_closes_the_sheet_with_saved_shown() {
    let mut screen = written(KINDS[0].1);
    open_change(&mut screen, "Sum");
    screen.click_on("Browser");
    screen.settle();
    assert!(screen.view.way.is_none(), "the sheet closes");
    assert_eq!(
        stored(&screen, "sum").command,
        "surf",
        "the button does what was chosen"
    );
    assert!(
        screen.view.edit.saved_at.is_some(),
        "the change is saved and Saved shows for a moment"
    );
}

#[test]
fn a_name_typed_by_hand_stays_and_a_name_the_app_filled_in_is_the_new_choices() {
    let typed = KINDS[0].1.replace("label = \"Sum\"", "label = \"My sum\"");
    let mut screen = written(&typed);
    open_change(&mut screen, "My sum");
    screen.click_on("Browser");
    screen.settle();
    assert_eq!(screen.label_of("sum"), "My sum");

    let filled = KINDS[0]
        .1
        .replace("label = \"Sum\"", "label = \"Calculator\"");
    let mut screen = written(&filled);
    open_change(&mut screen, "Calculator");
    screen.click_on("Browser");
    screen.settle();
    assert_eq!(screen.label_of("sum"), "Browser");
}

#[test]
fn a_website_changed_to_another_address_is_taken_with_enter() {
    let mut screen = written(KINDS[1].1);
    open_change(&mut screen, "Shop");
    let way = screen.view.way.as_ref().expect("open");
    assert_eq!(
        way.field.query, "shop.example",
        "its address is in the field, without the scheme"
    );
    // Typing replaces the selected address.
    screen.type_text("other.example");
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(stored(&screen, "shop").url, "https://other.example");
}

#[test]
fn keys_can_be_changed_to_a_program_and_back_to_the_keys_the_way_offers() {
    let mut screen = written(KINDS[0].1);
    open_change(&mut screen, "Sum");
    screen.click_on("Back");
    screen.settle();
    assert!(
        screen.find("What should your button do?").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Press keys for me");
    screen.settle();
    assert!(
        screen.find("Press the keys now").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.press_with(Key::M, Modifiers::CTRL);
    screen.click_on("Use these keys");
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(
        stored(&screen, "sum").keys,
        ["ctrl", "m"],
        "the keys are the new ones"
    );
}

#[test]
fn the_keys_a_button_has_stand_until_a_key_is_pressed_and_then_are_replaced() {
    let mut screen = written(KINDS[2].1);
    open_change(&mut screen, "Keys");
    assert!(
        screen.find("Press the keys now").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen.find("Ctrl").is_some() || screen.find("ctrl").is_some(),
        "the present keys are shown: {:?}",
        screen.shown()
    );
    assert!(
        screen.find("Use these keys").is_none(),
        "Use these keys comes only after a new recording"
    );
    // Listening at once: the first key pressed replaces the keys the button has.
    screen.press_with(Key::M, Modifiers::CTRL);
    screen.settle();
    assert!(
        screen.find("Use these keys").is_some(),
        "a new recording is there to be used: {:?}",
        screen.shown()
    );
    screen.click_on("Use these keys");
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(stored(&screen, "keys").keys, ["ctrl", "m"]);
}

#[test]
fn show_it_once_from_the_column_writes_what_is_found_into_the_switch() {
    let mut screen = written(SWITCH);
    screen.size.y = TALL;
    let (looks, rx) = channel();
    screen.view.test_looks = Some(Looks::from_channel(rx));
    open_change(&mut screen, "Lamp");
    esc_twice(&mut screen);
    scroll_the_column_down(&mut screen);
    screen.click_last_on("Show it once");
    screen.settle();
    assert!(
        screen.find("Turn it on now").is_some(),
        "{:?}",
        screen.shown()
    );
    send(&mut screen, &looks, vec![quiet()]);
    send(&mut screen, &looks, vec![heard("Music player"); 5]);
    send(&mut screen, &looks, vec![quiet(); 4]);
    screen.settle();
    assert!(screen.find("Found it").is_some(), "{:?}", screen.shown());
    screen.click_on("Good");
    screen.settle();
    assert!(screen.view.way.is_none(), "the sheet closes");
    assert!(
        stored(&screen, "lamp")
            .switch
            .is_some_and(|s| s.when.is_some()),
        "the way is written"
    );
}

#[test]
fn skip_this_in_show_it_once_from_the_column_leaves_the_button_as_it_was() {
    let mut screen = written(SWITCH);
    screen.size.y = TALL;
    let before = file(&screen);
    let (_looks, rx) = channel();
    screen.view.test_looks = Some(Looks::from_channel(rx));
    open_change(&mut screen, "Lamp");
    esc_twice(&mut screen);
    scroll_the_column_down(&mut screen);
    screen.click_last_on("Show it once");
    screen.settle();
    screen.click_on("Skip this");
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn esc_in_show_it_once_from_the_column_leaves_the_button_as_it_was() {
    let mut screen = written(SWITCH);
    screen.size.y = TALL;
    let before = file(&screen);
    let (_looks, rx) = channel();
    screen.view.test_looks = Some(Looks::from_channel(rx));
    open_change(&mut screen, "Lamp");
    esc_twice(&mut screen);
    scroll_the_column_down(&mut screen);
    screen.click_last_on("Show it once");
    screen.settle();
    screen.press(Key::Escape);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn closing_the_change_gives_the_keyboard_back_to_its_button() {
    let mut screen = written(KINDS[0].1);
    open_change(&mut screen, "Sum");
    esc_twice(&mut screen);
    assert_eq!(
        screen.ctx.memory(|memory| memory.focused()),
        Some(id("buttons-edit-change")),
        "Change has the keyboard again"
    );
}

#[test]
fn changing_a_button_that_shows_on_and_off_opens_the_page_of_what_it_does() {
    let mut screen = written(SWITCH);
    open_change(&mut screen, "Lamp");
    assert!(
        screen.find("Press the keys now").is_some(),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn more_in_the_column_chooses_a_picture_for_this_button_at_once_and_closes_the_sheet() {
    let mut screen = written(KINDS[0].1);
    screen.click_on("Sum");
    screen.settle();
    screen.click_on("More");
    screen.settle();
    assert!(
        screen.find("Choose a picture").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.type_text("heart");
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        screen.view.way.is_none(),
        "a picture chosen closes the sheet"
    );
    let icon = stored(&screen, "sum").icon;
    assert!(
        icon.contains("heart"),
        "the button has the picture chosen: {icon}"
    );
}

#[test]
fn esc_in_choose_a_picture_leaves_the_button_as_it_was() {
    let mut screen = written(KINDS[0].1);
    let before = file(&screen);
    screen.click_on("Sum");
    screen.settle();
    screen.click_on("More");
    screen.settle();
    screen.type_text("heart");
    screen.press(Key::Escape);
    screen.settle();
    assert!(screen.view.way.is_none());
    assert_eq!(file(&screen), before);
}

#[test]
fn emptying_the_address_of_a_website_shows_the_tabs_and_the_present_site_marked_now() {
    let video = "[[macros]]\nid = \"video\"\nlabel = \"Video\"\ngroup = \"Buttons\"\nkind = \"url\"\nurl = \"https://youtube.com\"\n";
    let mut screen = written(video);
    open_change(&mut screen, "Video");
    assert!(
        screen.find("Used a lot").is_none(),
        "the address is in the field: results show"
    );
    for _ in 0..11 {
        screen.press(Key::Backspace);
    }
    screen.settle();
    assert!(
        screen.find("Used a lot").is_some(),
        "the tabs and the sites are back: {:?}",
        screen.shown()
    );
    assert!(
        screen.find("Now").is_some(),
        "the site the button opens is marked: {:?}",
        screen.shown()
    );
}

/// Where "Change" opens on each kind of button: the page, and the card marked "Now" there (none
/// where the page itself shows what the button does: its keys, its words, its steps). An app
/// button that acts on a thing of a list opens on the list, and its card is marked behind it.
#[test]
fn change_opens_every_kind_on_its_page_with_its_answer_marked_now() {
    use crate::buttons::way::Page;
    use crate::buttons::way::connection::{Connection, Sub};
    use crate::buttons::way::reach::{Reach, answer_for_this_test};
    use deck_host::apps::Does;
    answer_for_this_test(Reach {
        keys: true,
        mic: true,
        levels: deck_host::levels::Offers {
            pc: true,
            mic: true,
            program: true,
            light: true,
            keys: false,
            few: true,
        },
    });
    let hotkey = |key: &str| format!("kind = \"hotkey\"\nkeys = [\"{key}\"]");
    let level = |of: &str, how: &str| {
        format!(
            "kind = \"level\"\n[macros.level]\nof = \"{of}\"\nhow = \"{how}\"\ncommand = \"{}\"",
            if of == "program" { "calc" } else { "" }
        )
    };
    let app = |app: &str, does: &str, target: &str| {
        let targets = match does {
            "mic_device" | "sound_device" => "targets = [\"a\", \"b\"]\n",
            "scenes" => "targets = [\"a\"]\n",
            _ => "",
        };
        format!(
            "kind = \"app\"\napp = \"{app}\"\ndoes = \"{does}\"\ntarget = \"{target}\"\n{targets}"
        )
    };
    // The page of a volume of one program names the stored button's program.
    let program = crate::buttons::way::level::Pick {
        of: deck_host::macros::level::LevelOf::Program,
        only: Some(deck_host::macros::KeysTo {
            command: "calc".into(),
            args: Vec::new(),
        }),
        name: "Mine".into(),
        picture: "speaker-high",
        colour: crate::macros::colour::SWATCHES[3],
    };
    let speaker = || Page::Speaker(None);
    let obs = || Page::Connection(Connection::Obs);
    let discord = || Page::Connection(Connection::Discord);
    let cases: Vec<(String, Page, Option<&str>)> = vec![
        ("command = \"calc\"".into(), Page::Open, Some("Calculator")),
        ("kind = \"url\"\nurl = \"https://youtube.com\"".into(), Page::Open, Some("Open youtube.com")),
        ("kind = \"mic\"".into(), Page::Mic, Some("Mute and open")),
        (level("mic", "wheel"), Page::Mic, Some("How loud it is")),
        ("kind = \"sound\"".into(), speaker(), Some("Mute and open")),
        (level("pc", "wheel"), speaker(), Some("A wheel")),
        (level("pc", "slider"), speaker(), Some("A slider")),
        (level("program", "slider"), Page::Speaker(Some(program)), Some("A slider")),
        (hotkey("volume_up"), speaker(), Some("Louder")),
        (hotkey("volume_down"), speaker(), Some("Quieter")),
        (level("light", "slider"), Page::Pc, Some("Brightness of the screen")),
        (hotkey("play_pause"), Page::Media, Some("Play and pause")),
        (hotkey("next_track"), Page::Media, Some("Next song")),
        (hotkey("prev_track"), Page::Media, Some("Previous song")),
        (
            "kind = \"few\"\n[macros.few]\noutputs = [{ icon = \":speaker-high\", label = \"a\", name = \"a\" }, { icon = \":speaker-high\", label = \"b\", name = \"b\" }]".into(),
            Page::Sound,
            Some("Speakers or headset"),
        ),
        (hotkey("print_screen"), Page::Pc, Some("Take a screenshot")),
        ("kind = \"lock\"".into(), Page::Pc, Some("Lock it")),
        ("kind = \"sleep\"".into(), Page::Pc, Some("Put it to sleep")),
        (
            "kind = \"info\"\n[macros.info]\nshows = \"limit\"\nprovider = \"codex\"\nperiod = \"week\"".into(),
            Page::Limits { one: true },
            Some("One number"),
        ),
        ("kind = \"info\"\n[macros.info]\nshows = \"disk\"".into(), Page::Info(None), Some("Disk")),
        ("kind = \"info\"\n[macros.info]\nshows = \"pulls\"".into(), Page::Connection(Connection::GitHub), Some("Pull requests")),
        ("kind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo\"".into(), Page::Script, None),
        (app("obs", "record", ""), obs(), Some("Record")),
        (app("obs", "live", ""), obs(), Some("Go live")),
        (app("obs", "replay", ""), obs(), Some("Save the last minute")),
        (app("obs", "scenes", "a"), obs(), Some("Scenes")),
        (app("obs", "source", "a/b"), obs(), Some("A source")),
        (app("obs", "source_mute", "a"), Page::Sub(Sub::ObsSound), Some("Mute it")),
        (app("obs", "sound", "a"), Page::Sub(Sub::ObsSound), Some("A wheel")),
        (app("steam", "play", "620"), Page::Connection(Connection::Steam), Some("A game")),
        (app("discord", "voice", ""), discord(), Some("Voice card")),
        (app("discord", "mute", ""), discord(), Some("Mute")),
        (app("discord", "deafen", ""), discord(), Some("Deafen")),
        (app("discord", "push_to_talk", ""), discord(), Some("Push to Talk")),
        (app("discord", "join", "2001"), Page::Sub(Sub::Channel), Some("Join one")),
        (app("discord", "leave", ""), Page::Sub(Sub::Channel), Some("Leave it")),
        (app("discord", "mic_level", ""), Page::Sub(Sub::Volume), Some("Your mic")),
        (app("discord", "sound_level", ""), Page::Sub(Sub::Volume), Some("What you hear")),
        (app("discord", "mic_device", "a"), Page::Sub(Sub::Device), Some("Which mic")),
        (app("discord", "sound_device", "a"), Page::Sub(Sub::Device), Some("Which headset")),
        (app("docker", "container", "web"), Page::App(Does::Container), None),
        (app("docker", "project", "shop"), Page::App(Does::Project), None),
    ];
    for (table, page, card) in cases {
        let toml =
            format!("[[macros]]\nid = \"it\"\nlabel = \"Mine\"\ngroup = \"Buttons\"\n{table}\n");
        let mut screen = written(&toml);
        screen.size = vec2(1200.0, 1000.0);
        // Chosen by its id: not every tile is drawn with its name.
        screen.view.chosen = Some(crate::buttons::model::Item::Stored("it".into()));
        screen.settle();
        screen.click_on("Change");
        screen.settle();
        let shown = |screen: &Screen| screen.view.way.as_ref().map(|way| way.page().clone());
        // A list of what an app button acts on has what is stored chosen; its card is behind it.
        if matches!(shown(&screen), Some(Page::App(_) | Page::Camera)) && card.is_some() {
            let chosen = screen.view.way.as_ref().map(|way| way.apps.chosen.len());
            assert!(chosen > Some(0), "{table}: the list has the answer chosen");
            screen.press(Key::Escape);
            screen.settle();
        }
        assert_eq!(shown(&screen), Some(page), "{table}: {:?}", screen.shown());
        let Some(card) = card else { continue };
        let marks = screen
            .words
            .iter()
            .filter(|(word, _)| word == "Now")
            .count();
        assert_eq!(
            marks,
            1,
            "{table}: one answer is marked: {:?}",
            screen.shown()
        );
        let now = screen.at("Now");
        let marked = screen
            .boxes
            .iter()
            .find(|(name, _, at)| name.split(", ").next() == Some(card) && at.contains(now));
        assert!(
            marked.is_some(),
            "{table}: Now is not on {card}: {:?}",
            screen.boxes
        );
    }
}
