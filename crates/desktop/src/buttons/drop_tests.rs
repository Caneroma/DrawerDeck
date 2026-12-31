use std::path::PathBuf;

use deck_host::macros::MacroKind;
use eframe::egui::Key;

use super::*;
use crate::buttons::screen_tests::Screen;
use crate::buttons::way::open::{CHOOSE_TITLE, DROP_TITLE};

fn file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, "words").expect("written");
    path
}

fn let_go(screen: &mut Screen, files: Vec<PathBuf>) {
    screen.let_go = files;
    screen.settle();
}

#[test]
fn a_file_let_go_on_the_window_is_this_is_your_button_and_nothing_is_stored_yet() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut screen = Screen::with(&[("aa", "One")]);
    screen.held = vec![file(&dir, "start-claude.bat")];
    screen.settle();
    assert!(screen.find(OPEN_WORDS).is_some(), "{:?}", screen.shown());
    screen.held.clear();
    let second = file(&dir, "second.txt");
    let_go(&mut screen, vec![file(&dir, "start-claude.bat"), second]);
    let way = screen.view.way.as_ref().expect("the way");
    assert_eq!(way.page(), &Page::Last);
    let made = way.made.as_ref().expect("made");
    assert_eq!(
        (made.form.kind, made.form.label.as_str()),
        (MacroKind::Open, "Start claude")
    );
    assert_eq!(screen.handles.store.list().len(), 1);
}

#[test]
fn what_the_layer_says() {
    let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
    assert_eq!(layer_words(&paths(&["a.bat"])), OPEN_WORDS);
    assert_eq!(layer_words(&paths(&["a.Deck"])), DECK_WORDS);
    assert_eq!(layer_words(&paths(&["a.deck", "b"])), SEVERAL_WORDS);
}

#[test]
fn a_file_over_another_sheet_is_refused_and_nothing_is_lost() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut screen = Screen::with(&[("aa", "One")]);
    screen.press(Key::N);
    screen.type_text("youtube");
    screen.settle();
    let_go(&mut screen, vec![file(&dir, "a.bat")]);
    assert!(screen.find(REFUSED).is_some(), "{:?}", screen.shown());
    let way = screen.view.way.as_ref().expect("the sheet stays");
    assert_eq!(way.field.query, "youtube");
    assert!(way.made.is_none());

    // A change that is typed and not stored is in the way too.
    screen.view.way = None;
    screen.view.edit.dirty_at = Some(screen.time);
    assert!(!screen.view.takes_file(&dir.path().join("a.bat")));
}

#[test]
fn a_deck_file_is_added_as_ever() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("Mine.deck");
    std::fs::write(
        &path,
        "version = 1\nname = \"Mine\"\n\n[[macros]]\nid = \"l\"\nlabel = \"L\"\nkind = \"lock\"\n",
    )
    .expect("written");
    let mut screen = Screen::with(&[("aa", "One")]);
    let_go(&mut screen, vec![path]);
    assert!(screen.view.adding.is_some());
    assert!(screen.view.way.is_none());
}

#[test]
fn where_the_window_system_tells_nothing_of_dragged_files_nothing_speaks_of_dropping() {
    for (no_drop, title) in [(false, DROP_TITLE), (true, CHOOSE_TITLE)] {
        let mut screen = Screen::with(&[("aa", "One")]);
        screen.view.no_drop = no_drop;
        screen.press(Key::N);
        screen.click_on("Open something");
        screen.settle();
        screen.click_on("Files and scripts");
        screen.settle();
        assert!(screen.find(title).is_some(), "{:?}", screen.shown());
        assert_eq!(
            screen.shown().iter().any(|word| word.contains("Drop")),
            !no_drop
        );
    }
}
