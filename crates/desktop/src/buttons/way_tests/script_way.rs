//! The script pages of the way and the path that stands in for a file window,
//! frame by frame: "What should it run?" with its editor, "Larger", a file
//! chosen, "Use this script"; the switch's scripts for on and for off; and
//! "Write where it is" where this PC has no file window. The PC's looks are fed
//! by hand, as the watch tests feed them.

use deck_host::macros::MacroKind;
use deck_host::programs::NoFileWindow;

use super::*;
use crate::buttons::way::Page;

const DECK: &[(&str, &str)] = &[("aa", "One"), ("bb", "One"), ("xx", "Two"), ("yy", "Three")];
const SCRIPT_TITLE: &str = "What should it run?";
const LAST_TITLE: &str = "This is your button";

fn way(screen: &Screen) -> &crate::buttons::way::Way {
    screen.view.way.as_ref().expect("the way is open")
}

/// The first page of a new button, then "Run a script".
fn run_a_script(screen: &mut Screen) {
    screen.press(Key::N);
    to_script_page(screen);
    assert!(screen.find(SCRIPT_TITLE).is_some(), "{:?}", screen.shown());
}

/// A file with `text` in a folder of its own.
fn file_with(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("sample.sh");
    std::fs::write(&path, text).expect("written");
    (dir, path)
}

/// Nothing is made before "Use this script", and with words it makes a script
/// button that needs its name, stored only by "Add to my deck".
#[test]
fn use_this_script_needs_words_and_makes_a_script_button_that_is_named_then_stored() {
    let mut screen = Screen::with(DECK);
    run_a_script(&mut screen);
    screen.click_on("Use this script");
    screen.settle();
    assert!(
        screen.find(SCRIPT_TITLE).is_some(),
        "a blank script is not used"
    );
    // The editor has the keyboard when its page opens; a press elsewhere (on the disabled button) takes it away.
    screen.click_on("# Each line is one step\nfirefox twitch.tv/your-name");
    screen.type_text("echo hello");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    let made = way(&screen).made.clone().expect("made");
    assert_eq!(made.form.kind, MacroKind::Script);
    assert_eq!(made.form.script, "echo hello");
    assert!(made.nameless, "a script is named by the person");
    assert!(
        screen.view.way.is_some(),
        "nothing is stored before Add to my deck"
    );
    screen.click_on("Add to my deck");
    screen.settle();
    assert!(screen.view.way.is_none());
    let stored = last(&screen);
    assert_eq!(stored.kind, MacroKind::Script);
    assert_eq!(stored.script, "echo hello");
}

/// "Larger" fills the page with the script; Esc closes it first, and only the
/// next Esc goes back to the first page.
#[test]
fn larger_fills_the_page_and_esc_closes_it_before_going_back() {
    let mut screen = Screen::with(DECK);
    run_a_script(&mut screen);
    screen.click_on("Larger");
    screen.settle();
    assert!(screen.find("Done").is_some(), "{:?}", screen.shown());
    assert!(way(&screen).script_large);
    screen.press(Key::Escape);
    screen.settle();
    assert!(!way(&screen).script_large, "Esc closes Larger");
    assert_eq!(way(&screen).page(), &Page::Script, "the page stays");
    screen.press(Key::Escape);
    screen.settle();
    assert!(
        screen.find("What should your button do?").is_some(),
        "{:?}",
        screen.shown()
    );
}

/// Only the script for off has "Choose a file instead": a button's own script is linked, not
/// copied. With a file window the text of the file fills that editor.
#[test]
fn a_file_chosen_in_the_window_fills_the_editor_of_the_script_for_off() {
    let (_dir, path) = file_with("echo from a file\n");
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Ok(Some(path)));
    run_a_script(&mut screen);
    assert!(screen.find("Choose a file instead").is_none());
    off_page(&mut screen);
    screen.click_on("Choose a file instead");
    answered(&mut screen);
    assert_eq!(way(&screen).off_script, "echo from a file\n");
    assert_eq!(way(&screen).page(), &Page::OffScript);
}

/// Without a file window, "Choose a file instead" asks for the path, and the
/// file it names fills the editor and brings the page back.
#[test]
fn without_a_file_window_the_path_of_a_script_fills_the_editor() {
    let (_dir, path) = file_with("echo by path\n");
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Err(NoFileWindow));
    run_a_script(&mut screen);
    off_page(&mut screen);
    screen.click_on("Choose a file instead");
    answered(&mut screen);
    assert!(
        screen.find("Write where the script is").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.type_text(path.to_str().expect("text"));
    screen.press(Key::Enter);
    screen.settle();
    assert_eq!(
        way(&screen).page(),
        &Page::OffScript,
        "back on the script page"
    );
    assert_eq!(way(&screen).off_script, "echo by path\n");
}

/// The page of the script for off, over the script page.
fn off_page(screen: &mut Screen) {
    let way = screen.view.way.as_mut().expect("the way is open");
    way.forward(Page::OffScript);
    screen.settle();
}

/// A program found by hand, with no file window: its path makes the button.
#[cfg(unix)]
#[test]
fn a_program_found_by_hand_without_a_file_window_is_made_from_its_path() {
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Err(NoFileWindow));
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Not in the list? Find it yourself");
    answered(&mut screen);
    assert!(
        screen.find("Write where the program is").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.type_text("/bin/sh");
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert!(
        way(&screen)
            .made
            .as_ref()
            .is_some_and(|made| made.form.program.contains("/bin/sh"))
    );
}

/// A folder found by hand, with no file window: its path makes the button, and
/// Esc on the path page goes back to the page that asked.
#[test]
fn a_folder_written_on_the_third_tab_is_made_from_its_path() {
    let dir = tempfile::tempdir().expect("temp dir");
    let folder = dir.path().join("Stories");
    std::fs::create_dir(&folder).expect("folder");
    let mut screen = Screen::with(DECK);
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Files and scripts");
    screen.settle();
    assert!(screen.find("Choose a folder").is_none(), "no window to ask");
    screen.click_on("/home/you/script.sh");
    screen.type_text(folder.to_str().expect("text"));
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    assert_eq!(
        way(&screen)
            .made
            .as_ref()
            .map(|made| made.form.label.clone()),
        Some("Stories".to_string())
    );
}

/// Waits, frame by frame, until `words` are shown.
#[cfg(unix)]
fn until_shown(screen: &mut Screen, words: &str) {
    for _ in 0..300 {
        screen.frame(Vec::new());
        if screen.find(words).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{words:?} did not show: {:?}", screen.shown());
}

/// Waits, frame by frame, until the first run of the list has ended.
#[cfg(unix)]
fn until_first_run_ended(screen: &mut Screen) {
    for _ in 0..300 {
        screen.frame(Vec::new());
        if screen
            .handles
            .service
            .catalog()
            .runs
            .first()
            .is_some_and(|run| run.state != deck_protocol::MacroRunState::Running as i32)
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the run did not end");
}

/// A script of the way that is tried: its page of the last step, with a runtime to run it on.
#[cfg(unix)]
fn tried_script(text: &str) -> (Screen, tokio::runtime::Runtime) {
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let mut screen = Screen::with(DECK);
    screen.runtime = Some(runtime.handle().clone());
    run_a_script(&mut screen);
    screen.click_on("# Each line is one step\nfirefox twitch.tv/your-name");
    screen.type_text(text);
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    (screen, runtime)
}

/// Whether the try says it is running: "Running" with the time it has run.
#[cfg(unix)]
fn running_words(screen: &Screen) -> bool {
    screen
        .shown()
        .iter()
        .any(|word| word.starts_with("Running "))
}

/// A tried script stands running with Stop in place of Try it; Stop ends it, and
/// the result says so.
#[cfg(unix)]
#[test]
fn a_tried_script_runs_with_stop_in_place_of_try_it_and_stop_ends_it() {
    let (mut screen, _runtime) = tried_script("sleep 20");
    screen.click_on("Try it");
    until_shown(&mut screen, "Stop");
    assert!(screen.find("Try it").is_none());
    assert!(running_words(&screen), "{:?}", screen.shown());
    screen.click_on("Stop");
    until_shown(&mut screen, "You stopped it.");
    assert!(screen.find("Try it").is_some() && screen.find("Stop").is_none());
    assert!(screen.handles.service.catalog().runs[0].stopped);
    assert!(screen.view.way.is_some(), "the way stays open");
}

/// Back from the last page ends a try that runs: nothing goes on after the page is left.
#[cfg(unix)]
#[test]
fn leaving_the_last_page_ends_a_tried_script() {
    let (mut screen, _runtime) = tried_script("sleep 20");
    screen.click_on("Try it");
    until_shown(&mut screen, "Stop");
    screen.press(Key::Escape);
    until_first_run_ended(&mut screen);
    assert!(screen.handles.service.catalog().runs[0].stopped);
    assert_eq!(way(&screen).page(), &Page::Script);
}

/// Closing the sheet ends a try that runs, and nothing is stored.
#[cfg(unix)]
#[test]
fn closing_the_sheet_ends_a_tried_script_and_stores_nothing() {
    let (mut screen, _runtime) = tried_script("sleep 20");
    let before = screen.handles.store.list().len();
    screen.click_on("Try it");
    until_shown(&mut screen, "Stop");
    screen.press(Key::Escape);
    screen.settle();
    screen.press(Key::Escape);
    screen.settle();
    screen.press(Key::Escape);
    screen.settle();
    assert!(screen.view.way.is_none(), "the sheet is closed");
    until_first_run_ended(&mut screen);
    assert!(screen.handles.service.catalog().runs[0].stopped);
    assert_eq!(screen.handles.store.list().len(), before);
}

/// A program chosen in the file window that cannot run says why on the path
/// page, where another path can be written; a path that can run is made into a button.
#[cfg(unix)]
#[test]
fn a_program_file_that_cannot_run_says_why_and_a_path_that_can_is_made() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("temp dir");
    let app = dir.path().join("Notes.AppImage");
    std::fs::write(&app, b"x").expect("write");
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Ok(Some(app.clone())));
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Not in the list? Find it yourself");
    answered(&mut screen);
    assert!(
        screen.find("Write where the program is").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen
            .shown()
            .iter()
            .any(|word| word.starts_with("This AppImage is not allowed")),
        "{:?}",
        screen.shown()
    );
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).expect("mode");
    screen.type_text(app.to_str().expect("text"));
    screen.press(Key::Enter);
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    let made = way(&screen).made.clone().expect("made");
    assert_eq!(made.form.label, "Notes");
    assert!(made.form.program.contains(app.to_str().expect("text")));
}

/// A path that is not whole is not taken: it says the path starts at the top of
/// the PC, and nothing is made until a whole one is written.
#[test]
fn a_relative_path_is_not_taken_and_says_it_must_be_whole() {
    let mut screen = Screen::with(DECK);
    screen.view.files = file_window(Err(NoFileWindow));
    screen.press(Key::N);
    screen.click_on("Open something");
    screen.settle();
    screen.click_on("Files and scripts");
    screen.settle();
    screen.click_on("Choose a folder");
    screen.settle();
    screen.type_text("relative/path");
    screen.press(Key::Enter);
    screen.settle();
    assert!(
        screen.find("Write where the folder is").is_some(),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen
            .shown()
            .iter()
            .any(|word| word.starts_with("Write the whole path")),
        "{:?}",
        screen.shown()
    );
    assert!(way(&screen).made.is_none());
    assert_eq!(screen.handles.store.list().len(), 4, "nothing is stored");
}

/// Typed letters go into the name of the made button while its field has the
/// keyboard: they are not sent to the search field, which the last page does not have.
#[test]
fn typing_goes_into_the_name_of_the_made_button_and_the_field_keeps_the_keyboard() {
    let mut screen = Screen::with(DECK);
    run_a_script(&mut screen);
    screen.click_on("# Each line is one step\nfirefox twitch.tv/your-name");
    screen.type_text("echo hello");
    screen.settle();
    screen.click_on("Use this script");
    screen.settle();
    assert!(screen.find(LAST_TITLE).is_some(), "{:?}", screen.shown());
    // The name is selected and ready to be typed over: the first letter replaces it.
    screen.type_text("Hi");
    screen.settle();
    assert_eq!(
        way(&screen)
            .made
            .as_ref()
            .map(|made| made.form.label.as_str()),
        Some("Hi"),
        "{:?}",
        screen.shown()
    );
    assert!(
        screen.text_field_has_the_keyboard(),
        "the name keeps the keyboard"
    );
    screen.type_text("!");
    screen.settle();
    assert_eq!(
        way(&screen)
            .made
            .as_ref()
            .map(|made| made.form.label.clone()),
        Some("Hi!".to_string())
    );
}

#[test]
fn the_keyboard_reaches_larger_change_and_use_this_script() {
    let mut screen = Screen::with(&[]);
    screen.press(Key::N);
    screen.type_text("run a script");
    screen.press(Key::Enter);
    screen.type_text("echo hello");
    screen.press(Key::Tab);
    assert_eq!(
        screen.ctx.memory(|m| m.focused()),
        Some(id("way-script-larger")),
        "Larger has the keyboard after the editor"
    );
    screen.press(Key::ArrowRight);
    assert_eq!(
        screen.ctx.memory(|m| m.focused()),
        Some(id("way-script-kind")),
        "the arrow goes to Change, the button that is drawn beside it"
    );
    screen.tab_to_within("way-script-use", 4);
}

/// "Link to the file" turns a script button into one that runs the file quietly, and keeps
/// what the person set; Undo gives the script back.
#[test]
fn link_to_the_file_keeps_everything_and_undo_gives_the_script_back() {
    let (_dir, path) = file_with("echo from a file\n");
    let toml = "[[macros]]\nid = \"s\"\nlabel = \"Deploy\"\ngroup = \"Buttons\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo mine\"\nicon = \":star\"\ncolor = \"#FF7A66\"\nconfirm = true\ntimeout_secs = 60\n\n[macros.place]\nsize = [2, 1]\n";
    let mut screen = written(toml);
    screen.view.files = file_window(Ok(Some(path.clone())));
    screen.click_on("Deploy");
    screen.settle();
    let before = screen.handles.store.list()[0].clone();
    screen.click_on("Link to the file");
    answered(&mut screen);
    let linked = screen.handles.store.list()[0].clone();
    assert_eq!(linked.kind, MacroKind::Open);
    assert!(linked.quiet);
    assert_eq!(std::path::Path::new(&linked.file), path);
    assert_eq!(linked.script, "");
    assert_eq!(
        (linked.id, linked.label, linked.icon, linked.color),
        (
            before.id.clone(),
            before.label.clone(),
            before.icon.clone(),
            before.color.clone()
        )
    );
    assert_eq!((linked.confirm, linked.timeout_secs), (true, 60));
    assert_eq!(linked.place, before.place);
    screen.click_on("Undo");
    screen.settle();
    assert_eq!(screen.handles.store.list()[0], before);
}

/// A script with an on and off wish has more than its file: it is not offered the link.
#[test]
fn a_script_that_shows_on_and_off_is_not_offered_the_link() {
    let toml = "[[macros]]\nid = \"s\"\nlabel = \"Deploy\"\ngroup = \"Buttons\"\nkind = \"script\"\ninterpreter = \"sh\"\nscript = \"echo mine\"\n\n[macros.switch]\nwhen = \"last_press\"\non = \"On\"\noff = \"Off\"\n";
    let mut screen = written(toml);
    screen.click_on("Deploy");
    screen.settle();
    assert!(
        screen.find("Link to the file").is_none(),
        "{:?}",
        screen.shown()
    );
}

/// The column of a button whose file is gone says so and takes another one.
#[test]
fn a_file_that_is_gone_is_chosen_again() {
    let (dir, path) = file_with("echo again\n");
    let gone = dir.path().join("moved.sh").display().to_string();
    let toml = format!(
        "[[macros]]\nid = \"o\"\nlabel = \"Mine\"\ngroup = \"Buttons\"\nkind = \"open\"\nfile = '{gone}'\nquiet = true\ntimeout_secs = 60\n"
    );
    let mut screen = written(&toml);
    screen.view.files = file_window(Ok(Some(path.clone())));
    screen.click_on("Mine");
    screen.settle();
    assert!(
        screen.find("This file is not where it was.").is_some(),
        "{:?}",
        screen.shown()
    );
    screen.click_on("Choose it again");
    answered(&mut screen);
    let now = screen.handles.store.list()[0].clone();
    assert_eq!(std::path::Path::new(&now.file), path);
    assert_eq!(
        (now.label.as_str(), now.quiet, now.timeout_secs),
        ("Mine", true, 60)
    );
}
