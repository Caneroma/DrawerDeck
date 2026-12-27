//! A button of several steps on the way's last page and in the column: "This is your
//! button" with its sentence and name, "Try it" that runs the steps as the PC does (with
//! Stop while they run, and the PC's words when one cannot work), the file after "Add to my
//! deck", and a stored button changed in its column. Everything is pretended: `Pretend`
//! runs no step, presses no key and opens no program.

use super::steps::{add_a_step, list_with, names, open, pause, shows, volume};
use super::*;
use deck_host::input::InputError;
use deck_host::macros::steps::{Action, Step};
use deck_host::macros::{Interpreter, MacroActions, MacroRegistry, MacroService, MacroSettings};
use deck_protocol::Modifier;
use std::sync::Arc;

/// Actions that pretend every step of a button of several steps.
struct Pretend;

impl MacroActions for Pretend {
    fn press_chord(&self, _: &[Modifier], _: &str) -> Result<(), InputError> {
        Ok(())
    }

    fn open_url_command(&self, _: &str) -> (String, Vec<String>) {
        ("true".to_string(), Vec::new())
    }

    fn pretend(&self) -> bool {
        true
    }

    fn keys_ready(&self) -> bool {
        true
    }
}

/// The window has a runtime that lives as long as the test, as the app's does.
pub(super) fn with_runtime(screen: &mut Screen) {
    let runtime = Box::leak(Box::new(tokio::runtime::Runtime::new().expect("runtime")));
    screen.runtime = Some(runtime.handle().clone());
}

/// The window's service pretends the steps, on a runtime that lives as long as the test.
pub(super) fn pretending(screen: &mut Screen) {
    with_runtime(screen);
    let registry = MacroRegistry::from_definitions(Vec::new()).expect("an empty registry");
    screen.handles.service =
        MacroService::with_actions(registry, MacroSettings::default(), Arc::new(Pretend));
}

/// The sentence of the last page, from its words in the order they are drawn (from "When" to its full stop).
fn said(screen: &Screen) -> String {
    let words: Vec<&str> = screen.words.iter().map(|(word, _)| word.as_str()).collect();
    let Some(start) = words.iter().position(|word| word.starts_with("When")) else {
        return String::new();
    };
    let end = words[start..]
        .iter()
        .position(|word| word.trim_end().ends_with('.'))
        .map_or(words.len(), |at| start + at + 1);
    words[start..end]
        .join(" ")
        .replace(" ,", ",")
        .replace(" .", ".")
        .replace("  ", " ")
        .replace("it,  ", "it, ")
}

/// Whether a line of the screen has `part` in it, as the window draws a line of words.
fn shows_part(screen: &Screen, part: &str) -> bool {
    screen.words.iter().any(|(word, _)| word.contains(part))
}

/// Clicks the first word in the column that reads `text`, at its centre.
fn click_column(screen: &mut Screen, text: &str) {
    let at = screen
        .words
        .iter()
        .filter(|(words, rect)| words == text && rect.center().x > COLUMN)
        .map(|(_, rect)| rect.center())
        .min_by(|a, b| a.y.partial_cmp(&b.y).expect("real"))
        .unwrap_or_else(|| panic!("{text:?} is not in the column: {:?}", screen.shown()));
    screen.click(at);
    screen.settle();
}

/// A stored button of two steps: it opens OBS and waits two seconds.
const ROUTINE: &str = "[[macros]]\nid = \"routine\"\nlabel = \"Routine\"\ngroup = \"Buttons\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"obs\"\nprogram = \"OBS\"\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 2\n";

fn made_label(screen: &Screen) -> String {
    screen
        .view
        .way
        .as_ref()
        .and_then(|way| way.made.as_ref())
        .map(|made| made.form.label.clone())
        .unwrap_or_default()
}

#[test]
fn this_is_your_button_says_what_the_steps_do_and_starts_with_its_name() {
    let mut screen = list_with(vec![open("OBS"), pause(2), volume(60)]);
    screen.click_on("Next");
    screen.settle();
    assert!(
        shows(&screen, "This is your button"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(
        said(&screen),
        "When you press it, OBS opens, then 2 more steps run, one after another.",
        "{:?}",
        screen.shown()
    );
    assert_eq!(made_label(&screen), "Start OBS");
    for words in ["Ask me first", "Try it", "Add to my deck"] {
        assert!(
            shows(&screen, words),
            "{words} is not shown: {:?}",
            screen.shown()
        );
    }
}

#[test]
fn the_sentence_names_a_first_step_of_each_kind() {
    let keys = Step {
        name: String::new(),
        program: String::new(),
        action: Action::Keys {
            keys: vec!["ctrl".into(), "f9".into()],
            to: None,
        },
    };
    let mut screen = list_with(vec![keys]);
    screen.click_on("Next");
    screen.settle();
    assert_eq!(
        said(&screen),
        "When you press it, it presses Ctrl + F9.",
        "{:?}",
        screen.shown()
    );
    let wait = pause(3);
    let mut screen = list_with(vec![wait]);
    screen.click_on("Next");
    screen.settle();
    assert_eq!(said(&screen), "When you press it, it waits 3 seconds.");
}

#[test]
fn try_it_runs_the_steps_and_shows_stop_and_each_state_while_they_run() {
    let mut screen = list_with(vec![open("OBS"), pause(1)]);
    pretending(&mut screen);
    screen.click_on("Next");
    screen.settle();
    screen.click_on("Try it");
    screen.settle();
    assert!(shows(&screen, "Stop"), "{:?}", screen.shown());
    assert!(shows(&screen, "Open OBS"), "{:?}", screen.shown());
    assert!(shows(&screen, "Wait 1 s"), "{:?}", screen.shown());
    assert!(shows(&screen, "Running"), "{:?}", screen.shown());
    assert_eq!(screen.handles.service.catalog().runs.len(), 1);
    screen.click_on("Stop");
    screen.settle();
    assert!(shows(&screen, "Try it"), "{:?}", screen.shown());
}

#[test]
fn a_try_that_cannot_work_says_the_pc_words_and_runs_nothing() {
    let step = Step {
        name: String::new(),
        program: "OBS".into(),
        action: Action::Open {
            command: "drawerdeck-no-such-program".into(),
            args: Vec::new(),
        },
    };
    let mut screen = list_with(vec![step]);
    with_runtime(&mut screen);
    screen.click_on("Next");
    screen.settle();
    screen.click_on("Try it");
    screen.settle();
    assert!(
        shows_part(&screen, "Not ready: OBS is not on this PC."),
        "{:?}",
        screen.shown()
    );
    assert!(screen.handles.service.catalog().runs.is_empty());
}

#[test]
fn add_to_my_deck_stores_the_steps_in_the_file() {
    let mut screen = list_with(vec![open("OBS"), pause(2)]);
    screen.click_on("Next");
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();
    let text = file(&screen);
    assert!(text.contains("kind = \"steps\""), "{text}");
    assert_eq!(text.matches("[[macros.step]]").count(), 2, "{text}");
    assert!(
        text.contains("command = \"OBS\"") || text.contains("command = \"obs\""),
        "{text}"
    );
    assert!(text.contains("seconds = 2"), "{text}");
    assert!(text.contains("label = \"Start OBS\""), "{text}");
}

#[test]
fn a_script_step_is_named_by_its_kind_and_its_text_is_never_on_screen() {
    let script = Step {
        name: String::new(),
        program: String::new(),
        action: Action::Script {
            interpreter: Interpreter::Sh,
            script: "echo drawerdeck-secret-words\n".into(),
        },
    };
    let mut screen = list_with(vec![script]);
    assert!(shows(&screen, "Run a script"), "{:?}", screen.shown());
    assert!(
        !screen.shown().iter().any(|word| word.contains("secret")),
        "{:?}",
        screen.shown()
    );
    assert!(
        !screen
            .boxes
            .iter()
            .any(|(label, _, _)| label.contains("secret")),
        "the script's text is in a name"
    );
    screen.click_on("Next");
    screen.settle();
    assert!(
        !screen.shown().iter().any(|word| word.contains("secret")),
        "{:?}",
        screen.shown()
    );
}

#[test]
fn a_stored_button_of_steps_is_changed_in_its_column_and_stored_when_the_list_is_left() {
    let mut screen = written(ROUTINE);
    screen.click_on("Routine");
    screen.settle();
    click_column(&mut screen, "Change");
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    assert_eq!(names(&screen), ["Open OBS", "Wait 2 s"]);
    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    screen.click_on("Back");
    screen.settle();
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 3, "{text}");
    assert!(text.contains("seconds = 2"), "{text}");
    assert!(text.contains("seconds = 3"), "{text}");
}

#[test]
fn a_stored_button_of_steps_left_unchanged_keeps_its_steps() {
    let mut screen = written(ROUTINE);
    screen.click_on("Routine");
    screen.settle();
    click_column(&mut screen, "Change");
    screen.click_on("Back");
    screen.settle();
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 2, "{text}");
    assert!(text.contains("command = \"obs\""), "{text}");
    assert!(text.contains("seconds = 2"), "{text}");
}

#[test]
fn the_column_try_it_runs_a_stored_button_of_steps() {
    let mut screen = written(ROUTINE);
    pretending(&mut screen);
    screen
        .handles
        .service
        .replace_registry(MacroRegistry::from_toml(ROUTINE).expect("the routine"));
    screen.click_on("Routine");
    screen.settle();
    click_column(&mut screen, "Try it");
    assert_eq!(
        screen.handles.service.catalog().runs.len(),
        1,
        "{:?}",
        screen.shown()
    );
    assert!(shows(&screen, "Stop"), "{:?}", screen.shown());
}

/// A try's rows: the step's name and its state stand on one line, centred on the same middle.
#[test]
fn a_try_row_has_its_name_and_its_state_on_one_line() {
    let mut screen = list_with(vec![open("OBS"), pause(1)]);
    pretending(&mut screen);
    screen.click_on("Next");
    screen.settle();
    screen.click_on("Try it");
    screen.settle();
    // "Wait 1 s" is the second row: its state is the state word nearest to its line.
    let name = screen.at("Wait 1 s");
    let state = screen
        .words
        .iter()
        .filter(|(words, _)| ["Running", "Not run", "Done", "Failed"].contains(&words.as_str()))
        .map(|(_, at)| at.center())
        .min_by(|a, b| (a.y - name.y).abs().total_cmp(&(b.y - name.y).abs()))
        .expect("the state of the step");
    assert!(
        (name.y - state.y).abs() < 1.0,
        "the name is at {} and the state at {}: not on one line",
        name.y,
        state.y
    );
}
