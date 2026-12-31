//! A button's logo, frame by frame: what a new button is stored with, what an own picture or
//! colour clears, "Use its logo", and when a website is asked.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use deck_host::macros::MacroDefinition;
use deck_host::macros::registry::LookFrom;
use deck_host::programs::Program;
use deck_host::programs::logo::{Logo, logo_of_file};
use eframe::egui::{Key, Role};
use image::{Rgba, RgbaImage};

use super::super::screen_tests::Screen;
use super::super::tests::snapshot;
use super::Logos;
use crate::buttons::programs::Programs;

const DECK: &[(&str, &str)] = &[("aa", "One")];
const BLUE: [u8; 4] = [40, 100, 230, 255];

/// A drawn square as a program's picture file, and the logo the host reads from it.
fn square(dir: &Path) -> (Program, Logo) {
    let path = dir.join("paint.png");
    RgbaImage::from_pixel(64, 64, Rgba(BLUE))
        .save(&path)
        .expect("written");
    let logo = logo_of_file(&path).expect("a logo");
    let program = Program {
        name: "Paint".into(),
        command: "paint".into(),
        picture: Some(path),
        ..Program::default()
    };
    (program, logo)
}

/// A screen whose one program is "Paint", and whose websites answer `site`, counted.
fn screen(dir: &Path, site: bool) -> (Screen, Logo, Arc<AtomicUsize>) {
    let (program, logo) = square(dir);
    let mut screen = Screen::with(DECK);
    screen.view.programs = Programs::fixed(vec![program], Vec::new());
    let asked = Arc::new(AtomicUsize::new(0));
    let (count, answer) = (Arc::clone(&asked), site.then(|| logo.clone()));
    screen.view.programs.logos = Logos::with_fetch(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        answer.clone()
    });
    (screen, logo, asked)
}

/// Lets frames pass until `done`: the pictures are read on threads of their own.
fn until(screen: &mut Screen, done: impl Fn(&Screen) -> bool) {
    for _ in 0..400 {
        screen.frame(Vec::new());
        if done(screen) {
            screen.settle();
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{:?}", screen.shown());
}

fn newest(screen: &Screen) -> MacroDefinition {
    screen.handles.store.list().pop().expect("a button")
}

/// "New button", what is typed, and Enter on the first result.
fn make(screen: &mut Screen, typed: &str) {
    screen.press(Key::N);
    screen.type_text(typed);
    screen.settle();
    screen.press(Key::Enter);
    screen.settle();
}

#[test]
fn a_new_program_button_takes_the_logo_and_an_own_picture_or_colour_leaves_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut screen, logo, _) = screen(dir.path(), false);
    screen.size.y = 880.0;
    make(&mut screen, "paint");
    until(&mut screen, |s| s.find("Choose my own").is_some());
    screen.click_on("Add to my deck");
    screen.settle();

    let made = newest(&screen);
    assert_eq!(made.look_from, Some(LookFrom::Program));
    assert_eq!((made.icon.as_str(), made.color.as_str()), ("", logo.colour));
    assert!(made.site_icon.is_some());

    // A change of the name leaves the logo as it is.
    screen.view.edit.form.label = "Draw".into();
    let snap = snapshot(&screen.handles.store);
    screen.view.store_edit(&screen.handles.store, &snap);
    assert_eq!(newest(&screen).label, "Draw");
    assert_eq!(newest(&screen).look_from, Some(LookFrom::Program));

    // The column says where the look comes from, and opens today's rows on demand.
    until(&mut screen, |s| s.find("Choose my own").is_some());
    screen.click_on("Choose my own");
    screen.click_named("heart", Role::Button);
    screen.settle();
    let own = newest(&screen);
    assert_eq!((own.icon.as_str(), own.look_from), (":heart", None));
    assert_eq!(own.site_icon, None);

    until(&mut screen, |s| s.find("Use its logo").is_some());
    screen.click_on("Use its logo");
    until(&mut screen, |s| newest(s).look_from.is_some());
    let back = newest(&screen);
    assert_eq!((back.icon.as_str(), back.color.as_str()), ("", logo.colour));
    assert_eq!(back.site_icon, made.site_icon);
}

#[test]
fn a_colour_chosen_on_the_last_page_keeps_the_picture_and_is_not_refreshed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut screen, _, _) = screen(dir.path(), false);
    make(&mut screen, "paint");
    until(&mut screen, |s| s.find("Choose my own").is_some());
    screen.click_on("Choose my own");
    screen.click_named("Red", Role::Button);
    screen.settle();
    screen.click_on("Add to my deck");
    screen.settle();

    let made = newest(&screen);
    assert_eq!((made.icon.as_str(), made.look_from), ("", None));
    assert_eq!(made.color, "#FF7A66");
    assert!(made.site_icon.is_some());
}

#[test]
fn a_website_is_asked_once_and_only_after_it_is_chosen() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut screen, logo, asked) = screen(dir.path(), true);
    screen.press(Key::N);
    screen.type_text("example.org");
    screen.settle();
    assert_eq!(asked.load(Ordering::SeqCst), 0, "not while it is typed");

    screen.press(Key::Enter);
    until(&mut screen, |s| s.find("Choose my own").is_some());
    screen.click_on("Add to my deck");
    screen.settle();
    let made = newest(&screen);
    assert_eq!(made.look_from, Some(LookFrom::Site));
    assert_eq!((made.icon.as_str(), made.color.as_str()), ("", logo.colour));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_website_that_has_none_keeps_todays_picture_without_a_word() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut screen, _, asked) = screen(dir.path(), false);
    make(&mut screen, "example.org");
    until(&mut screen, |_| asked.load(Ordering::SeqCst) == 1);
    assert!(screen.find("Choose my own").is_none());
    screen.click_on("Add to my deck");
    screen.settle();
    let made = newest(&screen);
    assert_eq!((made.look_from, made.site_icon), (None, None));
    assert_eq!(made.icon, ":globe");
}

#[test]
fn a_stored_website_is_not_asked_until_use_its_logo_is_pressed() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (mut screen, _, asked) = screen(dir.path(), true);
    screen.size.y = 880.0;
    let mut site = newest(&screen);
    site.kind = deck_host::macros::MacroKind::Url;
    site.command.clear();
    site.url = "https://example.org".into();
    screen.handles.store.upsert(site).expect("stored");
    screen.settle();
    screen.view.chosen = Some(crate::buttons::model::Item::Stored("aa".into()));
    screen.settle();
    assert!(
        screen.find("Use its logo").is_some(),
        "{:?}",
        screen.shown()
    );
    assert_eq!(asked.load(Ordering::SeqCst), 0);

    screen.click_on("Use its logo");
    until(&mut screen, |s| newest(s).look_from.is_some());
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(newest(&screen).look_from, Some(LookFrom::Site));
}

/// A picture or colour changed in the column and not stored yet is not taken back by a logo.
#[test]
fn a_logo_that_comes_leaves_what_the_column_has_changed() {
    for colour_only in [false, true] {
        let dir = tempfile::tempdir().expect("temp dir");
        let (mut screen, logo, _) = screen(dir.path(), false);
        let mut button = newest(&screen);
        button.kind = deck_host::macros::MacroKind::Command;
        button.command = "paint".into();
        button.args.clear();
        screen.handles.store.upsert(button).expect("stored");
        screen.settle();
        screen.view.chosen = Some(crate::buttons::model::Item::Stored("aa".into()));
        screen.settle();
        if colour_only {
            screen.view.edit.form.colour = "#FF7A66".into();
        } else {
            screen.view.edit.form.icon = ":heart".into();
        }
        // A typed name holds the form: it is not read again from the store.
        screen.view.edit.dirty_at = Some(f64::MAX);
        let ctx = screen.ctx.clone();
        screen
            .view
            .want_logo(&ctx, &screen.handles.store, "aa", false);
        until(&mut screen, |s| newest(s).look_from.is_some());

        let form = &screen.view.edit.form;
        if colour_only {
            assert_eq!(form.colour, "#FF7A66");
            assert_eq!(form.icon, "");
            assert!(form.site_icon.is_some());
        } else {
            assert_eq!(form.icon, ":heart");
            assert_eq!(form.look_from, None);
        }
        assert_eq!(newest(&screen).color, logo.colour);
    }
}
