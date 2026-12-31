//! With made-up programs and drawn squares as their logos.

use std::path::Path;

use image::{ImageEncoder, Rgba, RgbaImage};

use super::*;
use crate::macros::{MacroRegistry, MacroService, MacroSettings, deck_file};

const CORAL: &str = "#FF7A66";
const BLUE: &str = "#74A8FF";

fn square(shade: u8, colour: &'static str) -> Logo {
    let picture = RgbaImage::from_pixel(8, 8, Rgba([shade, 0, 0, 255]));
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(picture.as_raw(), 8, 8, image::ExtendedColorType::Rgba8)
        .unwrap();
    Logo { png, colour }
}

fn program(command: &str, args: &[&str]) -> Program {
    Program {
        command: command.to_string(),
        args: args.iter().map(|arg| arg.to_string()).collect(),
        ..Program::default()
    }
}

fn store(dir: &Path, buttons: &str) -> MacroStore {
    let service = MacroService::with_icon_dir(
        MacroRegistry::from_toml(buttons).unwrap(),
        MacroSettings::default(),
        MacroService::new(
            MacroRegistry::from_toml("").unwrap(),
            MacroSettings::default(),
        )
        .actions(),
        dir.join("macro-icons"),
    );
    MacroStore::new(dir.join("macros.toml"), service)
}

fn button(id: &str, more: &str) -> String {
    format!("[[macros]]\nid = \"{id}\"\nlabel = \"{id}\"\n{more}\n")
}

fn get(store: &MacroStore, id: &str) -> MacroDefinition {
    store.list().into_iter().find(|d| d.id == id).unwrap()
}

#[test]
fn only_plain_buttons_and_program_logos_are_given_the_logo() {
    let dir = tempfile::tempdir().unwrap();
    let buttons = [
        button(
            "plain",
            "command = \"paint\"\nicon = \":app-window\"\ncolor = \"#52CDEB\"",
        ),
        button("bare", "command = \"paint\""),
        button("file", "kind = \"open\"\nfile = \"/opt/paint\""),
        button("icon", "command = \"paint\"\nicon = \":heart\""),
        button("colour", "command = \"paint\"\ncolor = \"#FF7A66\""),
        button("gone", "command = \"vanished\""),
        button("folder", "kind = \"open\"\nfile = \"/home/x/paint\""),
    ]
    .concat();
    let store = store(dir.path(), &buttons);
    let programs = [program("paint", &[]), program("/opt/paint", &[])];

    refresh(&store, &programs, |_| Some(square(200, BLUE)));

    for id in ["plain", "bare", "file"] {
        let now = get(&store, id);
        assert_eq!(now.look_from, Some(LookFrom::Program), "{id}");
        assert_eq!((now.icon.as_str(), now.color.as_str()), ("", BLUE), "{id}");
        assert!(now.site_icon.is_some(), "{id}");
    }
    for id in ["icon", "colour", "gone", "folder"] {
        let now = get(&store, id);
        assert_eq!((now.look_from, now.site_icon), (None, None), "{id}");
    }
    // Written and read back by the loader of the start.
    let read = MacroRegistry::load(&dir.path().join("macros.toml")).unwrap();
    assert_eq!(
        read.get("plain").unwrap().look_from,
        Some(LookFrom::Program)
    );
}

#[test]
fn the_picture_the_app_gave_for_a_kind_of_program_is_no_look_of_a_persons_own() {
    let dir = tempfile::tempdir().unwrap();
    let look = |id: &str, command: &str, icon: &str, colour: &str| {
        button(
            id,
            &format!("command = \"{command}\"\nicon = \":{icon}\"\ncolor = \"{colour}\""),
        )
    };
    let buttons = [
        look("given", "browser", "globe", "#52CDEB"),
        look("coloured", "browser", "globe", CORAL),
        look("music", "player", "globe", "#52CDEB"),
        look("star", "browser", "star", "#52CDEB"),
    ]
    .concat();
    let store = store(dir.path(), &buttons);
    let kind = |command: &str, category: &str| Program {
        categories: vec![category.to_string()],
        ..program(command, &[])
    };
    let programs = [kind("browser", "WebBrowser"), kind("player", "Music")];

    refresh(&store, &programs, |_| Some(square(200, BLUE)));

    assert_eq!(get(&store, "given").look_from, Some(LookFrom::Program));
    for id in ["coloured", "music", "star"] {
        assert_eq!(get(&store, id).look_from, None, "{id}");
    }
}

#[test]
fn an_unknown_word_for_where_a_look_is_from_is_read_as_none() {
    let registry = MacroRegistry::from_toml(&button(
        "paint",
        "command = \"paint\"\nsite_icon = \"0123456789abcdef\"\nlook_from = \"moon\"",
    ))
    .unwrap();
    assert_eq!(registry.get("paint").unwrap().look_from, None);
}

#[test]
fn a_changed_logo_is_stored_and_the_same_one_is_not_saved_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path(), &button("paint", "command = \"paint\""));
    let programs = [program("paint", &[])];
    refresh(&store, &programs, |_| Some(square(200, BLUE)));
    let first = get(&store, "paint").site_icon;
    // Each save writes the file anew.
    let file = dir.path().join("macros.toml");
    std::fs::remove_file(&file).unwrap();

    refresh(&store, &programs, |_| Some(square(200, BLUE)));
    assert!(!file.exists(), "nothing was new");

    refresh(&store, &programs, |_| Some(square(100, CORAL)));
    let now = get(&store, "paint");
    assert_ne!(now.site_icon, first);
    assert_eq!(now.color, CORAL);

    // The program is gone: the button keeps what it has.
    refresh(&store, &[], |_| Some(square(200, BLUE)));
    assert_eq!(get(&store, "paint"), now);
}

#[test]
fn a_form_that_was_open_does_not_bring_the_old_logo_back() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path(), &button("paint", "command = \"paint\""));
    store
        .set_logo("paint", &square(200, BLUE), LookFrom::Program)
        .unwrap();
    let open = get(&store, "paint");
    store
        .set_logo("paint", &square(100, CORAL), LookFrom::Program)
        .unwrap();
    let fresh = get(&store, "paint");

    let mut saved = open.clone();
    saved.label = "Painting".to_string();
    store.upsert(saved).unwrap();
    let now = get(&store, "paint");
    assert_eq!((now.site_icon, now.color), (fresh.site_icon, fresh.color));

    // An icon of the person's choice ends the logo and keeps their colour.
    let mut chosen = get(&store, "paint");
    chosen.icon = ":heart".to_string();
    chosen.color = BLUE.to_string();
    store.upsert(chosen).unwrap();
    let now = get(&store, "paint");
    assert_eq!((now.look_from, now.color.as_str()), (None, BLUE));
}

#[test]
fn a_deck_file_leaves_the_logo_out() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path(), &button("paint", "command = \"paint\""));
    store
        .set_logo("paint", &square(200, BLUE), LookFrom::Program)
        .unwrap();
    let text = deck_file::save(
        &deck_file::DeckFile {
            name: "Deck".to_string(),
            buttons: store.list(),
        },
        false,
    );
    assert!(
        !text.contains("look_from") && !text.contains("site_icon"),
        "{text}"
    );
}
