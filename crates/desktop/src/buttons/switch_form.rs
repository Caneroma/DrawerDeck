//! The parts of a switch that the column sets: its press, the way it knows that
//! it is on, its press for off, and its two words. Only the fields change here;
//! what is drawn is in `edit_switch`. A switch that is not chosen yet keeps no
//! way, so that the registry asks for one before it is stored.

use deck_host::macros::switch::{Press, When};
use deck_host::macros::{Interpreter, Switch};
use deck_host::programs::Program;

use crate::buttons::edit_model::looks_like;
use crate::macros::model::MacroForm;

/// The part of a button that the program window chooses a program for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramFor {
    /// The program a way to know that it is on reads.
    Way,
    /// What a press for off starts.
    Off,
    /// The programs of a deck that shows itself when a program is in front.
    Deck,
}

/// "Show on and off" is switched on: the button knows it by `seen`, the way a
/// watch found, or by its last press.
pub fn know(form: &mut MacroForm, seen: Option<&deck_host::programs::look::Seen>) {
    fill_words(form);
    match seen {
        Some(seen) => set_way_seen(form, seen),
        None => set_way(form, 5),
    }
}

/// The presses a switch can do, in the order the column shows them.
pub const PRESSES: [&str; 3] = ["Press keys", "Open a program", "Script"];
/// The ways a switch knows that it is on, in the order the column shows them:
/// a program that records, one with a camera open, one that runs, one that
/// plays sound, a check of one's own, and the last press.
pub const WAYS: [&str; 6] = [
    "A program uses the mic",
    "A program uses a camera",
    "A program is running",
    "A program plays sound",
    "A check of my own",
    "I pressed it last",
];

/// The way the switch knows its state, as its number in `WAYS`; None while none is chosen.
pub fn way_index(form: &MacroForm) -> Option<usize> {
    way_index_of(form.switch.as_ref()?.when.as_ref())
}

/// The usual words, where the person has set none of their own. A switch with no
/// way yet remembers its last press, so that its press alone finishes it.
pub fn fill_words(form: &mut MacroForm) {
    let switch = form.switch.get_or_insert_with(Switch::default);
    if switch.on.is_empty() {
        switch.on = "On".into();
    }
    if switch.off.is_empty() {
        switch.off = "Off".into();
    }
    if switch.when.is_none() {
        switch.when = Some(When::LastPress);
    }
}

/// Chooses the way `index`. A way that is chosen again keeps what it had; another
/// one starts empty. The switch is made when there is none yet.
pub fn set_way(form: &mut MacroForm, index: usize) {
    fill_words(form);
    let switch = form.switch.get_or_insert_with(Switch::default);
    let same = way_index_of(switch.when.as_ref()) == Some(index);
    if same {
        return;
    }
    switch.when = Some(match index {
        0 => When::Records {
            program: String::new(),
        },
        1 => When::Camera {
            program: String::new(),
        },
        2 => When::Running {
            command: String::new(),
            args: Vec::new(),
        },
        3 => When::Plays {
            program: String::new(),
        },
        4 => When::Check {
            interpreter: Interpreter::Sh,
            script: String::new(),
        },
        _ => When::LastPress,
    });
}

fn way_index_of(when: Option<&When>) -> Option<usize> {
    match when? {
        When::Records { .. } => Some(0),
        When::Camera { .. } => Some(1),
        When::Running { .. } => Some(2),
        When::Plays { .. } => Some(3),
        When::Check { .. } => Some(4),
        When::LastPress => Some(5),
        // The sound of a mic or an output is the button's own kind, not a way.
        When::Mic { .. } | When::Sound { .. } => None,
    }
}

/// The name the program is known by to `records`: its process name, else the
/// name of its file.
pub fn recorded_name(program: &Program) -> String {
    program
        .runs_as
        .names
        .first()
        .cloned()
        .unwrap_or_else(|| file_name(&program.command))
}

fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_string()
}

/// The way that a look found, as it is stored: the way finds the program again.
pub fn set_way_seen(form: &mut MacroForm, seen: &deck_host::programs::look::Seen) {
    let switch = form.switch.get_or_insert_with(Switch::default);
    switch.when = Some(deck_host::programs::look::when_of(seen));
}

/// Makes the way's program the one chosen: the program that uses the mic, has a
/// camera open, plays sound, or the program that runs. Nothing else of the way
/// is changed.
pub fn set_way_program(form: &mut MacroForm, program: &Program) {
    let switch = form.switch.get_or_insert_with(Switch::default);
    switch.when = Some(match switch.when.take() {
        Some(When::Running { .. }) => When::Running {
            command: program.command.clone(),
            args: program.args.clone(),
        },
        Some(When::Camera { .. }) => When::Camera {
            program: recorded_name(program),
        },
        Some(When::Plays { .. }) => When::Plays {
            program: recorded_name(program),
        },
        _ => When::Records {
            program: recorded_name(program),
        },
    });
}

/// The program the way names, as the person sees it.
pub fn way_program_name(form: &MacroForm) -> Option<String> {
    match form.switch.as_ref()?.when.as_ref()? {
        When::Records { program } | When::Camera { program } | When::Plays { program }
            if !program.is_empty() =>
        {
            Some(program.clone())
        }
        When::Running { command, .. } if !command.is_empty() => Some(file_name(command)),
        _ => None,
    }
}

/// The program the way names, as the window shows it: the name of its entry in
/// the list when it is one of them, else the name the way keeps.
pub fn way_program_shown(form: &MacroForm, list: &[Program]) -> Option<String> {
    let name = way_program_name(form)?;
    let listed = list
        .iter()
        .find(|program| program.runs_as.names.contains(&name));
    Some(listed.map_or(name, |program| program.name.clone()))
}

/// The press for off as its number in `PRESSES`; None when the same press turns it off.
pub fn off_index(form: &MacroForm) -> Option<usize> {
    match form.switch.as_ref()?.off_press.as_ref()? {
        Press::Keys(_) => Some(0),
        Press::Command { .. } => Some(1),
        Press::Script { .. } => Some(2),
    }
}

/// Makes the press for off the one of `index`, empty; one already chosen is kept.
pub fn set_off_press(form: &mut MacroForm, index: usize) {
    if off_index(form) == Some(index) {
        return;
    }
    let switch = form.switch.get_or_insert_with(Switch::default);
    switch.off_press = Some(match index {
        0 => Press::Keys(Vec::new()),
        1 => Press::Command {
            command: String::new(),
            args: Vec::new(),
        },
        _ => Press::Script {
            interpreter: Interpreter::Sh,
            script: String::new(),
        },
    });
}

/// The program a press for off starts.
pub fn set_off_program(form: &mut MacroForm, program: &Program) {
    let switch = form.switch.get_or_insert_with(Switch::default);
    switch.off_press = Some(Press::Command {
        command: program.command.clone(),
        args: program.args.clone(),
    });
}

/// The program a press for off starts, as the window shows it: the name of its
/// entry in the list when it is one of them, else the name of its file.
pub fn off_program_shown(form: &MacroForm, list: &[Program]) -> Option<String> {
    let command = match form.switch.as_ref()?.off_press.as_ref()? {
        Press::Command { command, .. } if !command.is_empty() => command.clone(),
        _ => return None,
    };
    let listed = list.iter().find(|program| program.command == command);
    Some(listed.map_or_else(|| file_name(&command), |program| program.name.clone()))
}

/// Back to the same press for off.
pub fn clear_off_press(form: &mut MacroForm) {
    if let Some(switch) = form.switch.as_mut() {
        switch.off_press = None;
    }
}

/// The form as it is stored: the words without the spaces round them.
pub fn tidy(form: &MacroForm) -> MacroForm {
    let mut form = form.clone();
    if let Some(switch) = form.switch.as_mut() {
        switch.on = switch.on.trim().to_string();
        switch.off = switch.off.trim().to_string();
    }
    form
}

/// The script of a check, as written; empty when the way is not a check.
pub fn check_script(form: &MacroForm) -> String {
    match form.switch.as_ref().and_then(|switch| switch.when.as_ref()) {
        Some(When::Check { script, .. }) => script.clone(),
        _ => String::new(),
    }
}

/// Writes the script of a check, in the language its text looks like.
pub fn set_check_script(form: &mut MacroForm, text: &str) {
    if let Some(When::Check {
        interpreter,
        script,
    }) = form.switch.as_mut().and_then(|switch| switch.when.as_mut())
    {
        *interpreter = looks_like(text);
        *script = text.to_string();
    }
}

/// The keys of a press for off; empty when it is not keys.
pub fn off_keys(form: &MacroForm) -> Vec<String> {
    match form
        .switch
        .as_ref()
        .and_then(|switch| switch.off_press.as_ref())
    {
        Some(Press::Keys(keys)) => keys.clone(),
        _ => Vec::new(),
    }
}

/// Writes the keys of a press for off, which becomes keys if it was not.
pub fn set_off_keys(form: &mut MacroForm, chord: Vec<String>) {
    set_off_press(form, 0);
    if let Some(Press::Keys(keys)) = form
        .switch
        .as_mut()
        .and_then(|switch| switch.off_press.as_mut())
    {
        *keys = chord;
    }
}

/// The script of a press for off, as written; empty when it is not a script.
pub fn off_script(form: &MacroForm) -> String {
    match form
        .switch
        .as_ref()
        .and_then(|switch| switch.off_press.as_ref())
    {
        Some(Press::Script { script, .. }) => script.clone(),
        _ => String::new(),
    }
}

/// Writes the script of a press for off, in the language its text looks like.
pub fn set_off_script(form: &mut MacroForm, text: &str) {
    set_off_press(form, 2);
    if let Some(Press::Script {
        interpreter,
        script,
    }) = form
        .switch
        .as_mut()
        .and_then(|switch| switch.off_press.as_mut())
    {
        *interpreter = looks_like(text);
        *script = text.to_string();
    }
}

#[cfg(test)]
mod tests;
