//! A web app that a browser installed (YouTube, say) is a start of the browser
//! with an option that names the app. Its sound and its recordings come from the
//! browser's own processes, which carry no such option, so they can never be
//! told apart: for a volume or a mic, a web app stands for its browser.

use super::watch::linked_to;
use super::{Program, RunsAs, runs_as};

/// The options that make a start of a browser one web app.
const APP_OPTIONS: [&str; 3] = ["--app-id", "--app", "--profile-directory"];

/// What a browser's name starts and ends with that nobody says.
const MAKERS: [&str; 2] = ["Google ", "Microsoft "];
const KIND: &str = " Web Browser";

fn is_option(arg: &str, option: &str) -> bool {
    arg.strip_prefix(option)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
}

/// Whether these arguments start one web app.
pub fn is_web_app(args: &[String]) -> bool {
    args.iter()
        .any(|arg| is_option(arg, "--app-id") || is_option(arg, "--app"))
}

/// `args` without the options that only say which web app and which profile.
pub fn without_app(args: &[String]) -> Vec<String> {
    let mut left = Vec::new();
    let mut args = args.iter().peekable();
    while let Some(arg) = args.next() {
        let Some(option) = APP_OPTIONS.iter().find(|option| is_option(arg, option)) else {
            left.push(arg.clone());
            continue;
        };
        // Written apart from its value, the value goes with it.
        if arg == option {
            args.next_if(|value| !value.starts_with('-'));
        }
    }
    left
}

/// A browser is also started by its name with `-stable`, as its own menu entry
/// does, while a web app's entry may name it without: both are its processes.
fn add_channels(names: &mut Vec<String>) {
    for name in names.clone() {
        let other = match name.strip_suffix("-stable") {
            Some(short) => short.to_string(),
            None => format!("{name}-stable"),
        };
        if !names.contains(&other) {
            names.push(other);
        }
    }
}

/// How the processes are known that make the sound and the recordings of the
/// program `command` with `args`.
pub fn sound_runs_as(command: &str, args: &[String]) -> RunsAs {
    let own = without_app(args);
    let linked = linked_to(command);
    let mut runs = runs_as(command, &own, linked.as_deref());
    if own.len() != args.len() {
        add_channels(&mut runs.names);
    }
    runs
}

/// `known` for a mic: a web app's recordings are its browser's.
pub fn known_for_sound(command: &str, args: &[String], known: RunsAs) -> RunsAs {
    if without_app(args).len() == args.len() {
        known
    } else {
        sound_runs_as(command, args)
    }
}

/// The browser's name as a person says it: "Chrome".
fn short_name(name: &str) -> String {
    let name = MAKERS
        .iter()
        .find_map(|maker| name.strip_prefix(maker))
        .unwrap_or(name);
    name.strip_suffix(KIND).unwrap_or(name).to_string()
}

/// The program that a volume or a mic of `program` is for, when it is a web app:
/// its browser from `list`, under its short name. None for any other program,
/// and for a web app whose browser is not listed.
pub fn browser_of(program: &Program, list: &[Program]) -> Option<Program> {
    if !is_web_app(&program.args) {
        return None;
    }
    let mut own = program.runs_as.clone();
    add_channels(&mut own.names);
    let browser = list
        .iter()
        .filter(|other| !is_web_app(&other.args))
        .find(|other| match (&own.sandbox, &other.runs_as.sandbox) {
            (Some(one), Some(two)) => one == two,
            (None, None) => other.runs_as.names.iter().any(|n| own.names.contains(n)),
            _ => false,
        })?;
    Some(Program {
        name: short_name(&browser.name),
        ..browser.clone()
    })
}

#[cfg(test)]
#[path = "webapp_tests.rs"]
mod tests;
