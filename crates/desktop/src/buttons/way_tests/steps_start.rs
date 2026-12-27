//! A button of several steps is started without waiting: "One moment" stands in place of Try it
//! while the checks run on the runtime, a second press starts nothing, and forgetting the start
//! (the sheet closes) ends a run that had begun. The test actions hold the start on a gate, which
//! the test opens, so that the answer is not there before the test says so.

use super::steps::{list_with, pause, scroll_list_down, shows};
use super::steps_last::{pretending, with_runtime};
use super::*;
use deck_host::input::InputError;
use deck_host::macros::steps::{Action, Step};
use deck_host::macros::{MacroActions, MacroRegistry, MacroService, MacroSettings};
use deck_protocol::Modifier;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Actions whose link step waits at its start until the gate is opened; links open "true".
struct Gated(Arc<AtomicBool>);

impl MacroActions for Gated {
    fn press_chord(&self, _: &[Modifier], _: &str) -> Result<(), InputError> {
        Ok(())
    }

    fn open_url_command(&self, _: &str) -> (String, Vec<String>) {
        while !self.0.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        ("true".to_string(), Vec::new())
    }
}

/// The window's service, with actions held at the gate, which is returned shut.
fn gated(screen: &mut Screen) -> Arc<AtomicBool> {
    with_runtime(screen);
    let gate = Arc::new(AtomicBool::new(false));
    let registry = MacroRegistry::from_definitions(Vec::new()).expect("an empty registry");
    screen.handles.service = MacroService::with_actions(
        registry,
        MacroSettings::default(),
        Arc::new(Gated(Arc::clone(&gate))),
    );
    gate
}

/// Frames until `done` says so, or two seconds have passed.
fn until(screen: &mut Screen, done: impl Fn(&Screen) -> bool) {
    let started = Instant::now();
    while !done(screen) && started.elapsed() < Duration::from_secs(2) {
        screen.frame(Vec::new());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Presses on the word `text` (the press and the release), without the frames after it.
fn press_on(screen: &mut Screen, text: &str) {
    let at = screen.at(text);
    screen.move_to(at);
    screen.pointer(at, true);
    screen.pointer(at, false);
}

/// A link that waits, then a wait of five seconds, as a list of two steps.
fn two_steps() -> Vec<Step> {
    vec![
        Step {
            name: String::new(),
            program: String::new(),
            action: Action::Url {
                url: "https://example.com/a".into(),
            },
        },
        pause(5),
    ]
}

#[test]
fn a_try_says_one_moment_until_its_checks_are_in_and_a_second_press_starts_nothing() {
    let mut screen = list_with(two_steps());
    let gate = gated(&mut screen);
    screen.click_on("Next");
    screen.settle();
    press_on(&mut screen, "Try it");
    screen.frame(Vec::new());
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
    press_on(&mut screen, "One moment");
    screen.frame(Vec::new());
    assert!(screen.handles.service.catalog().runs.is_empty());
    gate.store(true, Ordering::SeqCst);
    until(&mut screen, |screen| {
        screen.handles.service.catalog().runs.len() == 1
    });
    assert_eq!(
        screen.handles.service.catalog().runs.len(),
        1,
        "{:?}",
        screen.shown()
    );
}

#[test]
fn forgetting_a_start_ends_the_run_it_began() {
    let mut screen = list_with(two_steps());
    let gate = gated(&mut screen);
    screen.click_on("Next");
    screen.settle();
    press_on(&mut screen, "Try it");
    screen.frame(Vec::new());
    screen.click_named("Close", eframe::egui::Role::Button);
    screen.settle();
    assert!(screen.view.way.is_none(), "{:?}", screen.shown());
    gate.store(true, Ordering::SeqCst);
    until(&mut screen, |screen| {
        let runs = screen.handles.service.catalog().runs;
        runs.iter()
            .all(|run| run.state != deck_protocol::MacroRunState::Running as i32)
            && !runs.is_empty()
    });
    let runs = screen.handles.service.catalog().runs;
    assert!(
        runs.iter()
            .all(|run| run.state != deck_protocol::MacroRunState::Running as i32),
        "a run that was forgotten is still running: {runs:?}"
    );
}

#[test]
fn the_column_says_one_moment_for_a_stored_button_of_steps() {
    const LINKS: &str = "[[macros]]\nid = \"links\"\nlabel = \"Links\"\ngroup = \"Buttons\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"open\"\nurl = \"https://example.com/a\"\n";
    let mut screen = written(LINKS);
    let gate = gated(&mut screen);
    screen
        .handles
        .service
        .replace_registry(MacroRegistry::from_toml(LINKS).expect("the links"));
    screen.click_on("Links");
    screen.settle();
    press_on(&mut screen, "Try it");
    screen.frame(Vec::new());
    assert!(shows(&screen, "One moment"), "{:?}", screen.shown());
    gate.store(true, Ordering::SeqCst);
    until(&mut screen, |screen| {
        screen.handles.service.catalog().runs.len() == 1
    });
    assert_eq!(
        screen.handles.service.catalog().runs.len(),
        1,
        "{:?}",
        screen.shown()
    );
}

/// The words of the sheet's left column, as drawn: from its sentence on (the page behind the
/// sheet is drawn first), each word's rectangle.
fn left_words(screen: &Screen) -> Vec<(String, eframe::egui::Rect)> {
    let start = screen
        .words
        .iter()
        .rposition(|(word, _)| word.starts_with("When"))
        .expect("the sheet's sentence is shown");
    screen.words[start..]
        .iter()
        .filter(|(_, rect)| rect.center().x < COLUMN)
        .cloned()
        .collect()
}

#[test]
fn twelve_steps_on_the_last_page_at_1000_by_640_keep_the_outcome_stop_and_the_name_in_view() {
    let steps: Vec<Step> = (0..12).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    pretending(&mut screen);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    screen.click_on("Next");
    screen.settle();
    press_on(&mut screen, "Try it");
    until(&mut screen, |screen| screen.find("Stop").is_some());
    screen.settle();
    let page = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, screen.size);
    let stop = screen.find("Stop").expect("Stop is shown");
    assert!(page.contains(stop), "Stop at {stop:?} is out of the window");
    let name = screen
        .boxes
        .iter()
        .find(|(label, _, _)| label.starts_with("Name"))
        .map(|(_, _, at)| *at)
        .expect("the name field is shown");
    assert!(
        page.contains(name.center()),
        "the name field at {name:?} is out of the window"
    );
    let words = left_words(&screen);
    for (index, (text, rect)) in words.iter().enumerate() {
        assert!(
            page.contains(rect.center()),
            "{text:?} at {rect:?} is out of the window"
        );
        for (other, other_rect) in words.iter().skip(index + 1) {
            let overlap = rect.shrink(1.0).intersects(other_rect.shrink(1.0));
            assert!(
                !overlap,
                "{text:?} and {other:?} overlap: {rect:?} {other_rect:?}"
            );
        }
    }
}

/// Whether a line of the screen has `part` in it.
fn shows_part_of(screen: &Screen, part: &str) -> bool {
    screen.words.iter().any(|(word, _)| word.contains(part))
}

#[test]
fn a_row_of_a_try_says_the_reason_the_pc_gives_in_its_place() {
    // Keys without a program are not pressed by a try: the row says so, in the PC's words.
    let keys = Step {
        name: String::new(),
        program: String::new(),
        action: Action::Keys {
            keys: vec!["ctrl".into(), "c".into()],
            to: None,
        },
    };
    let mut screen = list_with(vec![keys, pause(1)]);
    with_runtime(&mut screen);
    screen.click_on("Next");
    screen.settle();
    press_on(&mut screen, "Try it");
    until(&mut screen, |screen| {
        shows_part_of(screen, "Not pressed here.")
    });
    assert!(
        shows_part_of(&screen, "Not pressed here."),
        "{:?}",
        screen.shown()
    );
}

/// A stored button of `count` waits of one second each.
fn waits(count: usize) -> String {
    let mut text = String::from(
        "[[macros]]\nid = \"waits\"\nlabel = \"Waits\"\ngroup = \"Buttons\"\nkind = \"steps\"\n",
    );
    for _ in 0..count {
        text.push_str("\n[[macros.step]]\nkind = \"wait\"\nseconds = 1\n");
    }
    text
}

#[test]
fn the_column_lists_five_steps_and_says_how_many_more() {
    let mut screen = written(&waits(7));
    screen.click_on("Waits");
    screen.settle();
    assert!(shows_part_of(&screen, "and 2 more"), "{:?}", screen.shown());
    assert!(shows_part_of(&screen, "Wait 1 s"), "{:?}", screen.shown());
    assert!(!shows_part_of(&screen, "Wait 6 s"), "{:?}", screen.shown());
}

#[test]
fn the_column_shows_each_step_state_while_its_try_runs() {
    let mut screen = written(&waits(2));
    pretending(&mut screen);
    screen
        .handles
        .service
        .replace_registry(MacroRegistry::from_toml(&waits(2)).expect("the waits"));
    screen.click_on("Waits");
    screen.settle();
    press_on(&mut screen, "Try it");
    until(&mut screen, |screen| shows_part_of(screen, "Running"));
    assert!(shows_part_of(&screen, "Running"), "{:?}", screen.shown());
    until(&mut screen, |screen| shows_part_of(screen, "Done"));
    assert!(shows_part_of(&screen, "Done"), "{:?}", screen.shown());
}

#[test]
fn the_kinds_of_add_a_step_are_inside_the_window_and_can_be_picked_at_any_length() {
    for size in [(1200.0, 760.0), (1000.0, 640.0)] {
        for count in [0, 2, 5, 11] {
            let mut screen = list_with((0..count).map(|index| pause(index + 1)).collect());
            screen.size = eframe::egui::vec2(size.0, size.1);
            screen.settle();
            if count >= 3 {
                scroll_list_down(&mut screen);
            }
            screen.click_on("Add a step");
            screen.settle();
            let page = eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, screen.size);
            for kind in [
                "Open something",
                "Press keys",
                "Set the volume",
                "Wait",
                "Run a script",
            ] {
                let at = screen
                    .boxes
                    .iter()
                    .find(|(label, _, _)| label == kind)
                    .map(|(_, _, at)| *at)
                    .unwrap_or_else(|| panic!("{kind:?} is not shown at {size:?} with {count}"));
                assert!(
                    page.contains(at.min) && page.contains(at.max),
                    "{kind:?} at {at:?} is not wholly inside {size:?} with {count} steps"
                );
            }
            screen.click_on("Run a script");
            screen.settle();
            assert!(
                shows(&screen, "What should it run?"),
                "{size:?} {count}: {:?}",
                screen.shown()
            );
        }
    }
}
