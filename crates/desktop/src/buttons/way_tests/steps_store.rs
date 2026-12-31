//! A stored button of several steps that is changed as a list: a step's page answers only
//! that step (for a program, a website, a folder, keys and a script), an emptied list is not
//! stored, Esc does what Back does, and the X closes without storing.

use super::steps::{add_a_step, list_with, names, shows};
use super::*;
use eframe::egui::Role;

/// A stored button of six steps: a program, keys, a volume, a wait, a script and a website.
const SIX: &str = "[[macros]]\nid = \"routine\"\nlabel = \"Routine\"\ngroup = \"Buttons\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"obs\"\nprogram = \"OBS\"\n\n[[macros.step]]\nkind = \"keys\"\nkeys = [\"ctrl\", \"1\"]\n\n[[macros.step]]\nkind = \"volume\"\nvolume = 60\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 2\n\n[[macros.step]]\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo a\\n\"\n\n[[macros.step]]\nkind = \"open\"\nurl = \"https://example.com/a\"\n";

/// A stored button of one step, and of two.
const ONE: &str = "[[macros]]\nid = \"routine\"\nlabel = \"Routine\"\ngroup = \"Buttons\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"obs\"\nprogram = \"OBS\"\n";
const TWO: &str = "[[macros]]\nid = \"routine\"\nlabel = \"Routine\"\ngroup = \"Buttons\"\nkind = \"steps\"\n\n[[macros.step]]\nkind = \"open\"\ncommand = \"obs\"\nprogram = \"OBS\"\n\n[[macros.step]]\nkind = \"wait\"\nseconds = 2\n";

/// The column of the stored routine, with its list open from Change.
fn changing(toml: &str) -> Screen {
    let mut screen = written(toml);
    screen.click_on("Routine");
    screen.settle();
    let at = screen
        .words
        .iter()
        .filter(|(word, rect)| word == "Change" && rect.center().x > COLUMN)
        .map(|(_, rect)| rect.center())
        .next()
        .expect("the column has Change");
    screen.click(at);
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );
    screen
}

#[test]
fn a_page_answering_one_step_of_a_stored_list_changes_only_that_step() {
    let mut screen = changing(SIX);
    assert_eq!(names(&screen).len(), 6, "{:?}", names(&screen));

    screen.click_on("Open OBS");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    assert!(
        shows(&screen, "What happens when you press it?"),
        "{:?}",
        screen.shown()
    );

    screen.click_on("Press Ctrl + 1");
    screen.settle();
    screen.press_with(Key::C, Modifiers::CTRL);
    screen.click_on("Use these keys");
    screen.settle();

    screen.click_on("Run a script");
    screen.settle();
    screen.type_text("echo b");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();

    // The sixth row is below the rows' window: the list is scrolled to it, as a person does.
    screen.move_to(screen.at("Open OBS"));
    screen.frame(vec![eframe::egui::Event::MouseWheel {
        unit: eframe::egui::MouseWheelUnit::Point,
        delta: eframe::egui::vec2(0.0, -2000.0),
        phase: eframe::egui::TouchPhase::Move,
        source: eframe::egui::MouseWheelSource::Unknown,
        modifiers: eframe::egui::Modifiers::NONE,
    }]);
    screen.settle();
    screen.click_on("Open example.com");
    screen.settle();
    screen.click_on("Websites");
    screen.settle();
    screen.click_on("YouTube");
    screen.settle();

    assert_eq!(
        names(&screen),
        [
            "Open Calculator",
            "Press Ctrl + C",
            "Volume 60%",
            "Wait 2 s",
            "Run a script",
            "Open youtube.com"
        ],
        "{:?}",
        screen.shown()
    );
    screen.click_on("Done");
    screen.settle();
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 6, "{text}");
    assert!(text.contains("command = \"calc\""), "{text}");
    assert!(text.contains("keys = [\"ctrl\", \"c\"]"), "{text}");
    assert!(text.contains("volume = 60"), "{text}");
    assert!(text.contains("seconds = 2"), "{text}");
    assert!(text.contains("echo b"), "{text}");
    assert!(text.contains("youtube.com"), "{text}");
    assert!(!text.contains("command = \"obs\""), "{text}");
}

#[test]
fn a_folder_answered_in_a_stored_list_changes_only_its_row() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut screen = changing(TWO);
    screen.view.files = file_window(Ok(Some(dir.path().to_path_buf())));
    screen.click_on("Open OBS");
    screen.settle();
    screen.click_on("Files and scripts");
    screen.settle();
    screen.click_on("Choose a folder");
    answered(&mut screen);
    let folder = dir
        .path()
        .file_name()
        .expect("a name")
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        names(&screen)[0],
        format!("Open {folder}"),
        "{:?}",
        names(&screen)
    );
    assert_eq!(names(&screen)[1], "Wait 2 s");
    screen.click_on("Done");
    screen.settle();
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 2, "{text}");
    assert!(text.contains("seconds = 2"), "{text}");
}

#[test]
fn back_with_every_step_removed_stores_nothing_and_the_button_stays() {
    let mut screen = changing(ONE);
    screen.click(box_of_remove(&screen, "Open OBS"));
    screen.settle();
    assert!(names(&screen).is_empty(), "{:?}", screen.shown());
    screen.click_on("Back");
    screen.settle();
    assert!(
        screen.view.way.is_none(),
        "the sheet closes: {:?}",
        screen.shown()
    );
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 1, "{text}");
    assert!(text.contains("command = \"obs\""), "{text}");
}

#[test]
fn esc_on_a_changed_list_stores_it_as_back_does() {
    let mut screen = changing(TWO);
    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    screen.press(Key::Escape);
    screen.settle();
    assert!(screen.view.way.is_none(), "{:?}", screen.shown());
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 3, "{text}");
}

#[test]
fn the_x_closes_a_changed_list_without_storing_it() {
    let mut screen = changing(TWO);
    add_a_step(&mut screen);
    screen.click_on("Wait");
    screen.settle();
    screen.click_named("Close", Role::Button);
    screen.settle();
    assert!(screen.view.way.is_none(), "{:?}", screen.shown());
    let text = file(&screen);
    assert_eq!(text.matches("[[macros.step]]").count(), 2, "{text}");
}

/// The centre of the remove button of the row named `name`.
fn box_of_remove(screen: &Screen, name: &str) -> eframe::egui::Pos2 {
    let label = format!("Remove {name}");
    screen
        .boxes
        .iter()
        .find(|(text, _, _)| *text == label)
        .map(|(_, _, at)| at.center())
        .unwrap_or_else(|| panic!("{label:?} is not shown: {:?}", screen.names))
}

#[test]
fn an_answer_that_is_the_same_keeps_its_step_as_it_was_with_its_name() {
    let keys = deck_host::macros::steps::Step {
        name: "Scene one".into(),
        program: String::new(),
        action: deck_host::macros::steps::Action::Keys {
            keys: vec!["ctrl".into(), "1".into()],
            to: None,
        },
    };
    let mut screen = list_with(vec![keys]);
    screen.click_on("Scene one");
    screen.settle();
    screen.press_with(Key::Num1, Modifiers::CTRL);
    screen.click_on("Use these keys");
    screen.settle();
    assert_eq!(names(&screen), ["Scene one"], "{:?}", screen.shown());
    let calc = deck_host::macros::steps::Step {
        name: "Calc now".into(),
        program: "Calculator".into(),
        action: deck_host::macros::steps::Action::Open {
            command: "calc".into(),
            args: Vec::new(),
        },
    };
    let mut screen = list_with(vec![calc]);
    screen.click_on("Calc now");
    screen.settle();
    screen.click_on("Calculator");
    screen.settle();
    assert_eq!(names(&screen), ["Calc now"], "{:?}", screen.shown());
}
