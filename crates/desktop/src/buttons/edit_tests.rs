//! What the Edit button column writes, and when, against a real store in a
//! temporary folder: a half state is not written, a complete one is, a new
//! button takes its place on its page, and a button moved to another page goes
//! last there while the window follows it.

use deck_host::macros::MacroStore;
use deck_host::macros::registry::MacroKind;
#[cfg(unix)]
use deck_host::macros::{MacroRegistry, MacroService, MacroSettings};

use super::ButtonsView;
use super::edit::Touch;
use super::edit_model::Outcome;
use super::model::Item;
use super::tests::{ids, snapshot, store_with, view_of};
use crate::macros::model::MacroForm;
use crate::macros::ops;

/// Reads button `id` into the column, as a click on it does.
fn choose(view: &mut ButtonsView, store: &MacroStore, item: Item) {
    let snap = snapshot(store);
    view.chosen = Some(item.clone());
    view.edit.load(Some(item), &snap);
}

fn store_now(view: &mut ButtonsView, store: &MacroStore) {
    let snap = snapshot(store);
    view.store_edit(store, &snap);
}

#[test]
fn an_empty_program_is_not_written_and_a_program_is_written_at_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));

    view.edit.form.program = String::new();
    store_now(&mut view, &store);
    assert_eq!(
        store.list()[0].command,
        "prog",
        "nothing is written for an empty program"
    );
    assert_eq!(
        view.edit.note.as_deref(),
        Some("Not saved: choose a program first.")
    );
    assert_eq!(view.edit.saved_at, None);

    view.edit.form.program = "firefox".into();
    store_now(&mut view, &store);
    assert_eq!(store.list()[0].command, "firefox");
    assert_eq!(view.edit.note, None);
    assert!(view.edit.saved_at.is_some(), "Saved shows after a write");
}

#[test]
fn a_half_web_address_waits_and_a_whole_one_is_stored_with_its_scheme() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));

    view.edit.form.kind = MacroKind::Url;
    view.edit.form.url = "https://".into();
    store_now(&mut view, &store);
    assert_eq!(
        store.list()[0].kind,
        MacroKind::Command,
        "the stored kind stays"
    );
    assert_eq!(
        view.edit.note.as_deref(),
        Some("Not saved: this is not a web address.")
    );

    view.edit.form.url = "youtube.com".into();
    store_now(&mut view, &store);
    assert_eq!(store.list()[0].kind, MacroKind::Url);
    assert_eq!(store.list()[0].url, "https://youtube.com");
}

#[test]
fn moving_a_button_to_another_page_puts_it_last_there_and_the_window_follows() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(
        dir.path(),
        &[("a", "Tests"), ("b", "Second group"), ("c", "Tests")],
    );
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));

    view.move_edit_to_page(&store, &snapshot(&store), "Second group");
    assert_eq!(
        ids(&store),
        ["b", "a", "c"],
        "the second page's buttons stay together, a last"
    );
    let moved = store
        .list()
        .into_iter()
        .find(|d| d.id == "a")
        .expect("a is stored");
    assert_eq!(moved.group, "Second group");
    assert_eq!(view.open.as_deref(), Some("Second group"));
    assert_eq!(
        view.chosen,
        Some(Item::Stored("a".into())),
        "the moved button stays chosen"
    );
}

/// Makes button `a` a website button with the address `typed`, and stores it.
fn website_of(view: &mut ButtonsView, store: &MacroStore, typed: &str) {
    choose(view, store, Item::Stored("a".into()));
    view.edit.form.kind = MacroKind::Url;
    view.edit.form.url = typed.into();
    store_now(view, store);
}

#[test]
fn a_typed_website_stays_as_typed_after_it_is_stored_with_its_scheme() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    website_of(&mut view, &store, "youtube.com");
    assert_eq!(store.list()[0].url, "https://youtube.com");
    assert_eq!(
        view.edit.form.url, "youtube.com",
        "the field keeps what was typed while the button is chosen"
    );

    store_now(&mut view, &store);
    assert_eq!(store.list()[0].url, "https://youtube.com");
    assert_eq!(view.edit.form.url, "youtube.com");
}

#[test]
fn a_website_typed_with_its_https_stays_as_typed_and_is_stored_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    website_of(&mut view, &store, "https://youtube.com");
    assert_eq!(view.edit.form.url, "https://youtube.com");
    assert_eq!(store.list()[0].url, "https://youtube.com");
}

#[test]
fn a_stored_website_is_shown_without_https_and_storing_it_untouched_keeps_the_address() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    website_of(&mut view, &store, "youtube.com");

    choose(&mut view, &store, Item::Stored("a".into()));
    assert_eq!(
        view.edit.form.url, "youtube.com",
        "shown as typed, without https://"
    );
    store_now(&mut view, &store);
    assert_eq!(
        store.list()[0].url,
        "https://youtube.com",
        "the same address is stored"
    );
}

#[test]
fn a_stored_http_website_is_shown_whole() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    website_of(&mut view, &store, "http://localhost:3000");

    choose(&mut view, &store, Item::Stored("a".into()));
    assert_eq!(view.edit.form.url, "http://localhost:3000");
    store_now(&mut view, &store);
    assert_eq!(store.list()[0].url, "http://localhost:3000");
}

#[test]
fn a_typed_name_and_program_stay_as_typed_after_a_save() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));
    view.edit.form.label = "Browser".into();
    view.edit.form.program = "Firefox".into();
    store_now(&mut view, &store);
    assert_eq!(view.edit.form.label, "Browser");
    assert_eq!(view.edit.form.program, "Firefox");
}

#[test]
fn a_stored_button_changed_elsewhere_is_not_read_again_while_a_field_is_typed_in() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));
    view.edit.form.label = "Typed name".into();

    let mut changed = MacroForm::from_definition(&store.list()[0]);
    changed.label = "Stored name".into();
    let defs = store.list();
    ops::save(&store, &changed, &defs).expect("the change is stored");

    let snap = snapshot(&store);
    view.edit_follow(&store, &snap, true);
    assert_eq!(
        view.edit.form.label, "Typed name",
        "the field keeps what is typed while it has the focus"
    );
    view.edit_follow(&store, &snap, false);
    assert_eq!(
        view.edit.form.label, "Stored name",
        "read again once nothing is typed"
    );
}

#[test]
fn a_change_takes_away_the_result_of_an_earlier_try_and_the_question_and_not_ready_box() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));
    let snap = snapshot(&store);

    let shown = |view: &mut ButtonsView| {
        view.edit.refused = Some(Outcome::NotReady {
            reason: "Choose a program first.".into(),
        });
        view.edit.run_id = Some("run-1".into());
        view.edit.what_said = true;
        view.edit.asking = true;
    };
    shown(&mut view);
    view.apply_touch(
        &store,
        &snap,
        Touch {
            typed: true,
            ..Touch::default()
        },
    );
    assert_eq!(view.edit.refused, None, "typing takes the box away");
    assert_eq!(view.edit.run_id, None);
    assert!(!view.edit.what_said && !view.edit.asking);

    shown(&mut view);
    view.apply_touch(
        &store,
        &snap,
        Touch {
            now: true,
            ..Touch::default()
        },
    );
    assert_eq!(view.edit.refused, None, "a choice takes the box away");
    assert_eq!(view.edit.run_id, None);

    shown(&mut view);
    view.apply_touch(
        &store,
        &snap,
        Touch {
            left: true,
            ..Touch::default()
        },
    );
    assert!(
        view.edit.refused.is_some(),
        "leaving a field alone keeps the result"
    );
}

#[test]
fn the_deck_shows_the_name_picture_and_colour_being_changed_before_they_are_stored() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = store_with(dir.path(), &[("a", "Tests")]);
    let mut view = view_of(&store);
    choose(&mut view, &store, Item::Stored("a".into()));

    view.edit.form.label = "Mute mic".into();
    view.edit.form.icon = ":heart".into();
    view.edit.form.colour = "#4FD69A".into();
    let look = super::deck::look_for(&view, &snapshot(&store), &Item::Stored("a".into()));
    assert_eq!(look.name, "Mute mic");
    assert_eq!(look.picture, "heart");
    assert_eq!(look.tint, super::deck::tint_of("#4FD69A"));
    assert_ne!(
        store.list()[0].label,
        "Mute mic",
        "the store has not changed yet"
    );
}

/// A press of Try it while the program from the last one is still open.
#[cfg(unix)]
#[test]
fn trying_a_program_that_is_open_says_it_is_open() {
    let dir = tempfile::tempdir().expect("temp dir");
    let registry = MacroRegistry::from_toml(
        "[[macros]]\nid = \"a\"\nlabel = \"a\"\ncommand = \"sleep\"\nargs = [\"2\"]\n",
    )
    .expect("valid buttons");
    let service = MacroService::new(registry, MacroSettings::default());
    let handles = crate::host::MacroHandles {
        store: std::sync::Arc::new(MacroStore::new(
            dir.path().join("macros.toml"),
            service.clone(),
        )),
        service,
    };
    let runtime = tokio::runtime::Runtime::new().expect("runtime");
    let mut view = view_of(&handles.store);
    choose(&mut view, &handles.store, Item::Stored("a".into()));

    for _ in 0..2 {
        view.run_edit(
            &handles,
            Some(runtime.handle()),
            &eframe::egui::Context::default(),
        );
        let mut snap = snapshot(&handles.store);
        snap.runs = handles.service.catalog().runs;
        assert!(matches!(
            view.current_outcome(&snap),
            Some(Outcome::Open { .. })
        ));
        // The column is read again, as after looking at another button.
        view.edit.run_id = None;
    }
    assert_eq!(handles.service.catalog().runs.len(), 1, "no second copy");
}
