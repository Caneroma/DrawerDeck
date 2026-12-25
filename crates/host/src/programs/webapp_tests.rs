//! A web app stands for its browser where sound is concerned. Invented apps only.

use super::{browser_of, is_web_app, short_name, sound_runs_as, without_app};
use crate::programs::{Program, runs_as};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

fn program(name: &str, command: &str, args: &[&str], resolved: Option<&str>) -> Program {
    let args = words(args);
    Program {
        name: name.to_string(),
        command: command.to_string(),
        runs_as: runs_as(command, &args, resolved),
        args,
        ..Program::default()
    }
}

#[test]
fn the_options_that_name_a_web_app_and_its_profile_do_not_count() {
    let args = words(&[
        "--profile-directory=Default",
        "--app-id",
        "abcdef",
        "--app=https://example.org",
        "--incognito",
        "--apps",
    ]);
    assert_eq!(without_app(&args), words(&["--incognito", "--apps"]));
    assert!(is_web_app(&args));
    assert!(!is_web_app(&words(&["--profile-directory=Work", "--apps"])));
}

#[test]
fn a_web_app_s_sound_is_known_by_its_browser_however_the_browser_was_started() {
    let found = sound_runs_as(
        "/opt/made-up/made-browser",
        &words(&["--profile-directory=Default", "--app-id=abc"]),
    );
    assert_eq!(found.names, ["made-browser", "made-browser-stable"]);
    assert!(found.needs.is_empty(), "{found:?}");
    // Any other program keeps its arguments.
    let plain = sound_runs_as("/usr/bin/made-up", &words(&["--url", "--"]));
    assert_eq!(plain.needs, ["--url", "--"]);
}

#[test]
fn a_web_app_stands_for_its_browser_under_the_browser_s_short_name() {
    let app = program(
        "Videos",
        "/opt/made/made-browser",
        &["--profile-directory=Default", "--app-id=abc"],
        None,
    );
    let list = [
        program("Other", "other", &[], None),
        app.clone(),
        program(
            "Google Made",
            "/usr/bin/made-browser-stable",
            &[],
            Some("made-browser"),
        ),
    ];
    let browser = browser_of(&app, &list).expect("the browser");
    assert_eq!(browser.name, "Made");
    assert_eq!(browser.command, "/usr/bin/made-browser-stable");
    assert_eq!(browser_of(&list[2], &list), None);
    assert_eq!(browser_of(&app, &list[..2]), None);
}

#[test]
fn a_sandboxed_web_app_stands_for_the_browser_of_its_sandbox() {
    let app = program(
        "Videos",
        "/usr/bin/flatpak",
        &["run", "org.example.Browser", "--app-id=abc"],
        None,
    );
    let list = [program(
        "Example Web Browser",
        "/usr/bin/flatpak",
        &["run", "org.example.Browser"],
        None,
    )];
    assert_eq!(browser_of(&app, &list).expect("browser").name, "Example");
}

#[test]
fn a_browser_is_named_as_it_is_said() {
    assert_eq!(short_name("Google Chrome"), "Chrome");
    assert_eq!(short_name("Microsoft Edge"), "Edge");
    assert_eq!(short_name("Brave Web Browser"), "Brave");
    assert_eq!(short_name("Chromium"), "Chromium");
}
