use std::path::{Path, PathBuf};

use deck_host::macros::MacroKind;

use super::*;
use crate::buttons::way::options::{Wish, wishes_of_at};
use crate::buttons::way::reach;

fn file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("written");
    path
}

fn quiet_offered(form: &MacroForm) -> bool {
    wishes_of_at(Choice::Open, form, reach::now()).contains(&Wish::Quiet)
}

#[test]
fn what_a_chosen_file_becomes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let open = |name: &str, bytes: &[u8]| {
        let path = file(dir.path(), name, bytes);
        let (choice, form) = made(&path, &[]).expect("a button");
        assert_eq!(choice, Choice::Open, "{name}");
        assert_eq!(form.kind, MacroKind::Open);
        assert_eq!(Path::new(&form.file), path, "the file itself, not a copy");
        *form
    };
    let script = open("start-claude.bat", b"words");
    assert_eq!(script.label, "Start claude");
    assert_eq!(
        (script.icon.as_str(), script.colour.as_str()),
        (":terminal-window", SWATCHES[5])
    );
    assert!(!script.quiet, "a double click runs it");
    assert_eq!(script.timeout, "0");
    for (name, icon, colour, quiet) in [
        ("tool.sh", ":terminal-window", SWATCHES[5], true),
        ("shortcut.lnk", ":terminal-window", SWATCHES[5], false),
        ("photo.PNG", ":image", SWATCHES[2], false),
        ("song.mp3", ":music-notes", SWATCHES[0], false),
        ("film.mp4", ":film-strip", SWATCHES[0], false),
        ("notes.txt", ":article", SWATCHES[6], false),
    ] {
        let form = open(name, b"words");
        assert_eq!(form.icon, icon, "{name}");
        assert_eq!(form.colour, colour, "{name}");
        assert_eq!(quiet_offered(&form), quiet, "{name}");
    }

    // A program of the list, a program file and a folder are buttons as before.
    let exe = file(dir.path(), "tool.desktop", b"[Desktop Entry]\nExec=x\n");
    assert_ne!(made(&exe, &[]).map(|made| made.0), Ok(Choice::Open));
    let folder = made(dir.path(), &[]).expect("a folder");
    assert_eq!(folder.0, Choice::Folder);
    let listed = file(dir.path(), "wrapper", b"#!/bin/sh\n");
    let programs = [Program {
        name: "Wrapped".to_string(),
        command: listed.to_string_lossy().into_owned(),
        ..Program::default()
    }];
    let (choice, form) = made(&listed, &programs).expect("a program");
    assert_eq!((choice, form.label.as_str()), (Choice::Program, "Wrapped"));

    assert!(made(&dir.path().join("gone.sh"), &[]).is_err());
    let long = dir.path().join("a".repeat(MAX_PATH_CHARS));
    assert_eq!(made(&long, &[]), Err("This file's name cannot be used."));
}

#[test]
fn a_file_of_the_other_system_or_on_another_computer_is_not_looked_at() {
    let other = if cfg!(windows) {
        "/invented/a.sh"
    } else {
        r"C:\invented\a.bat"
    };
    assert_eq!(
        look_now(other),
        Seen {
            gone: true,
            quiet_fits: false
        }
    );
    assert!(!look_now(r"\\pc\share\a.pdf").quiet_fits);
    assert_eq!(file_name(r"C:\Tools\start.bat"), "start.bat");
}

#[test]
fn a_time_limit_comes_and_goes_with_running_quietly() {
    let mut form = MacroForm::default();
    set_quiet(&mut form, true);
    assert_eq!((form.quiet, form.timeout.as_str()), (true, "300"));
    set_quiet(&mut form, false);
    assert_eq!((form.quiet, form.timeout.as_str()), (false, "0"));
}
