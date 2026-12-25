//! The options of a button that were ways of their own, frame by frame: "Show
//! on and off" with its watch ("Turn it on now", "Found it"), "Use it as a
//! wheel", and "Only in one program" on the keys page;
//! and that nothing is stored before "Add to my deck". The PC's looks are fed by
//! hand, as the show-once tests feed them.

use std::sync::mpsc::{Sender, channel};

use deck_host::macros::level::LevelOf;
use deck_host::macros::switch::{Press, When};
use deck_host::programs::Program;
use deck_host::programs::look::Look;
use eframe::egui::Role;

use super::*;
use crate::buttons::programs::Programs;
use crate::buttons::show_once::Looks;
use crate::buttons::way::options::Wish;
use crate::buttons::way::{Page, reach};

const TURN_ON: &str = "Turn it on now";
const TURN_OFF: &str = "Now turn it off again";
const LAST_TITLE: &str = "This is your button";
const ON_OFF: &str = "Show on and off";
const WHEEL: &str = "Use it as a wheel";
const OTHER_SCRIPT: &str = "Another script turns it off";
const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two"), ("yy", "Three")];

/// A PC that can press keys, also in one program and for a wheel.
fn all_work() -> reach::Reach {
    let mut levels = reach::NOT_OFFERED;
    levels.keys = true;
    reach::Reach {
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

fn page(screen: &Screen) -> Page {
    screen.view.way.as_ref().expect("open").page().clone()
}

fn made(screen: &Screen) -> crate::buttons::way::Made {
    let way = screen.view.way.as_ref().expect("open");
    way.made.clone().expect("a made button")
}

fn press_ctrl_alt_x(screen: &mut Screen) {
    screen.press_with(Key::X, Modifiers::CTRL | Modifiers::ALT);
    screen.settle();
}

/// A new keys button of Ctrl + Alt + X, on its last page.
fn keys_on_the_last_page() -> Screen {
    let mut screen = start();
    screen.click_on("Press keys for me");
    screen.settle();
    press_ctrl_alt_x(&mut screen);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    screen
}

/// A new script button, on its last page.
fn script_on_the_last_page() -> Screen {
    let mut screen = start();
    screen.click_on("Run a script");
    screen.settle();
    screen.type_text("echo on");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    screen
}

fn flip(screen: &mut Screen, option: &str) {
    screen.click_named(option, Role::Switch);
    screen.settle();
}

/// Scrolls the sheet's last page to its end, where the later options are.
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

/// Scrolls the column until the switch of `option` is in view, as a person does.
fn reveal(screen: &mut Screen, option: &str) {
    for _ in 0..12 {
        let y = screen
            .boxes
            .iter()
            .find(|(name, role, _)| name == option && *role == Role::Switch)
            .map(|(_, _, at)| at.center().y)
            .expect("the option is in the column");
        if (150.0..600.0).contains(&y) {
            return;
        }
        screen.move_to(pos2(1000.0, 400.0));
        screen.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, if y < 150.0 { 150.0 } else { -150.0 }),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }]);
        screen.settle();
    }
    panic!("{option:?} does not come into view");
}

fn add(screen: &mut Screen) {
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(screen.view.way.is_none());
}

/// Switches "Show on and off" on: the watch opens, with the looks of the test.
fn watch(screen: &mut Screen) -> Sender<Look> {
    let (tx, rx) = channel();
    screen.view.test_looks = Some(Looks::from_channel(rx));
    to_the_end(screen);
    flip(screen, ON_OFF);
    assert!(screen.find(TURN_ON).is_some(), "{:?}", screen.shown());
    tx
}

fn found_the_program(screen: &mut Screen, looks: &Sender<Look>) {
    send(screen, looks, vec![quiet()]);
    send(screen, looks, vec![heard("Browser"); 5]);
    assert!(screen.find(TURN_OFF).is_some(), "{:?}", screen.shown());
    send(screen, looks, vec![quiet(); 4]);
    assert!(screen.find("Found it").is_some(), "{:?}", screen.shown());
}

fn when(definition: &deck_host::macros::MacroDefinition) -> Option<When> {
    definition
        .switch
        .as_ref()
        .and_then(|switch| switch.when.clone())
}

#[test]
fn the_first_page_asks_only_what_the_button_does() {
    let screen = start();
    for answer in [
        "Open something",
        "Sound and mic",
        "Press keys for me",
        "Control this PC",
        "Run a script",
        "If you write your own",
    ] {
        assert!(
            screen.find(answer).is_some(),
            "{answer}: {:?}",
            screen.shown()
        );
    }
    for gone in [
        "For something special",
        "Turn something on and off",
        "Your own wheel",
    ] {
        assert!(screen.find(gone).is_none(), "{gone}");
    }
}

#[test]
fn keys_show_on_and_off_after_the_watch_found_how_and_keep_their_name() {
    let mut screen = keys_on_the_last_page();
    let before = file(&screen);
    let looks = watch(&mut screen);
    found_the_program(&mut screen, &looks);
    screen.click_on("Good");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(file(&screen), before, "nothing is stored before the add");
    add(&mut screen);
    let stored = last(&screen);
    assert_eq!(stored.label, "My shortcut");
    assert_eq!(stored.keys, ["ctrl", "alt", "x"]);
    assert!(matches!(when(&stored), Some(When::Records { .. })));
}

#[test]
fn skip_leaves_the_last_press_and_back_from_the_watch_leaves_the_option_off() {
    let mut screen = keys_on_the_last_page();
    let _looks = watch(&mut screen);
    screen.press(Key::Escape);
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    assert!(made(&screen).form.switch.is_none(), "Back leaves it off");

    let _looks = watch(&mut screen);
    screen.click_on("Skip this");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    add(&mut screen);
    assert_eq!(when(&last(&screen)), Some(When::LastPress));
}

#[test]
fn switching_show_on_and_off_off_takes_it_away() {
    let mut screen = keys_on_the_last_page();
    let _looks = watch(&mut screen);
    screen.click_on("Skip this");
    screen.settle();
    to_the_end(&mut screen);
    flip(&mut screen, ON_OFF);
    assert!(made(&screen).form.switch.is_none());
    add(&mut screen);
    assert!(last(&screen).switch.is_none());
}

#[test]
fn a_word_for_on_and_off_leads_to_the_keys_with_the_option_already_on() {
    let mut screen = start();
    screen.type_text("dictation");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    press_ctrl_alt_x(&mut screen);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    add(&mut screen);
    assert_eq!(when(&last(&screen)), Some(When::LastPress));
}

#[test]
fn a_script_can_have_another_script_turn_it_off() {
    let mut screen = script_on_the_last_page();
    assert!(
        screen.find(OTHER_SCRIPT).is_none(),
        "only when it shows on and off"
    );
    let _looks = watch(&mut screen);
    screen.click_on("Skip this");
    screen.settle();
    to_the_end(&mut screen);
    flip(&mut screen, OTHER_SCRIPT);
    assert_eq!(page(&screen), Page::OffScript);
    screen.type_text("echo off");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    add(&mut screen);
    let stored = last(&screen);
    assert_eq!(stored.script, "echo on");
    let press = stored.switch.and_then(|switch| switch.off_press);
    assert!(matches!(
        press,
        Some(Press::Script { ref script, .. }) if script == "echo off"
    ));
}

/// A program that each press turns on or off shows it as keys do, through the same watch.
#[test]
fn a_program_shows_on_and_off_through_the_same_watch() {
    let mut screen = start();
    screen.type_text("calculator");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    assert!(made(&screen).form.switch.is_none(), "off at first");
    to_the_end(&mut screen);
    assert!(
        screen
            .find("For a program that each press turns on or off.")
            .is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(screen.find("Press it again to close it").is_none());
    let _looks = watch(&mut screen);
    screen.click_on("Skip this");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    add(&mut screen);
    assert_eq!(when(&last(&screen)), Some(When::LastPress));
}

/// A program button stored as on while its program runs shows the option on, and
/// its switch stays as written until the option is switched off.
#[test]
fn a_stored_program_that_is_on_while_it_runs_keeps_that() {
    let stored = "[[macros]]\nid = \"play\"\nlabel = \"Play\"\ngroup = \"Buttons\"\nkind = \"command\"\ncommand = \"player\"\n\n[macros.switch]\nwhen = \"running\"\ncommand = \"player\"\n";
    let mut screen = written(stored);
    screen.click_on("Play");
    screen.settle();
    scroll_the_column_down(&mut screen);
    reveal(&mut screen, ON_OFF);
    assert!(
        screen.find("It knows it by: player is running.").is_some(),
        "{:?}",
        screen.shown()
    );
    reveal(&mut screen, "Ask me first");
    screen.click_named("Ask me first", Role::Switch);
    screen.settle();
    assert_eq!(
        when(&screen.handles.store.list()[0]),
        Some(When::Running {
            command: "player".into(),
            args: Vec::new(),
        })
    );
    reveal(&mut screen, ON_OFF);
    screen.click_named(ON_OFF, Role::Switch);
    screen.settle();
    assert!(screen.handles.store.list()[0].switch.is_none());
}

#[test]
fn keys_become_a_wheel_on_the_last_page_and_keys_again() {
    let mut screen = keys_on_the_last_page();
    to_the_end(&mut screen);
    flip(&mut screen, WHEEL);
    assert_eq!(
        page(&screen),
        Page::WheelLeft(vec!["ctrl".into(), "alt".into(), "x".into()])
    );
    screen.press_with(Key::Z, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    let level = made(&screen).form.level.expect("a wheel");
    assert_eq!(level.of, LevelOf::Keys);
    assert_eq!(level.left, ["ctrl", "z"]);

    to_the_end(&mut screen);
    flip(&mut screen, WHEEL);
    let now = made(&screen);
    assert!(now.form.level.is_none());
    assert_eq!(
        now.form.chord,
        ["ctrl", "alt", "x"],
        "the keys of turning right"
    );
}

#[test]
fn a_word_for_a_wheel_asks_for_right_then_left() {
    let mut screen = start();
    screen.type_text("zoom");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    screen.press_with(Key::C, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    screen.press_with(Key::V, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(page(&screen), Page::Last);
    add(&mut screen);
    let level = last(&screen).level.expect("a wheel");
    assert_eq!(level.right, ["ctrl", "c"]);
    assert_eq!(level.left, ["ctrl", "v"]);
}

/// The long list of "Which program?" ends above Back: its last entry comes into
/// full view, by the wheel and by the keyboard, in the usual and the narrow window.
#[test]
fn a_long_list_of_programs_ends_above_back() {
    let many: Vec<Program> = (1..=60)
        .map(|n| Program {
            name: format!("Program {n:02}"),
            command: format!("tool-{n}"),
            ..Program::default()
        })
        .collect();
    for size in [vec2(1200.0, 760.0), vec2(1000.0, 640.0)] {
        for by_keyboard in [false, true] {
            let mut screen = start();
            screen.size = size;
            screen.view.programs = Programs::fixed(many.clone(), Vec::new());
            screen.click_on("Press keys for me");
            screen.settle();
            screen.click_on("Only in one program");
            screen.settle();
            if by_keyboard {
                for _ in 0..40 {
                    screen.press(Key::ArrowDown);
                    screen.settle();
                }
            } else {
                to_the_end(&mut screen);
            }
            let of = |name: &str| {
                let found = screen.boxes.iter().find(|(label, _, _)| label == name);
                found.map(|(_, _, at)| *at).expect("shown")
            };
            let (last, back) = (of("Program 60"), of("Back"));
            assert!(
                last.bottom() <= back.top(),
                "{size:?}, keyboard {by_keyboard}: {last:?} under {back:?}"
            );
            assert!(
                last.top() > size.y / 4.0,
                "{size:?}: {last:?} is out of view"
            );
        }
    }
}

#[test]
fn the_keys_page_asks_for_one_program_and_comes_back_with_it() {
    let mut screen = start();
    screen.click_on("Press keys for me");
    screen.settle();
    screen.click_on("Only in one program");
    screen.settle();
    assert_eq!(
        page(&screen),
        Page::ProgramOf(crate::buttons::way::OneOf::Keys)
    );
    screen.click_on("Browser");
    screen.settle();
    assert!(matches!(page(&screen), Page::Keys { only: Some(_), .. }));
    assert!(screen.find("Change").is_some(), "{:?}", screen.shown());
    press_ctrl_alt_x(&mut screen);
    screen.click_on("Use these keys");
    screen.settle();
    assert!(made(&screen).form.to.is_some());
    // The option is on the keys page, not on the last one; no wheel for one program.
    assert!(screen.find("Only for one program").is_none());
    to_the_end(&mut screen);
    assert!(screen.find(WHEEL).is_none(), "{:?}", screen.shown());
}

#[test]
fn back_keeps_the_name_the_person_typed() {
    let mut screen = keys_on_the_last_page();
    screen.type_text("Talk");
    screen.settle();
    assert_eq!(made(&screen).form.label, "Talk");
    screen.click_on("Back");
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(made(&screen).form.label, "Talk");
}

/// A button made as a switch before: its column says keys with the option on,
/// and a change that does not touch the option writes the same switch table.
const STORED: &str = "[[macros]]\nid = \"talk\"\nlabel = \"Talk\"\ngroup = \"Buttons\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"alt\", \"x\"]\n\n[macros.switch]\non = \"Listening\"\nwhen = \"records\"\nprogram = \"tool\"\n";

fn switch_table(text: &str) -> &str {
    text.split_once("[macros.switch]")
        .map_or("", |(_, table)| table)
}

#[test]
fn a_stored_switch_is_its_keys_with_the_option_on_and_stays_as_written() {
    reach::answer_for_this_test(all_work());
    let mut screen = written(STORED);
    // Written once by the app, so that the two writings can be compared.
    screen.click_on("Talk");
    screen.settle();
    scroll_the_column_down(&mut screen);
    let written_by_hand = file(&screen);
    screen.click_named("Ask me first", Role::Switch);
    screen.settle();
    let first = file(&screen);
    assert_ne!(first, written_by_hand);
    assert!(
        screen
            .boxes
            .iter()
            .any(|(name, role, _)| name == ON_OFF && *role == Role::Switch),
        "{:?}",
        screen.names
    );
    screen.click_named("Ask me first", Role::Switch);
    screen.settle();
    let second = file(&screen);
    assert_eq!(switch_table(&first), switch_table(&second));
    assert!(
        switch_table(&second).contains("program = \"tool\""),
        "{second}"
    );

    reveal(&mut screen, ON_OFF);
    screen.click_named(ON_OFF, Role::Switch);
    screen.settle();
    assert!(!file(&screen).contains("[macros.switch]"), "switched off");
}

#[test]
fn the_column_turns_stored_keys_into_a_wheel_and_back() {
    reach::answer_for_this_test(all_work());
    let mut screen = written(
        "[[macros]]\nid = \"zoom\"\nlabel = \"Zoom\"\ngroup = \"Buttons\"\nkind = \"hotkey\"\nkeys = [\"ctrl\", \"c\"]\n",
    );
    screen.click_on("Zoom");
    screen.settle();
    reveal(&mut screen, WHEEL);
    flip(&mut screen, WHEEL);
    screen.press_with(Key::V, Modifiers::CTRL);
    screen.settle();
    screen.click_on("Use these keys");
    screen.settle();
    assert!(screen.view.way.is_none(), "stored at once");
    let level = screen.handles.store.list()[0]
        .level
        .clone()
        .expect("a wheel");
    assert_eq!(level.right, ["ctrl", "c"]);
    assert_eq!(level.left, ["ctrl", "v"]);
    assert_eq!(screen.label_of("zoom"), "Zoom", "its name stays");

    reveal(&mut screen, WHEEL);
    flip(&mut screen, WHEEL);
    let stored = screen.handles.store.list()[0].clone();
    assert!(stored.level.is_none());
    assert_eq!(stored.keys, ["ctrl", "c"]);
}

#[test]
fn the_column_writes_the_other_script_of_a_stored_button() {
    reach::answer_for_this_test(all_work());
    let mut screen = written(
        "[[macros]]\nid = \"lamp\"\nlabel = \"Lamp\"\ngroup = \"Buttons\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo on\"\n\n[macros.switch]\nwhen = \"last_press\"\n",
    );
    screen.click_on("Lamp");
    screen.settle();
    reveal(&mut screen, OTHER_SCRIPT);
    flip(&mut screen, OTHER_SCRIPT);
    assert_eq!(page(&screen), Page::OffScript);
    screen.type_text("echo off");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert!(screen.view.way.is_none());
    let text = file(&screen);
    assert!(text.contains("off_script = \"echo off\""), "{text}");
    assert!(text.contains("script = \"echo on\""), "{text}");
}

/// Space on a switch switches it: the typed blank does not take the keyboard
/// away to the search.
#[test]
fn space_switches_an_option_that_has_the_keyboard() {
    let mut screen = keys_on_the_last_page();
    let (_tx, rx) = channel();
    screen.view.test_looks = Some(Looks::from_channel(rx));
    let option = eframe::egui::Id::NULL.with(("sheet", "way-wish", Wish::OnOff as u8));
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(option) {
            break;
        }
        screen.press(Key::Tab);
    }
    let space = |pressed| Event::Key {
        key: Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    screen.frame(vec![space(true), Event::Text(" ".to_string())]);
    screen.frame(vec![space(false)]);
    screen.settle();
    assert!(screen.find(TURN_ON).is_some(), "{:?}", screen.shown());
}
