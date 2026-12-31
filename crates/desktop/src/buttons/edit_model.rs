//! The rules of the column of a button, with no drawing: what a missing field says, the interpreter a script looks like,
//! the time limits a script can have, what a try shows, and the keys a person records.

use deck_host::macros::program_keys;
use deck_host::macros::script::Interpreter;
use deck_host::macros::{KeysTo, OfMic};
use deck_host::programs::Program;
use deck_protocol::{MacroRun, MacroRunState};
use eframe::egui::{Event, Key, Modifiers};

use super::choices;
use crate::macros::model::{Field, FieldError};

/// The media keys, as the host names them, with the words people know them by
/// and their pictures.
pub const MEDIA_KEYS: [(&str, &str, &str); 7] = [
    ("play_pause", "Play or pause", "play"),
    ("next_track", "Next", "skip-forward"),
    ("prev_track", "Previous", "skip-back"),
    ("volume_up", "Louder", "speaker-high"),
    ("volume_down", "Quieter", "speaker-low"),
    ("mute", "Sound off", "speaker-slash"),
    ("stop_media", "Stop", "stop-circle"),
];

/// The word on the cap of a key.
pub fn cap_words(key: &str) -> String {
    MEDIA_KEYS
        .iter()
        .find(|(name, _, _)| *name == key)
        .map_or_else(
            || capitalized(&crate::macros::keys_view::key_label(key)),
            |(_, words, _)| (*words).to_string(),
        )
}

/// A key's name as it stands on a keyboard: "Space", "F5".
fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The time limits a script can have, in seconds; 0 is never, the usual one.
pub const STOP_AFTER: [u64; 5] = [0, 30, 60, 300, 3600];

/// How a time limit reads: "30 seconds", "1 minute", "5 minutes", "1 hour", "2 hours".
pub fn stop_name(seconds: u64) -> String {
    let plural = |n: u64, word: &str| {
        if n == 1 {
            format!("1 {word}")
        } else {
            format!("{n} {word}s")
        }
    };
    if seconds == 0 {
        "Never".to_string()
    } else if seconds >= 3600 && seconds.is_multiple_of(3600) {
        plural(seconds / 3600, "hour")
    } else if seconds >= 60 && seconds.is_multiple_of(60) {
        plural(seconds / 60, "minute")
    } else {
        plural(seconds, "second")
    }
}

/// The name a person reads for an interpreter.
pub fn interpreter_name(interpreter: Interpreter) -> &'static str {
    match interpreter {
        Interpreter::Sh => "Shell",
        Interpreter::Bash => "Bash",
        Interpreter::Python => "Python",
        Interpreter::Powershell => "PowerShell",
        Interpreter::Cmd => "Batch",
        Interpreter::Autohotkey => "AutoHotkey",
        Interpreter::Node => "Node",
    }
}

/// An ES module import from a package or file: `import x from '...'`.
fn is_js_import(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("import ") && (line.contains(" from '") || line.contains(" from \""))
}

/// The interpreter a script most likely is: its first line decides when it
/// names one (a `#!` line, or a `@echo`, `#Requires AutoHotkey`), then the words
/// the first lines use. Shell is the fallback.
pub fn looks_like(script: &str) -> Interpreter {
    let first = script.lines().map(str::trim).find(|line| !line.is_empty());
    let Some(first) = first else {
        return Interpreter::Sh;
    };
    let lower = first.to_ascii_lowercase();
    if let Some(shebang) = lower.strip_prefix("#!") {
        return if shebang.contains("python") {
            Interpreter::Python
        } else if shebang.contains("bash") {
            Interpreter::Bash
        } else if shebang.contains("pwsh") || shebang.contains("powershell") {
            Interpreter::Powershell
        } else if shebang
            .split(|c: char| c == '/' || c.is_whitespace())
            .any(|word| word == "node")
        {
            Interpreter::Node
        } else {
            Interpreter::Sh
        };
    }
    let body = script.to_ascii_lowercase();
    if lower.starts_with("@echo") || lower.starts_with("echo off") || body.contains("%~") {
        Interpreter::Cmd
    } else if lower.starts_with("#requires autohotkey") || lower.starts_with("#singleinstance") {
        Interpreter::Autohotkey
    } else if body.contains("require(")
        || body.contains("console.log(")
        || script.lines().any(is_js_import)
    {
        Interpreter::Node
    } else if body.contains("write-host") || body.contains("get-") || lower.starts_with("param(") {
        Interpreter::Powershell
    } else if lower.starts_with("import ")
        || lower.starts_with("from ")
        || lower.starts_with("def ")
        || body.contains("print(")
    {
        Interpreter::Python
    } else {
        Interpreter::Sh
    }
}

/// The group a page is stored under: the page "Buttons" has no group.
pub fn group_of_page(page: &str) -> String {
    if page == crate::buttons::model::UNGROUPED_PAGE {
        String::new()
    } else {
        page.to_string()
    }
}

/// The plain sentence for a switch that is not ready, from the host's message
/// for it. None for any other message.
pub fn switch_reason(message: &str) -> Option<&'static str> {
    if message.contains("switch.when") {
        Some("choose when it is on first.")
    } else if message.contains("switch.off_command") {
        Some("choose the program for off first.")
    } else if message.contains("switch.off_") {
        Some("finish the press for off first.")
    } else if message.contains("switch.command") || message.contains("not the name of a program") {
        Some("choose a program first.")
    } else if message.contains("switch.script") {
        Some("write the check first.")
    } else if message.contains("switch.on") || message.contains("switch.off") {
        Some("a word is at most 24 letters, in one line.")
    } else {
        None
    }
}

/// The plain reason a field is not ready, given the validation errors. A first
/// error about a missing program, address, key or script gets the short sentence
/// the column shows; any other error is shown as it is.
pub fn missing_reason(errors: &[FieldError]) -> Option<String> {
    let first = errors.first()?;
    if let Some(reason) = switch_reason(&first.message) {
        return Some(reason.to_string());
    }
    Some(match first.field {
        Field::Program if first.message == "Choose a program to run" => {
            "choose a program first.".to_string()
        }
        Field::Url if first.message == "Give the button a web address" => {
            "write a web address first.".to_string()
        }
        Field::Url => "this is not a web address.".to_string(),
        Field::Hotkey => "press the keys first.".to_string(),
        Field::Script if first.message == "Write the script this button runs" => {
            "write the script first.".to_string()
        }
        Field::Label => "give it a name first.".to_string(),
        _ => first.message.clone(),
    })
}

/// The line under the field: "Not on your phone yet: ..." for a new button,
/// "Not saved: ..." for one that was stored before.
pub fn note_for(reason: &str, stored: bool) -> String {
    if stored {
        format!("Not saved: {reason}")
    } else {
        format!("Not on your phone yet: {reason}")
    }
}

/// The chord one frame's events record, for "Press keys". Ctrl+C, Ctrl+X and
/// Ctrl+V arrive as copy, cut and paste events, which carry no modifiers, so the
/// modifiers held in the frame (`held`) are added to them: Shift stays part of
/// the chord. With nothing to paste, Ctrl+V sends no event when pressed; a
/// plain V is recorded at its press, so a release of V still seen while recording
/// is that Ctrl+V. Escape is never a chord: it cancels the recording.
pub fn chord_from_events(events: &[Event], held: Modifiers) -> Option<Vec<String>> {
    for event in events {
        match event {
            Event::Copy => return clipboard_chord(Key::C, held),
            Event::Cut => return clipboard_chord(Key::X, held),
            Event::Paste(_) | Event::PasteImage(_) => return clipboard_chord(Key::V, held),
            Event::Key {
                key: Key::V,
                pressed: false,
                modifiers,
                ..
            } => {
                let both = Modifiers {
                    shift: held.shift || modifiers.shift,
                    alt: held.alt || modifiers.alt,
                    ..held
                };
                return clipboard_chord(Key::V, both);
            }
            Event::Key {
                key: Key::Escape, ..
            } => return None,
            _ => {}
        }
    }
    crate::macros::hotkey::capture(events)
}

/// Ctrl with `key`, and the other modifiers that are held.
fn clipboard_chord(key: Key, held: Modifiers) -> Option<Vec<String>> {
    crate::macros::hotkey::chord(key, Modifiers { ctrl: true, ..held })
}

/// The first letter of a sentence in capitals, the rest as it is: "write a program first." reads "Write a program first.".
pub fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What the column shows for a try: the running time, the result, or why it
/// could not be tried.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Running {
        elapsed: String,
    },
    /// A program that is open now.
    Open {
        elapsed: String,
    },
    Worked {
        took: String,
    },
    /// A person ended it.
    Stopped,
    Failed {
        reason: String,
        help: String,
    },
    NotReady {
        reason: String,
    },
}

/// What a folder button shows for its outcome: the opener's failure is said as
/// the folder not opening, because the opener's own code says nothing to a person.
/// Other buttons keep their outcome.
pub fn folder_outcome(outcome: Outcome, folder: bool) -> Outcome {
    match outcome {
        Outcome::Failed { .. } if folder => Outcome::Failed {
            reason: "The folder or file did not open.".to_string(),
            help: "Is it still there? Choose it again.".to_string(),
        },
        outcome => outcome,
    }
}

/// What a failed run says, in the phone's words (`web/public/js/deck/model.js`, `FAULTS`):
/// the word on the key, the sentence and what to do. A test holds the two together.
pub struct Fault {
    pub word: String,
    pub line: String,
    pub todo: String,
}

/// The entries of the phone's `FAULTS` the window shows: a run that took too long, then one for
/// each `RunFault` in its order. A stop with a fault says `text`, which has the number.
const TIMED_OUT: [&str; 3] = [
    "Took too long",
    "It took too long.",
    "Give it more time on the PC: Your Decks, {name}.",
];
const FAULTS: [[&str; 3]; 6] = [
    [
        "Not found",
        "The file is not where it was.",
        "On the PC, choose the file again: Your Decks, {name}, Change.",
    ],
    [
        "Not installed",
        "The program is not on the PC.",
        "Install it again, or choose another one on the PC: Your Decks, {name}, Change.",
    ],
    [
        "Needs {needs}",
        "{needs} is not on the PC.",
        "Install {needs} on the PC, then press again.",
    ],
    [
        "No folder",
        "Its folder is not where it was.",
        "On the PC, choose the folder again: Your Decks, {name}, Change.",
    ],
    [
        "Not allowed",
        "The PC did not let it start.",
        "Try it on the PC with a double click. If it asks for an administrator, a button cannot start it.",
    ],
    [
        "Failed",
        "It started and then stopped with fault {exit_code}.",
        "Look at it on the PC: Your Decks, {name}, Try it.",
    ],
];
const ENDED_PLAIN: &str = "It started and then stopped with a fault.";

/// The words of a run that failed with a fault or took too long; none for any other.
pub fn fault_of(run: &MacroRun) -> Option<Fault> {
    let [word, mut line, todo] = if run.state == MacroRunState::TimedOut as i32 {
        TIMED_OUT
    } else if run.state == MacroRunState::Failed as i32 && !run.stopped {
        *usize::try_from(run.fault)
            .ok()
            .and_then(|fault| fault.checked_sub(1))
            .and_then(|at| FAULTS.get(at))?
    } else {
        return None;
    };
    if run.exit_code.is_none() && line.contains("{exit_code}") {
        line = ENDED_PLAIN;
    }
    Some(fault_words(word, line, todo, run))
}

fn fault_words(word: &str, line: &str, todo: &str, run: &MacroRun) -> Fault {
    let fill = |text: &str| {
        let name = Some(run.macro_label.as_str()).filter(|name| !name.is_empty());
        let needs = Some(run.needs.as_str()).filter(|needs| !needs.is_empty());
        text.replace("{needs}", needs.unwrap_or("a script program"))
            .replace(
                "{exit_code}",
                &run.exit_code
                    .map_or_else(String::new, |code| code.to_string()),
            )
            // Last: a button's name is the person's own text.
            .replace("{name}", name.unwrap_or("this button"))
    };
    Fault {
        word: fill(word),
        line: fill(line),
        todo: fill(todo),
    }
}

/// The heading above an outcome.
pub fn heading(outcome: &Outcome) -> &'static str {
    match outcome {
        Outcome::Running { .. } => "Running",
        Outcome::Open { .. } => "It is open.",
        Outcome::Worked { .. } => "It worked.",
        Outcome::Stopped => "You stopped it.",
        Outcome::Failed { .. } => "It did not work.",
        Outcome::NotReady { .. } => "Not ready yet.",
    }
}

/// "Took 2 seconds.", "Took 1 second.", or "Took less than a second.".
pub fn took_words(millis: u64) -> String {
    match millis / 1000 {
        0 => "Took less than a second.".to_string(),
        1 => "Took 1 second.".to_string(),
        n => format!("Took {n} seconds."),
    }
}

/// A program that was open this long was used, not only started.
const WAS_OPEN_MS: u64 = 5_000;

/// The outcome of run `run` at `now` (milliseconds since the Unix epoch).
/// `program` is true for a button that opens a program.
pub fn outcome_of(run: &MacroRun, now: u64, program: bool) -> Outcome {
    let state = run.state;
    if state == MacroRunState::Running as i32 {
        let elapsed = crate::buttons::model::elapsed_label(now.saturating_sub(run.started_at_ms));
        return if program {
            Outcome::Open { elapsed }
        } else {
            Outcome::Running { elapsed }
        };
    }
    if run.stopped {
        return Outcome::Stopped;
    }
    if state == MacroRunState::Succeeded as i32 {
        let lasted = run.finished_at_ms.saturating_sub(run.started_at_ms);
        let took = if program && lasted >= WAS_OPEN_MS {
            format!("Open for {}.", crate::buttons::model::elapsed_label(lasted))
        } else {
            took_words(lasted)
        };
        return Outcome::Worked { took };
    }
    if let Some(fault) = fault_of(run) {
        return Outcome::Failed {
            reason: fault.line,
            help: fault.todo,
        };
    }
    if run.error.starts_with("failed to start") {
        return Outcome::Failed {
            reason: "Not installed on this PC.".to_string(),
            help: "Choose it again with Choose, or install it first.".to_string(),
        };
    }
    let reason = match run.error.strip_prefix("exited with code ") {
        Some(code) => format!("The program stopped with an error, code {code}."),
        None if run.error.is_empty() => "Something went wrong.".to_string(),
        None => run.error.clone(),
    };
    let help = if program {
        "Choose the program again, or see what is opened with it."
    } else {
        "See What it said for the last lines."
    };
    Outcome::Failed {
        reason,
        help: help.to_string(),
    }
}

/// The last `count` lines of `text`, for "What it said".
pub fn last_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join("\n")
}

/// What the column says of a stored mic of one program, from the reading of its
/// recordings: "Discord is not using the mic now." when it is read and records
/// nothing, "Couldn't look at the mic on this PC." when the recordings cannot be
/// read. A mixed or a live reading, or none yet, says nothing here. None as well
/// for a button that is not a mic of one program.
pub fn mic_note(of: Option<&KeysTo>, mic: Option<OfMic>, programs: &[Program]) -> Option<String> {
    let of = of?;
    match mic? {
        OfMic::Not => Some(format!(
            "{} is not using the mic now.",
            super::way::sentence::named_program(of, programs)
        )),
        OfMic::Unreadable => Some("Couldn't look at the mic on this PC.".to_string()),
        OfMic::Live | OfMic::Muted | OfMic::Mixed => None,
    }
}

/// The line a try adds after "It worked." for a mic of one program: the press is
/// kept for the program's next call when the program is not recording now. Every
/// place that shows a try's result takes its words from here. None otherwise.
pub fn next_call_line(outcome: &Outcome, mic: Option<OfMic>) -> Option<&'static str> {
    match (outcome, mic) {
        (Outcome::Worked { .. }, Some(OfMic::Not)) => Some("It counts from the next call on."),
        _ => None,
    }
}

/// A failure of a keys button that presses in one program, said on the PC by the
/// program's name: "Chat Room is not open." The name is the list's, else the file
/// name's. The phone is told the same failure without the name (`NOT_OPEN`).
pub fn named_failure(outcome: Outcome, to: Option<&KeysTo>, programs: &[Program]) -> Outcome {
    let Some(to) = to else {
        return outcome;
    };
    match outcome {
        Outcome::Failed { reason, help } if reason == program_keys::NOT_OPEN => {
            let reason = match choices::match_program(programs, &to.command, &to.args) {
                Some((at, _)) => format!("{} is not open.", programs[at].name),
                None => program_keys::named_not_open(&to.command),
            };
            Outcome::Failed { reason, help }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros::model::FieldError;
    use eframe::egui::Modifiers;

    #[test]
    fn a_folder_whose_opener_fails_says_the_folder_did_not_open_and_hides_the_opener_code() {
        let opener_failed = Outcome::Failed {
            reason: "The opener exited with code 3.".to_string(),
            help: "Look at the log.".to_string(),
        };
        assert_eq!(
            folder_outcome(opener_failed.clone(), true),
            Outcome::Failed {
                reason: "The folder or file did not open.".to_string(),
                help: "Is it still there? Choose it again.".to_string(),
            }
        );
        assert_eq!(folder_outcome(opener_failed.clone(), false), opener_failed);
        let worked = Outcome::Worked {
            took: "0:01".to_string(),
        };
        assert_eq!(folder_outcome(worked.clone(), true), worked);
    }

    fn run(state: MacroRunState, started: u64, finished: u64, error: &str) -> MacroRun {
        MacroRun {
            run_id: "r".into(),
            macro_id: "m".into(),
            macro_label: "M".into(),
            state: state as i32,
            exit_code: None,
            started_at_ms: started,
            finished_at_ms: finished,
            output_tail: String::new(),
            error: error.into(),
            ..MacroRun::default()
        }
    }

    #[test]
    fn stop_after_names_read_as_people_say_them() {
        assert_eq!(stop_name(30), "30 seconds");
        assert_eq!(stop_name(60), "1 minute");
        assert_eq!(stop_name(300), "5 minutes");
        assert_eq!(stop_name(3600), "1 hour");
        assert_eq!(stop_name(7200), "2 hours");
        assert_eq!(stop_name(90), "90 seconds");
        assert_eq!(stop_name(45), "45 seconds");
        assert_eq!(STOP_AFTER, [0, 30, 60, 300, 3600]);
    }

    #[test]
    fn every_media_key_is_one_the_host_presses_and_has_a_picture() {
        for (key, _, picture) in MEDIA_KEYS {
            assert!(deck_host::input::validate_key(key), "{key}");
            assert!(crate::look::icons::glyph(picture).is_some(), "{picture}");
        }
    }

    #[test]
    fn a_media_key_alone_is_named_as_people_know_it() {
        assert_eq!(cap_words("play_pause"), "Play or pause");
        assert_eq!(cap_words("mute"), "Sound off");
        assert_eq!(cap_words("ctrl"), "Ctrl");
        assert_eq!(cap_words("c"), "C");
        assert_eq!(cap_words("space"), "Space");
        assert_eq!(cap_words("f5"), "F5");
    }

    #[test]
    fn a_script_looks_like_the_language_its_first_line_or_words_show() {
        assert_eq!(
            looks_like("#!/usr/bin/env python3\nprint(1)"),
            Interpreter::Python
        );
        assert_eq!(looks_like("#!/bin/bash\necho hi"), Interpreter::Bash);
        assert_eq!(
            looks_like("#!/usr/bin/env node\nconsole.log(1)"),
            Interpreter::Node
        );
        assert_eq!(looks_like("#!/usr/bin/node\nrun()"), Interpreter::Node);
        assert_eq!(
            looks_like("const fs = require('fs');\nfs.readFileSync('a')"),
            Interpreter::Node
        );
        assert_eq!(
            looks_like("import fs from 'fs';\nconsole.log(1)"),
            Interpreter::Node
        );
        assert_eq!(looks_like("import os\nprint(os.name)"), Interpreter::Python);
        assert_eq!(looks_like("print('hi')"), Interpreter::Python);
        assert_eq!(looks_like("@echo off\ndir"), Interpreter::Cmd);
        assert_eq!(
            looks_like("Get-ChildItem | Write-Host"),
            Interpreter::Powershell
        );
        assert_eq!(
            looks_like("#Requires AutoHotkey v2.0\nSend \"a\""),
            Interpreter::Autohotkey
        );
        assert_eq!(looks_like("firefox twitch.tv/your-name"), Interpreter::Sh);
        assert_eq!(looks_like("   \n"), Interpreter::Sh);
    }

    #[test]
    fn a_missing_field_says_what_is_missing_for_a_new_button_and_a_stored_one() {
        let program = [FieldError {
            field: Field::Program,
            message: "Choose a program to run".into(),
        }];
        let reason = missing_reason(&program).expect("a reason");
        assert_eq!(reason, "choose a program first.");
        assert_eq!(
            note_for(&reason, false),
            "Not on your phone yet: choose a program first."
        );
        let empty = [FieldError {
            field: Field::Url,
            message: "Give the button a web address".into(),
        }];
        assert_eq!(
            missing_reason(&empty).as_deref(),
            Some("write a web address first.")
        );
        let address = [FieldError {
            field: Field::Url,
            message: "Web links must start with http:// or https://".into(),
        }];
        let reason = missing_reason(&address).expect("a reason");
        assert_eq!(
            note_for(&reason, true),
            "Not saved: this is not a web address."
        );
        assert_eq!(missing_reason(&[]), None);
    }

    #[test]
    fn copy_cut_and_paste_are_recorded_as_ctrl_c_x_and_v() {
        assert_eq!(
            chord_from_events(&[Event::Copy], Modifiers::NONE),
            Some(vec!["ctrl".into(), "c".into()])
        );
        assert_eq!(
            chord_from_events(&[Event::Cut], Modifiers::NONE),
            Some(vec!["ctrl".into(), "x".into()])
        );
        assert_eq!(
            chord_from_events(&[Event::Paste("text".into())], Modifiers::NONE),
            Some(vec!["ctrl".into(), "v".into()])
        );
    }

    #[test]
    fn ctrl_v_is_recorded_when_the_clipboard_is_empty_and_only_its_release_arrives() {
        // Ctrl may already be up again when the release of V arrives.
        for modifiers in [Modifiers::COMMAND, Modifiers::NONE] {
            let release = Event::Key {
                key: Key::V,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers,
            };
            assert_eq!(
                chord_from_events(&[release], Modifiers::NONE),
                Some(vec!["ctrl".into(), "v".into()])
            );
        }
    }

    #[test]
    fn ctrl_shift_c_keeps_the_shift_whatever_event_egui_sends() {
        let shift = Modifiers {
            ctrl: true,
            command: true,
            shift: true,
            ..Modifiers::NONE
        };
        // Shift stops egui from sending Copy: the press arrives as a key with its modifiers.
        let press = Event::Key {
            key: Key::C,
            physical_key: Some(Key::C),
            pressed: true,
            repeat: false,
            modifiers: shift,
        };
        assert_eq!(
            chord_from_events(&[press], shift),
            Some(vec!["ctrl".into(), "shift".into(), "c".into()])
        );
        // A copy event carries no modifiers: the held ones are added.
        assert_eq!(
            chord_from_events(&[Event::Copy], shift),
            Some(vec!["ctrl".into(), "shift".into(), "c".into()])
        );
        assert_eq!(
            chord_from_events(&[Event::Cut], shift),
            Some(vec!["ctrl".into(), "shift".into(), "x".into()])
        );
        let release = Event::Key {
            key: Key::V,
            physical_key: Some(Key::V),
            pressed: false,
            repeat: false,
            modifiers: shift,
        };
        assert_eq!(
            chord_from_events(&[release], shift),
            Some(vec!["ctrl".into(), "shift".into(), "v".into()])
        );
        assert_eq!(
            chord_from_events(&[Event::Copy], Modifiers::NONE),
            Some(vec!["ctrl".into(), "c".into()])
        );
    }

    #[test]
    fn a_reason_in_the_not_ready_box_starts_with_a_capital_letter() {
        assert_eq!(sentence("write a program first."), "Write a program first.");
        assert_eq!(sentence("Already capital."), "Already capital.");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn an_ordinary_key_press_is_recorded_and_escape_is_not() {
        let press = Event::Key {
            key: Key::F5,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(
            chord_from_events(&[press], Modifiers::NONE),
            Some(vec!["f5".into()])
        );
        let escape = Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(chord_from_events(&[escape], Modifiers::NONE), None);
        assert_eq!(chord_from_events(&[], Modifiers::NONE), None);
    }

    #[test]
    fn a_run_shows_its_time_while_it_runs() {
        let running = run(MacroRunState::Running, 1_000, 0, "");
        assert_eq!(
            outcome_of(&running, 6_000, false),
            Outcome::Running {
                elapsed: "0:05".into()
            }
        );
        assert_eq!(heading(&outcome_of(&running, 6_000, false)), "Running");
    }

    #[test]
    fn a_run_that_worked_says_how_long_it_took() {
        let two = run(MacroRunState::Succeeded, 1_000, 3_000, "");
        assert_eq!(
            outcome_of(&two, 9_000, false),
            Outcome::Worked {
                took: "Took 2 seconds.".into()
            }
        );
        let one = run(MacroRunState::Succeeded, 1_000, 2_000, "");
        assert_eq!(took_words(1_000), "Took 1 second.");
        assert_eq!(
            outcome_of(&one, 9_000, false),
            Outcome::Worked {
                took: "Took 1 second.".into()
            }
        );
        let quick = run(MacroRunState::Succeeded, 1_000, 1_400, "");
        assert_eq!(took_words(400), "Took less than a second.");
        assert_eq!(heading(&outcome_of(&quick, 9_000, false)), "It worked.");
    }

    #[test]
    fn a_program_that_is_not_on_the_pc_is_not_installed() {
        let missing = run(
            MacroRunState::Failed,
            1,
            2,
            "failed to start process: No such file or directory (os error 2)",
        );
        assert_eq!(
            outcome_of(&missing, 9, false),
            Outcome::Failed {
                reason: "Not installed on this PC.".into(),
                help: "Choose it again with Choose, or install it first.".into(),
            }
        );
    }

    #[test]
    fn a_run_that_took_too_long_or_failed_says_why() {
        let slow = run(
            MacroRunState::TimedOut,
            1,
            30_001,
            "timed out after 30 seconds",
        );
        assert_eq!(
            outcome_of(&slow, 40_000, false),
            Outcome::Failed {
                reason: "It took too long.".into(),
                help: "Give it more time on the PC: Your Decks, M.".into(),
            }
        );
        let exited = run(MacroRunState::Failed, 1, 2, "exited with code 3");
        assert_eq!(
            outcome_of(&exited, 9, false),
            Outcome::Failed {
                reason: "The program stopped with an error, code 3.".into(),
                help: "See What it said for the last lines.".into(),
            }
        );
        let silent = run(MacroRunState::Failed, 1, 2, "");
        assert_eq!(heading(&outcome_of(&silent, 9, false)), "It did not work.");
    }

    #[test]
    fn what_it_said_shows_the_last_twenty_lines() {
        let text: String = (1..=25).map(|n| format!("line {n}\n")).collect();
        let shown = last_lines(&text, 20);
        assert!(shown.starts_with("line 6\n"));
        assert!(shown.ends_with("line 25"));
        assert_eq!(shown.lines().count(), 20);
        assert_eq!(last_lines("", 20), "");
    }

    #[test]
    fn a_program_that_is_running_is_open_and_says_how_long_it_was() {
        let running = run(MacroRunState::Running, 1_000, 0, "");
        let open = outcome_of(&running, 3_754_000, true);
        assert_eq!(
            open,
            Outcome::Open {
                elapsed: "1:02:33".into()
            }
        );
        assert_eq!(heading(&open), "It is open.");

        let closed = run(MacroRunState::Succeeded, 0, 3_753_000, "");
        assert_eq!(
            outcome_of(&closed, 0, true),
            Outcome::Worked {
                took: "Open for 1:02:33.".into()
            }
        );
        let quick = run(MacroRunState::Succeeded, 0, 2_000, "");
        assert_eq!(
            outcome_of(&quick, 0, true),
            Outcome::Worked {
                took: "Took 2 seconds.".into()
            }
        );
        // A program prints nowhere the app can read, so nothing points to what it said.
        let failed = run(MacroRunState::Failed, 0, 100, "exited with code 2");
        assert_eq!(
            outcome_of(&failed, 0, true),
            Outcome::Failed {
                reason: "The program stopped with an error, code 2.".into(),
                help: "Choose the program again, or see what is opened with it.".into(),
            }
        );
    }

    #[test]
    fn a_run_a_person_stopped_says_so_and_not_that_it_failed() {
        let stopped = MacroRun {
            stopped: true,
            ..run(MacroRunState::Failed, 1, 2, "Stopped")
        };
        assert_eq!(outcome_of(&stopped, 3, false), Outcome::Stopped);
        assert_eq!(heading(&Outcome::Stopped), "You stopped it.");
        assert_eq!(stop_name(0), "Never");
        assert_eq!(STOP_AFTER[0], 0);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn a_switch_that_is_not_ready_says_what_is_missing_in_plain_words() {
        assert_eq!(
            switch_reason("field 'switch.when' is required"),
            Some("choose when it is on first.")
        );
        assert_eq!(
            switch_reason("field 'switch.command' is required"),
            Some("choose a program first.")
        );
        assert_eq!(
            switch_reason("field 'switch.off_command' is required"),
            Some("choose the program for off first.")
        );
        assert_eq!(
            switch_reason("field 'program' is not the name of a program"),
            Some("choose a program first.")
        );
        assert_eq!(
            switch_reason("field 'switch.script': empty"),
            Some("write the check first.")
        );
        assert_eq!(switch_reason("some other problem"), None);
    }

    fn mic_program() -> (deck_host::macros::KeysTo, Vec<deck_host::programs::Program>) {
        let of = deck_host::macros::KeysTo {
            command: "/opt/sample/pretend-call".into(),
            args: Vec::new(),
        };
        let listed = vec![deck_host::programs::Program {
            name: "Pretend Call".into(),
            command: "/opt/sample/pretend-call".into(),
            ..deck_host::programs::Program::default()
        }];
        (of, listed)
    }

    /// The column says "is not using the mic now" only when the program's recordings
    /// are read and it records nothing; an unreadable or mixed reading, or no reading
    /// yet, says nothing about the program.
    #[test]
    fn the_column_says_a_program_is_not_using_the_mic_only_when_it_is_read_so() {
        let (of, listed) = mic_program();
        assert_eq!(
            mic_note(Some(&of), Some(OfMic::Not), &listed),
            Some("Pretend Call is not using the mic now.".into())
        );
        assert_eq!(
            mic_note(Some(&of), Some(OfMic::Unreadable), &listed),
            Some("Couldn't look at the mic on this PC.".into())
        );
        assert_eq!(mic_note(Some(&of), Some(OfMic::Mixed), &listed), None);
        assert_eq!(mic_note(Some(&of), Some(OfMic::Live), &listed), None);
        assert_eq!(mic_note(Some(&of), Some(OfMic::Muted), &listed), None);
        assert_eq!(
            mic_note(Some(&of), None, &listed),
            None,
            "before the first look"
        );
        assert_eq!(
            mic_note(None, Some(OfMic::Not), &listed),
            None,
            "not a program's mic"
        );
    }

    /// After a try that worked, a mic of one program that is not recording says the
    /// press counts from its next call on; a recording one says nothing more, and so
    /// does any other outcome.
    #[test]
    fn a_try_of_a_mic_that_is_not_recording_says_it_counts_from_the_next_call() {
        let worked = Outcome::Worked {
            took: "Took less than a second.".into(),
        };
        assert_eq!(
            next_call_line(&worked, Some(OfMic::Not)),
            Some("It counts from the next call on.")
        );
        assert_eq!(next_call_line(&worked, Some(OfMic::Live)), None);
        assert_eq!(next_call_line(&worked, Some(OfMic::Unreadable)), None);
        assert_eq!(next_call_line(&worked, None), None);
        let failed = Outcome::Failed {
            reason: "Couldn't press the keys on this PC".into(),
            help: String::new(),
        };
        assert_eq!(next_call_line(&failed, Some(OfMic::Not)), None);
    }

    /// A keys button for one program that finds the program not open says so with
    /// the program's name, from the list; the phone gets the same failure without it.
    #[test]
    fn a_program_that_is_not_open_is_named_on_the_pc() {
        let to = deck_host::macros::KeysTo {
            command: "/usr/bin/discord".into(),
            args: Vec::new(),
        };
        let failed = Outcome::Failed {
            reason: deck_host::macros::program_keys::NOT_OPEN.into(),
            help: "Open it, then press again.".into(),
        };
        let listed = [deck_host::programs::Program {
            name: "Chat Room".into(),
            command: "/usr/bin/discord".into(),
            ..deck_host::programs::Program::default()
        }];
        assert_eq!(
            named_failure(failed.clone(), Some(&to), &listed),
            Outcome::Failed {
                reason: "Chat Room is not open.".into(),
                help: "Open it, then press again.".into(),
            }
        );
        assert_eq!(
            named_failure(failed.clone(), Some(&to), &[]),
            Outcome::Failed {
                reason: "Discord is not open.".into(),
                help: "Open it, then press again.".into(),
            },
            "without the list, the file name is named"
        );
        assert_eq!(named_failure(failed.clone(), None, &listed), failed);
        let other = Outcome::Failed {
            reason: "Couldn't press the keys on this PC".into(),
            help: String::new(),
        };
        assert_eq!(named_failure(other.clone(), Some(&to), &listed), other);
    }

    #[test]
    fn the_window_says_a_failed_press_in_the_phone_s_words() {
        let phone = include_str!("../../../../web/public/js/deck/model.js");
        let names = [
            "TIMED_OUT",
            "FILE_GONE",
            "NO_PROGRAM",
            "NO_INTERPRETER",
            "FOLDER_GONE",
            "NOT_ALLOWED",
            "ENDED_BADLY",
        ];
        for (name, [word, line, todo]) in names.iter().zip([TIMED_OUT].into_iter().chain(FAULTS)) {
            let entry = phone
                .lines()
                .find(|row| row.trim_start().starts_with(&format!("{name}: {{ did:")))
                .unwrap_or_else(|| panic!("{name} is in model.js"));
            for words in [word, line, todo] {
                assert!(entry.contains(&format!("'{words}'")), "{name}: {words}");
            }
            if *name == "ENDED_BADLY" {
                assert!(entry.contains(&format!("plain: '{ENDED_PLAIN}'")));
            }
        }
    }
}
