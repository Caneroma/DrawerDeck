//! "Several steps" on the way: its card beside "Run a script", the search that finds it, and the list
//! "What happens when you press it?": the rows and their names, the order by the grip and by the keyboard,
//! removing with Undo, the most steps, an empty list, the foot at small sizes and a long name.

use super::*;
use crate::buttons::way::steps;
use deck_host::macros::steps::{Action, Step};
use eframe::egui::{Pos2, Rect};

pub(super) fn open(program: &str) -> Step {
    Step {
        name: String::new(),
        program: program.to_string(),
        action: Action::Open {
            command: program.to_lowercase(),
            args: Vec::new(),
        },
    }
}

pub(super) fn pause(seconds: u64) -> Step {
    Step {
        name: String::new(),
        program: String::new(),
        action: Action::Wait { seconds },
    }
}

pub(super) fn volume(percent: u8) -> Step {
    Step {
        name: String::new(),
        program: String::new(),
        action: Action::Volume { percent },
    }
}

pub(super) fn shows(screen: &Screen, text: &str) -> bool {
    screen.find(text).is_some()
}

/// The window on the list of "Several steps", with `steps` as the steps of the button made.
pub(super) fn list_with(steps: Vec<Step>) -> Screen {
    let mut screen = Screen::with(&[]);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("several");
    screen.settle();
    screen.click_on("Several steps");
    screen.settle();
    set_steps(&mut screen, steps);
    screen
}

pub(super) fn set_steps(screen: &mut Screen, steps: Vec<Step>) {
    let way = screen.view.way.as_mut().expect("the way is open");
    way.made.as_mut().expect("a button is made").form.steps = steps;
    screen.settle();
}

/// The names the steps of the button made have, in order.
pub(super) fn names(screen: &Screen) -> Vec<String> {
    screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.as_ref())
        .map(|made| {
            made.form
                .steps
                .iter()
                .map(deck_host::macros::steps::name_of)
                .collect()
        })
        .unwrap_or_default()
}

/// The rectangle of the widget a screen reader would name `name`, as drawn.
pub(super) fn box_of(screen: &Screen, name: &str) -> Rect {
    screen
        .boxes
        .iter()
        .find(|(label, _, _)| label == name)
        .map(|(_, _, at)| *at)
        .unwrap_or_else(|| panic!("{name:?} is not shown: {:?}", screen.names))
}

/// Scrolls the list of steps down, with the wheel over it, to the rows at its foot.
pub(super) fn scroll_list_down(screen: &mut Screen) {
    let at = screen.at("Wait 3 s");
    screen.move_to(at);
    screen.frame(vec![Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: vec2(0.0, -2000.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    }]);
    screen.settle();
}

/// Tab until the row `index` of the list has the keyboard.
pub(super) fn tab_to_row(screen: &mut Screen, index: usize) {
    let row = {
        let way = screen.view.way.as_ref().expect("the way is open");
        steps::row_id(&way.steps, index)
    };
    for _ in 0..40 {
        if screen.ctx.memory(|memory| memory.focused()) == Some(row) {
            return;
        }
        screen.press(Key::Tab);
    }
    panic!("row {index} is not reached: {:?}", screen.shown());
}

#[test]
fn several_steps_is_a_card_beside_run_a_script_and_typing_finds_it() {
    let mut screen = Screen::with(&[]);
    screen.press(Key::N);
    screen.settle();
    let script = screen.at("Run a script");
    let several = screen.at("Several steps");
    assert!((script.y - several.y).abs() < 2.0, "{script:?} {several:?}");
    assert!(several.x > script.x, "{script:?} {several:?}");
    assert!(shows(&screen, "One press, one thing after another"));
    for words in ["steps", "several", "routine", "one after another"] {
        let mut screen = Screen::with(&[]);
        screen.press(Key::N);
        screen.settle();
        screen.type_text(words);
        screen.settle();
        assert!(
            shows(&screen, "Several steps"),
            "{words}: {:?}",
            screen.shown()
        );
    }
}

#[test]
fn the_list_asks_what_happens_and_has_the_fail_row_and_back_and_next() {
    let mut screen = list_with(Vec::new());
    for words in [
        "What happens when you press it?",
        "Each step waits for the one above it to finish.",
        "Steps, one after another",
        "Add a step",
        "If a step fails",
        "Stop",
        "Go on",
        "Stop: the steps after it do not run.",
        "Back",
        "Next",
        "No steps yet.",
        "Add a step first.",
    ] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
    screen.click_on("Go on");
    screen.settle();
    assert!(
        shows(&screen, "Go on: the steps after it still run."),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Back");
    screen.settle();
    assert!(
        shows(&screen, "What should your button do?"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn each_step_is_a_row_with_its_name_and_what_kind_it_is() {
    let screen = list_with(vec![
        open("OBS"),
        pause(3),
        volume(60),
        Step {
            name: "Scene one".into(),
            program: String::new(),
            action: Action::Keys {
                keys: vec!["ctrl".into(), "1".into()],
                to: None,
            },
        },
    ]);
    for words in [
        "Open OBS",
        "A program",
        "Wait 3 s",
        "A pause",
        "Volume 60%",
        "The sound of this PC",
        "Scene one",
        "Keys",
    ] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
}

#[test]
fn a_row_is_moved_by_its_grip_and_the_others_make_room() {
    let mut screen = list_with(vec![open("Alpha"), pause(1), volume(10)]);
    let from = box_of(&screen, "Move Open Alpha").center();
    let to = box_of(&screen, "Volume 10%");
    screen.drag_to(from, Pos2::new(from.x, to.center().y + 4.0));
    screen.drop_at(Pos2::new(from.x, to.center().y + 4.0));
    assert_eq!(
        names(&screen),
        ["Wait 1 s", "Volume 10%", "Open Alpha"],
        "{:?}",
        screen.shown()
    );
}

#[test]
fn alt_and_an_arrow_move_the_chosen_row_and_it_keeps_the_keyboard() {
    let mut screen = list_with(vec![open("Alpha"), pause(1), volume(10)]);
    tab_to_row(&mut screen, 0);
    screen.press_with(Key::ArrowDown, Modifiers::ALT);
    assert_eq!(names(&screen), ["Wait 1 s", "Open Alpha", "Volume 10%"]);
    screen.press_with(Key::ArrowDown, Modifiers::ALT);
    assert_eq!(names(&screen), ["Wait 1 s", "Volume 10%", "Open Alpha"]);
    screen.press_with(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(names(&screen), ["Wait 1 s", "Open Alpha", "Volume 10%"]);
    screen.press_with(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(names(&screen), ["Open Alpha", "Wait 1 s", "Volume 10%"]);
    screen.press_with(Key::ArrowUp, Modifiers::ALT);
    assert_eq!(
        names(&screen),
        ["Open Alpha", "Wait 1 s", "Volume 10%"],
        "the top stays the top"
    );
}

#[test]
fn x_removes_at_once_and_undo_puts_the_step_back_until_the_next_change() {
    let mut screen = list_with(vec![open("Alpha"), pause(1), volume(10)]);
    screen.click(box_of(&screen, "Remove Wait 1 s").center());
    screen.settle();
    assert_eq!(
        names(&screen),
        ["Open Alpha", "Volume 10%"],
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Undo"), "{:?}", screen.shown());
    screen.click_on("Undo");
    screen.settle();
    assert_eq!(names(&screen), ["Open Alpha", "Wait 1 s", "Volume 10%"]);
    assert!(!shows(&screen, "Undo"), "{:?}", screen.shown());

    screen.click(box_of(&screen, "Remove Wait 1 s").center());
    screen.settle();
    tab_to_row(&mut screen, 0);
    screen.press_with(Key::ArrowDown, Modifiers::ALT);
    assert!(
        !shows(&screen, "Undo"),
        "a change other than a removal ends Undo: {:?}",
        screen.shown()
    );
}

#[test]
fn twelve_steps_are_the_most_and_add_a_step_says_so() {
    let steps: Vec<Step> = (0..12).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    scroll_list_down(&mut screen);
    assert!(
        shows(&screen, "12 steps are the most."),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Add a step");
    screen.settle();
    assert_eq!(names(&screen).len(), 12);
    assert!(
        !shows(&screen, "Open something"),
        "no list opens: {:?}",
        screen.shown()
    );
}

#[test]
fn an_empty_list_says_so_and_next_waits_for_a_step() {
    let mut screen = list_with(Vec::new());
    assert!(shows(&screen, "No steps yet."), "{:?}", screen.shown());
    screen.click_on("Next");
    screen.settle();
    assert!(shows(&screen, "Add a step first."), "{:?}", screen.shown());
    assert!(
        matches!(
            screen.view.way.as_ref().map(|way| way.page().clone()),
            Some(crate::buttons::way::Page::Steps)
        ),
        "Next did not leave the list: {:?}",
        screen.shown()
    );
}

#[test]
fn back_and_next_stay_in_view_at_1200_by_760_and_1000_by_640() {
    for size in [(1200.0, 760.0), (1000.0, 640.0)] {
        let steps: Vec<Step> = (0..12).map(|index| pause(index + 1)).collect();
        let mut screen = list_with(steps);
        screen.size = eframe::egui::vec2(size.0, size.1);
        screen.settle();
        let page = Rect::from_min_size(Pos2::ZERO, screen.size);
        for words in ["Back", "Next", "Stop", "Go on"] {
            let at = screen.at(words);
            assert!(page.contains(at), "{words} at {at:?} is not in {size:?}");
        }
        let back = screen
            .words
            .iter()
            .find(|(text, _)| text == "Back")
            .map(|(_, rect)| *rect)
            .expect("Back");
        let stop = screen
            .words
            .iter()
            .find(|(text, _)| text == "Stop")
            .map(|(_, rect)| *rect)
            .expect("Stop");
        assert!(!back.intersects(stop), "Back and Stop overlap at {size:?}");
        assert!(
            back.bottom() <= size.1 && stop.bottom() < back.top(),
            "{size:?}"
        );
    }
}

#[test]
fn a_long_name_is_cut_with_an_ellipsis_and_its_x_stays_in_the_row() {
    let long = "A step with a name that is far longer than one row has room for at all";
    let screen = list_with(vec![Step {
        name: long.into(),
        program: String::new(),
        action: Action::Wait { seconds: 2 },
    }]);
    assert!(
        screen.words.iter().any(|(text, _)| text.ends_with('…')),
        "{:?}",
        screen.shown()
    );
    assert!(
        !shows(&screen, long),
        "the whole name is not drawn: {:?}",
        screen.shown()
    );
    let x = box_of(&screen, &format!("Remove {long}"));
    let row = box_of(&screen, long);
    assert!(row.contains(x.center()), "{x:?} is outside {row:?}");
}

/// The volume of the last step of the list, as its name says it.
pub(super) fn volume_of(screen: &Screen) -> u8 {
    names(screen)
        .last()
        .and_then(|name| {
            name.strip_prefix("Volume ")
                .and_then(|rest| rest.strip_suffix('%'))
                .and_then(|n| n.parse().ok())
        })
        .expect("the last step is a volume")
}

/// Opens "Add a step" on the list.
pub(super) fn add_a_step(screen: &mut Screen) {
    screen.click_on("Add a step");
    screen.settle();
}

#[test]
fn add_a_step_lists_the_five_kinds_with_their_words() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    for words in [
        "Open something",
        "A program, a website or a folder",
        "Press keys",
        "Keys for a program or the PC",
        "Set the volume",
        "Of this PC",
        "Wait",
        "A pause, in seconds",
        "Run a script",
        "A script on this PC",
    ] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
}

#[test]
fn a_program_step_is_made_on_the_open_page_and_lands_at_the_end_of_the_list() {
    let mut screen = list_with(vec![pause(1)]);
    add_a_step(&mut screen);
    screen.click_on("Open something");
    screen.settle();
    assert!(
        shows(&screen, "What should it open?"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Calculator");
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(names(&screen), ["Wait 1 s", "Open Calculator"]);
}

#[test]
fn a_website_step_is_made_on_the_websites_tab() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Websites");
    screen.settle();
    screen.click_on("YouTube");
    screen.settle();
    assert_eq!(names(&screen), ["Open youtube.com"], "{:?}", screen.shown());
}

#[test]
fn a_keys_step_is_recorded_on_the_keys_page() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Press keys");
    screen.settle();
    assert!(shows(&screen, "Press the keys now"), "{:?}", screen.shown());
    screen.press_with(Key::C, Modifiers::CTRL);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(names(&screen), ["Press Ctrl + C"], "{:?}", screen.shown());
}

#[test]
fn a_script_step_is_written_on_the_script_page() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Run a script");
    screen.settle();
    screen.type_text("echo hello");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert_eq!(names(&screen), ["Run a script"], "{:?}", screen.shown());
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn the_volume_and_the_wait_are_set_in_their_row() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Set the volume");
    screen.settle();
    assert_eq!(names(&screen), ["Volume 50%"], "{:?}", screen.shown());
    let slider = box_of(&screen, "Volume 50%");
    screen.click(slider.center());
    screen.settle();
    let start = volume_of(&screen);
    screen.press(Key::ArrowRight);
    assert_eq!(
        volume_of(&screen),
        start + 2,
        "an arrow moves it by two: {:?}",
        screen.shown()
    );
    screen.press(Key::ArrowLeft);
    screen.press(Key::ArrowLeft);
    assert_eq!(volume_of(&screen), start - 2, "{:?}", screen.shown());

    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    assert_eq!(names(&screen).last().map(String::as_str), Some("Wait 3 s"));
    screen.click_named("More", eframe::egui::Role::Button);
    screen.settle();
    assert_eq!(names(&screen).last().map(String::as_str), Some("Wait 4 s"));
    screen.click_named("Less", eframe::egui::Role::Button);
    screen.click_named("Less", eframe::egui::Role::Button);
    screen.settle();
    assert_eq!(names(&screen).last().map(String::as_str), Some("Wait 2 s"));
}

#[test]
fn a_click_on_a_program_step_opens_its_page_with_that_program_marked_now() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    screen.click_on("Open Calculator");
    screen.settle();
    assert!(
        shows(&screen, "What should it open?"),
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Now"), "{:?}", screen.shown());
    screen.click_on("Back");
    screen.settle();
    assert_eq!(names(&screen), ["Open Calculator"]);
}

#[test]
fn a_changed_step_keeps_its_place() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    screen.click_on("Open Calculator");
    screen.settle();
    screen.click_on("Browser");
    screen.settle();
    assert_eq!(
        names(&screen),
        ["Open Browser", "Wait 3 s"],
        "{:?}",
        screen.shown()
    );
}

#[test]
fn back_and_esc_from_a_step_page_go_to_the_list_and_leave_nothing() {
    let mut screen = list_with(vec![pause(2)]);
    add_a_step(&mut screen);
    screen.click_on("Open something");
    screen.settle();
    screen.press(Key::Escape);
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(names(&screen), ["Wait 2 s"]);
    add_a_step(&mut screen);
    screen.click_on("Press keys");
    screen.settle();
    screen.click_on("Back");
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(names(&screen), ["Wait 2 s"]);
}

#[test]
fn no_step_runs_while_it_is_made_or_changed() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    add_a_step(&mut screen);
    screen.click_on("Set the volume");
    screen.settle();
    assert!(screen.handles.service.catalog().runs.is_empty());
}

/// Tab until the widget `id` has the keyboard, within `presses` presses.
pub(super) fn tab_to(screen: &mut Screen, id: eframe::egui::Id, presses: usize) {
    for _ in 0..presses {
        if screen.ctx.memory(|memory| memory.focused()) == Some(id) {
            return;
        }
        screen.press(Key::Tab);
    }
    panic!("{id:?} is not reached: {:?}", screen.shown());
}

#[test]
fn enter_on_a_row_opens_its_page() {
    let mut screen = list_with(vec![open("Calculator")]);
    tab_to_row(&mut screen, 0);
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "What should it open?"),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn a_button_of_three_steps_is_made_by_the_keyboard_alone() {
    let mut screen = Screen::with(&[]);
    screen.press(Key::N);
    screen.settle();
    screen.type_text("several");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );

    // A program: "Add a step", then "Open something", then the program typed and taken.
    tab_to(&mut screen, steps::add_id(), 20);
    screen.press(Key::Enter);
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "What should it open?"),
        "{:?}",
        screen.shown()
    );
    screen.type_text("calc");
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(names(&screen), ["Open Calculator"], "{:?}", screen.shown());

    // A volume: "Add a step", down to "Set the volume", and Enter.
    tab_to(&mut screen, steps::add_id(), 20);
    screen.press(Key::Enter);
    screen.settle();
    screen.press(Key::ArrowDown);
    screen.press(Key::ArrowDown);
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(names(&screen).len(), 2, "{:?}", screen.shown());
    assert!(
        names(&screen)[1].starts_with("Volume "),
        "{:?}",
        names(&screen)
    );

    // A wait: "Add a step", down to "Wait", and Enter.
    tab_to(&mut screen, steps::add_id(), 20);
    screen.press(Key::Enter);
    screen.settle();
    for _ in 0..3 {
        screen.press(Key::ArrowDown);
    }
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(
        names(&screen).last().map(String::as_str),
        Some("Wait 3 s"),
        "{:?}",
        names(&screen)
    );

    // Next, then the button is added by its own key.
    tab_to(&mut screen, steps::next_id(), 60);
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        shows(&screen, "This is your button"),
        "{:?}",
        screen.shown()
    );
    screen.press(Key::Enter);
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"steps\""), "{text}");
    assert_eq!(text.matches("[[macros.step]]").count(), 3, "{text}");
    assert!(text.contains("label = \"Start Calculator\""), "{text}");
}

#[test]
fn back_from_the_script_page_and_esc_on_the_kind_list_stay_in_the_right_place() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    screen.click_on("Run a script");
    screen.settle();
    assert!(
        shows(&screen, "What should it run?"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Back");
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    assert!(names(&screen).is_empty());
    add_a_step(&mut screen);
    assert!(shows(&screen, "Press keys"), "{:?}", screen.shown());
    screen.press(Key::Escape);
    assert!(!shows(&screen, "Press keys"), "{:?}", screen.shown());
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
}

/// A click that arrives as press and release in one frame, as a fast mouse sends it, opens "Add a step"
/// on an empty list, as it does on a list with steps.
#[test]
fn add_a_step_opens_on_an_empty_list_when_press_and_release_share_a_frame() {
    use eframe::egui::{Event, Modifiers, PointerButton};
    for steps in [Vec::new(), (0..4).map(|index| pause(index + 1)).collect()] {
        let mut screen = list_with(steps);
        let at = screen.at("Add a step");
        screen.frame(vec![
            Event::PointerMoved(at),
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]);
        screen.settle();
        assert!(
            shows(&screen, "Open something"),
            "the list did not open: {:?}",
            screen.shown()
        );
    }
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

/// After "Add a step" is opened and closed by a press beside it, "Add a step" opens the list again.
#[test]
fn add_a_step_opens_again_after_a_press_beside_the_list_closed_it() {
    let mut screen = list_with(Vec::new());
    add_a_step(&mut screen);
    assert!(shows(&screen, "Open something"), "{:?}", screen.shown());
    let beside = eframe::egui::pos2(1000.0, 250.0);
    click_in_one_frame(&mut screen, beside);
    screen.settle();
    assert!(!shows(&screen, "Open something"), "{:?}", screen.shown());
    let add = screen.at("Add a step");
    click_in_one_frame(&mut screen, add);
    screen.settle();
    assert!(
        shows(&screen, "Open something"),
        "the list did not open again: {:?}",
        screen.shown()
    );
}

/// The list of "Add a step" is on top of the page where it is drawn, also when it opens for the second
/// time after the page was clicked, with the clicks sent as a fast mouse sends them.
#[test]
fn the_kinds_of_add_a_step_are_on_top_when_it_opens_again() {
    use eframe::egui::{Id, Order};
    let mut screen = list_with(Vec::new());
    let add = screen.at("Add a step");
    click_in_one_frame(&mut screen, add);
    screen.settle();
    let beside = eframe::egui::pos2(1000.0, 250.0);
    click_in_one_frame(&mut screen, beside);
    screen.settle();
    let add = screen.at("Add a step");
    click_in_one_frame(&mut screen, add);
    screen.settle();
    let kinds = Id::NULL.with("way-step-kinds");
    let sheet = Id::NULL.with("way-sheet");
    let order: Vec<_> = screen.ctx.memory(|memory| memory.layer_ids().collect());
    let at = |id: Id| {
        order
            .iter()
            .position(|layer| layer.id == id && layer.order == Order::Foreground)
    };
    let (kinds_at, sheet_at) = (at(kinds), at(sheet));
    assert!(
        kinds_at.is_some() && sheet_at.is_some() && kinds_at > sheet_at,
        "the kinds are not above the page: kinds {kinds_at:?}, page {sheet_at:?}, order {order:?}"
    );
}

/// A button of several steps is made in the colour of its card: blue, not the host's teal.
#[test]
fn a_button_of_several_steps_is_blue_like_its_card() {
    let mut screen = Screen::with(&[]);
    screen.press(Key::N);
    screen.settle();
    screen.click_on("Several steps");
    screen.settle();
    let made = screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.as_ref())
        .expect("the button is made");
    let blue = crate::buttons::choices::info(crate::buttons::choices::Choice::Steps).colour;
    assert_eq!(made.form.colour, blue);
}

/// The head of a row is its upper 64 points, open or not: the name and its line are one block centred in
/// it, the X stands in its middle, and the controls of an open row come under it.
#[test]
fn the_head_of_an_open_row_is_its_upper_row_height() {
    use eframe::egui::Role;
    for (kind, line) in [
        ("Set the volume", "The sound of this PC"),
        ("Wait", "A pause"),
    ] {
        let mut screen = list_with(Vec::new());
        add_a_step(&mut screen);
        screen.click_on(kind);
        screen.settle();
        let name = names(&screen).last().cloned().expect("a step is made");
        let card = screen
            .boxes
            .iter()
            .find(|(label, role, _)| *label == name && *role == Role::ListItem)
            .map(|(_, _, at)| *at)
            .expect("the row");
        let head_middle = card.top() + 32.0;
        let word = |text: &str| {
            screen
                .words
                .iter()
                .find(|(words, _)| words == text)
                .map(|(_, at)| *at)
                .unwrap_or_else(|| panic!("{text:?} is not shown"))
        };
        let (name_at, line_at) = (word(&name), word(line));
        let block_middle = (name_at.top() + line_at.bottom()) / 2.0;
        assert!(
            (block_middle - head_middle).abs() < 3.0,
            "{kind}: the name and line are centred at {block_middle}, the head's middle is {head_middle}, the row {card:?}"
        );
        let remove = screen
            .boxes
            .iter()
            .find(|(label, role, _)| *label == format!("Remove {name}") && *role == Role::Button)
            .map(|(_, _, at)| at.center().y)
            .expect("the X");
        assert!(
            (remove - head_middle).abs() < 3.0,
            "{kind}: the X is at {remove}, the head's middle is {head_middle}"
        );
    }
}

/// In a change, a button of several steps says "Done" on its list (it stores and closes), not "Next".
#[test]
fn a_change_of_several_steps_says_done() {
    let text = "[[macros]]\nid = \"long\"\nlabel = \"Long\"\ngroup = \"One\"\nkind = \"steps\"\n[[macros.step]]\nkind = \"wait\"\nseconds = 2\n\n";
    let mut screen = Screen::with_text(text);
    screen.click_on("Long");
    screen.settle();
    screen.click_on("Change");
    screen.settle();
    assert!(shows(&screen, "Done"), "{:?}", screen.shown());
    assert!(!shows(&screen, "Next"), "{:?}", screen.shown());
}

/// With four steps at 1000 by 640, "Add a step" stands under the list where scrolling does not move it:
/// it stays in view when the list is scrolled down, and "Undo" is beside it.
#[test]
fn add_a_step_stays_in_view_when_the_list_is_scrolled() {
    let steps: Vec<_> = (0..4).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    let before = screen.at("Add a step");
    let fail = screen.at("If a step fails");
    assert!(
        before.y < fail.y,
        "the add row is not above the fail row: {before:?} {fail:?}"
    );
    scroll_list_down(&mut screen);
    let after = screen.at("Add a step");
    assert!(
        (after.y - before.y).abs() < 1.0,
        "the add row moved with the list: {before:?} -> {after:?}"
    );
}

/// At 1000 by 640 the rows of a list keep room for two of them (144 points) between its heading and
/// "Add a step", so that a list is not one row and a half high.
#[test]
fn the_rows_keep_room_for_two_steps_at_1000_by_640() {
    let steps: Vec<_> = (0..4).map(|index| pause(index + 1)).collect();
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    let heading = screen
        .words
        .iter()
        .find(|(words, _)| words == "Steps, one after another")
        .map(|(_, at)| *at)
        .expect("the heading");
    let add = screen.at("Add a step");
    let room = add.y - heading.bottom();
    assert!(
        room >= 144.0,
        "the rows have {room} points, two steps need 144"
    );
}

/// A click on a wait's row opens its controls, at 1000 by 640 where the row is cut by the band.
#[test]
fn a_click_on_a_wait_row_opens_its_controls_at_1000_by_640() {
    let steps = vec![open("Notes"), pause(4), volume(40), pause(2)];
    let mut screen = list_with(steps);
    screen.size = eframe::egui::vec2(1000.0, 640.0);
    screen.settle();
    let at = screen.at("Wait 4 s");
    screen.click(eframe::egui::pos2(800.0, at.y + 2.0));
    screen.settle();
    assert!(
        shows(&screen, "More") || screen.names.iter().any(|(name, _)| name == "More"),
        "the wait's controls did not open: {:?}",
        screen.shown()
    );
}

/// The wait's minus is a plain bar drawn by the window, not the font's filled square: no glyph is painted
/// in its place, and the plus keeps its picture.
#[test]
fn the_wait_minus_is_a_plain_bar_and_not_a_square() {
    let mut screen = list_with(vec![pause(4)]);
    screen.click_on("Wait 4 s");
    screen.settle();
    let rect = |name: &str| {
        screen
            .boxes
            .iter()
            .find(|(label, role, _)| label == name && *role == eframe::egui::Role::Button)
            .map(|(_, _, at)| *at)
            .unwrap_or_else(|| panic!("{name} is not a button"))
    };
    let (minus, plus) = (rect("Less"), rect("More"));
    let glyph_in = |at: eframe::egui::Rect| {
        screen.words.iter().any(|(words, rect)| {
            at.contains_rect(*rect)
                && words
                    .chars()
                    .all(|c| ('\u{e000}'..='\u{f8ff}').contains(&c))
        })
    };
    assert!(
        !glyph_in(minus),
        "the minus is the font's square: {:?}",
        screen.words
    );
    assert!(glyph_in(plus), "the plus keeps its picture");
}

/// "Add a step" follows the rows while they are few: under "No steps yet." of an empty list, and under
/// the last row of two steps. Twelve steps fill the list, and it stays at the foot.
#[test]
fn add_a_step_follows_a_short_list_and_stays_at_the_foot_of_a_full_one() {
    let mut empty = list_with(Vec::new());
    empty.settle();
    let none = empty.at("No steps yet.");
    let add = empty.at("Add a step");
    assert!(
        add.y - none.y < 60.0,
        "the add button is {} below 'No steps yet.'",
        add.y - none.y
    );

    let mut two = list_with(vec![pause(1), pause(2)]);
    two.settle();
    let last = two.at("Wait 2 s");
    let add = two.at("Add a step");
    assert!(
        add.y > last.y && add.y - last.y < 110.0,
        "the add button is {} below the last row",
        add.y - last.y
    );

    let twelve: Vec<_> = (0..12).map(|index| pause(index + 1)).collect();
    let mut full = list_with(twelve);
    full.size = eframe::egui::vec2(1000.0, 640.0);
    full.settle();
    let add = full.at("Add a step");
    let fail = full.at("If a step fails");
    assert!(add.y < fail.y && fail.y - add.y < 120.0, "{add:?} {fail:?}");
}

/// Back from "This is your button" to the list of steps shows the list with its steps, not a blank page.
#[test]
fn back_from_the_last_page_shows_the_list_with_its_steps() {
    let mut screen = list_with(vec![pause(2)]);
    screen.click_on("Next");
    screen.settle();
    assert!(
        shows(&screen, "This is your button"),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Back");
    screen.settle();
    assert_eq!(names(&screen), ["Wait 2 s"], "{:?}", screen.shown());
}
