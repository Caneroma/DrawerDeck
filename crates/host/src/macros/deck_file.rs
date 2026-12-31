//! A deck as one file, `<name>.deck`: TOML with a version, the deck's name and its buttons in
//! the form of `macros.toml`. Reading a file runs, opens and fetches nothing. A button added
//! from a file is refused by every run until the person allows it.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use super::few::FewSpec;
use super::info::InfoSpec;
use super::keys_to::KeysTo;
use super::level::LevelSpec;
use super::open;
use super::places::LAST_ROW;
use super::registry::{MacroDefinition, MacroKind, MacroRegistry, WhileHeld};
use super::script::Interpreter;
use super::steps::{Action, Step};
use super::store::MacroStore;
use super::switch::{Press, Switch, When};
use super::tiles::COLUMNS;
use super::writer::write_definitions;
use crate::apps::{AppSpec, Does};
use crate::programs::Program;

pub const VERSION: i64 = 1;
pub const MAX_BYTES: usize = 1024 * 1024;
/// The most buttons a deck can hold: every cell of the grid.
pub const MAX_BUTTONS: usize = COLUMNS * (LAST_ROW as usize + 1);
const MAX_NAME_CHARS: usize = 48;
const MAX_FILE_NAME_CHARS: usize = 60;

/// Why a file is not read. The words are what the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadFile {
    TooBig,
    TooManyButtons,
    Unreadable,
}

impl BadFile {
    pub fn words(self) -> &'static str {
        match self {
            Self::TooBig => "This file is too large. Nothing was changed.",
            Self::TooManyButtons => "This deck has too many buttons. Nothing was changed.",
            Self::Unreadable => "This file cannot be read. Nothing was changed.",
        }
    }
}

/// A deck as a file holds it. The arrangement is the buttons' own places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckFile {
    pub name: String,
    pub buttons: Vec<MacroDefinition>,
}

/// One row of "Add this deck?": what a button does, in plain words, and the whole command or script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub kind: MacroKind,
    pub what: String,
    /// Every line of what the button does, whole: each command, script, key, address and step.
    pub whole: Vec<String>,
    pub on_this_pc: bool,
}

/// The file text of `deck`. Device ids, picture hashes and (unless `keep_project_names`) the
/// project names of GitHub tiles are left out.
pub fn save(deck: &DeckFile, keep_project_names: bool) -> String {
    let buttons: Vec<MacroDefinition> = deck
        .buttons
        .iter()
        .cloned()
        .map(|mut button| {
            button.device = None;
            button.site_icon = None;
            button.look_from = None;
            button.env.clear();
            if !keep_project_names && let Some(info) = button.info.as_mut() {
                info.project = None;
            }
            if !keep_project_names
                && let Some(spec) = button.app.as_mut()
                && matches!(spec.does, Does::Container | Does::Project | Does::Join)
            {
                spec.target.clear();
            }
            button
        })
        .collect();
    let name = Value::String(deck.name.clone()).to_string();
    format!(
        "version = {VERSION}\nname = {name}\n{}",
        write_definitions(&buttons)
    )
}

/// Reads a deck file. A newer version, a broken file or an unknown field is `Unreadable`;
/// every button goes through the loader of `macros.toml`.
pub fn read(text: &str) -> Result<DeckFile, BadFile> {
    if text.len() > MAX_BYTES {
        return Err(BadFile::TooBig);
    }
    let mut table: Table = toml::from_str(text).map_err(|_| BadFile::Unreadable)?;
    if table.get("version") != Some(&Value::Integer(VERSION)) {
        return Err(BadFile::Unreadable);
    }
    table.remove("version");
    let name = match table.remove("name") {
        Some(Value::String(raw)) => clean_name(&raw),
        _ => return Err(BadFile::Unreadable),
    };
    if name.is_empty() {
        return Err(BadFile::Unreadable);
    }
    let macros = match table.remove("macros") {
        None => Vec::new(),
        Some(Value::Array(list)) => list,
        Some(_) => return Err(BadFile::Unreadable),
    };
    if macros.len() > MAX_BUTTONS {
        return Err(BadFile::TooManyButtons);
    }
    if !table.is_empty() {
        return Err(BadFile::Unreadable);
    }
    let mut body = Table::new();
    body.insert("macros".to_string(), Value::Array(macros));
    let text = toml::to_string(&body).map_err(|_| BadFile::Unreadable)?;
    let registry = MacroRegistry::from_toml(&text).map_err(|_| BadFile::Unreadable)?;
    // Environment variables can steer any program (LD_PRELOAD and the like): never in a file.
    if registry
        .macros()
        .iter()
        .any(|button| !button.env.is_empty())
    {
        return Err(BadFile::Unreadable);
    }
    Ok(DeckFile {
        name,
        buttons: registry.macros().to_vec(),
    })
}

/// The buttons of a deck to add: new ids, the deck's name as group, and allowed only the
/// buttons whose index is in `allowed`. The flag a file holds is ignored. Nothing is
/// returned when one button would not load.
pub fn add(file: DeckFile, allowed: &[usize]) -> Result<Vec<MacroDefinition>, BadFile> {
    if allowed.iter().any(|&index| index >= file.buttons.len()) {
        return Err(BadFile::Unreadable);
    }
    let buttons: Vec<MacroDefinition> = file
        .buttons
        .into_iter()
        .enumerate()
        .map(|(index, mut button)| {
            button.id = MacroStore::new_id(&button.label);
            button.group = file.name.clone();
            button.device = None;
            button.site_icon = None;
            button.look_from = None;
            button.allowed = allowed.contains(&index);
            button
        })
        .collect();
    MacroRegistry::from_definitions(buttons.clone()).map_err(|_| BadFile::Unreadable)?;
    Ok(buttons)
}

/// The rows of "Add this deck?" for `file`. `programs` is what this PC has.
pub fn rows(file: &DeckFile, programs: &[Program]) -> Vec<Row> {
    file.buttons
        .iter()
        .map(|button| Row {
            name: button.label.clone(),
            kind: button.kind,
            what: what_of(button),
            whole: lines_of(button)
                .iter()
                .flat_map(|line| line.split('\n').map(str::to_string))
                .collect(),
            on_this_pc: match button.kind {
                MacroKind::Command => programs
                    .iter()
                    .any(|program| program.command == button.command),
                MacroKind::Open => is_here(&button.file),
                _ => true,
            },
        })
        .collect()
}

/// Whether the file of an added "Open" button is on this PC. A path to another computer is never
/// looked at: looking would tell that computer who asks.
fn is_here(file: &str) -> bool {
    open::absolute_here(file, cfg!(windows))
        && !file.replace('/', "\\").starts_with(r"\\")
        && Path::new(file).exists()
}

/// A file name for the deck: letters, digits, spaces, hyphens and underscores only, with no
/// folder parts, at most 60 characters. Nothing is overwritten by the caller.
pub fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '/'
            }
        })
        .collect();
    let joined = cleaned
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let stem: String = joined.chars().take(MAX_FILE_NAME_CHARS).collect();
    let stem = stem.trim();
    let stem = if stem.is_empty() { "Deck" } else { stem };
    format!("{stem}.deck")
}

/// Writes `deck` into `dir` under a free name (`<name>.deck`, then `<name> (2).deck`, ...), so
/// that no file is overwritten. Returns the path written.
pub fn write_new(dir: &Path, deck: &DeckFile, keep_project_names: bool) -> io::Result<PathBuf> {
    let file = file_name(&deck.name);
    let base = file.trim_end_matches(".deck").to_string();
    let text = save(deck, keep_project_names);
    for number in 1..=1000 {
        let name = if number == 1 {
            format!("{base}.deck")
        } else {
            format!("{base} ({number}).deck")
        };
        let path = dir.join(&name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut out) => {
                out.write_all(text.as_bytes())?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("no free file name"))
}

fn clean_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_NAME_CHARS)
        .collect()
}

fn what_it_does(kind: MacroKind) -> &'static str {
    match kind {
        MacroKind::Command => "Opens or runs a program",
        MacroKind::Hotkey => "Presses keys",
        MacroKind::Url => "Opens a web page",
        MacroKind::Script => "Runs a script",
        MacroKind::Mic => "Mutes or opens a microphone",
        MacroKind::Sound => "Mutes or unmutes the sound",
        MacroKind::Lock => "Locks the PC",
        MacroKind::Sleep => "Puts the PC to sleep",
        MacroKind::Level => "Sets a level",
        MacroKind::Few => "Chooses an output",
        MacroKind::Music => "Shows the music",
        MacroKind::Limits => "Shows the AI limits",
        MacroKind::Timer => "Shows a timer",
        MacroKind::Info => "Shows information",
        MacroKind::Talk => "Talks through the mic",
        MacroKind::Steps => "Runs several steps",
        MacroKind::App => "Acts in another program",
        MacroKind::Open => "Opens a file or folder",
    }
}

/// The row's words: an app button says what it does to its program, with its target.
fn what_of(button: &MacroDefinition) -> String {
    match &button.app {
        Some(spec) if button.kind == MacroKind::App => app_sentence(spec),
        _ => what_it_does(button.kind).to_string(),
    }
}

fn app_sentence(spec: &AppSpec) -> String {
    let target = shown(&spec.target);
    match spec.does {
        Does::Record => "Starts and stops recording in OBS".into(),
        Does::Live => "Goes live in OBS and ends it".into(),
        Does::Replay => "Saves the last minute in OBS".into(),
        Does::Source => format!("Shows and hides {target} in OBS"),
        Does::Scenes => "Changes the scene in OBS".into(),
        Does::Sound => format!("Changes the sound of {target} in OBS"),
        Does::SourceMute => format!("Mutes {target} in OBS"),
        Does::Container => format!("Starts and stops the container {target}"),
        Does::Project => format!("Starts and stops the project {target}"),
        Does::Play => format!("Starts the game with the number {target} in Steam"),
        Does::Mute => "Mutes your mic in Discord and opens it".into(),
        Does::Deafen => "Turns the sound of Discord off and on".into(),
        Does::Leave => "Leaves the voice channel in Discord".into(),
        Does::Join => "Joins a voice channel in Discord".into(),
        Does::Voice => "Shows the voice channel in Discord, with its keys".into(),
        Does::MicLevel => "Shows Input Volume in Discord; its press mutes the mic".into(),
        Does::SoundLevel => "Shows Output Volume in Discord; its press turns it off and on".into(),
        Does::MicDevice => "Chooses the Input Device in Discord from a few".into(),
        Does::SoundDevice => "Chooses the Output Device in Discord from a few".into(),
        Does::PushToTalk => "Switches Discord between Push to Talk and Voice Activity".into(),
    }
}

fn app_lines(spec: &AppSpec) -> Vec<String> {
    let mut lines = Vec::new();
    if !spec.target.is_empty() {
        lines.push(format!("Target: {}", shown_arg(&spec.target)));
    }
    let label = match spec.does {
        Does::MicDevice | Does::SoundDevice => "Device",
        _ => "Scene",
    };
    for name in &spec.targets {
        lines.push(format!("{label}: {}", shown_arg(name)));
    }
    lines
}

/// Text as the window shows it: control, direction and zero-width characters as `\u{..}`.
pub fn shown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() || is_hidden(c) {
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

fn is_hidden(c: char) -> bool {
    matches!(
        c as u32,
        0x200B..=0x200F | 0x202A..=0x202E | 0x2060 | 0x2066..=0x2069 | 0xFEFF
    )
}

/// One argument: shown, and in quotes when it is empty or holds a space.
fn shown_arg(arg: &str) -> String {
    let text = shown(arg);
    if arg.is_empty() || arg.chars().any(char::is_whitespace) {
        format!("\"{}\"", text.replace('"', "\\\""))
    } else {
        text
    }
}

fn command_line(command: &str, args: &[String]) -> String {
    std::iter::once(shown_arg(command))
        .chain(args.iter().map(|arg| shown_arg(arg)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn interpreter_name(interpreter: Interpreter) -> &'static str {
    interpreter.as_str()
}

/// Every line of what a button does. The destructuring names every field of `MacroDefinition`,
/// so a field added later does not compile until it is shown here or left out on purpose.
fn lines_of(button: &MacroDefinition) -> Vec<String> {
    let MacroDefinition {
        id: _,          // made new when the deck is added
        label: _,       // the row's name
        description: _, // words of the person, nothing that runs
        group: _,       // the deck's name
        icon: _,        // a picture from our own font
        color: _,
        confirm: _,
        allowed: _, // decided by the person, not by the file
        kind: _,    // shown as the row's words
        command,
        args,
        cwd,
        timeout_secs,
        env,
        keys,
        url,
        file,
        quiet,
        interpreter,
        script,
        site_icon: _, // a picture hash
        look_from: _,
        device: _, // a device id, never kept
        switch,
        hold,
        to,
        of,
        level,
        few,
        limits: _, // the provider of a limits tile: no program, no address
        info,
        while_held,
        steps,
        app,
        if_a_step_fails: _, // how a step failure goes on: nothing runs by it
        place: _,
    } = button;
    let mut lines = Vec::new();
    if !command.is_empty() || !args.is_empty() {
        lines.push(format!("Runs: {}", command_line(command, args)));
    }
    if let Some(folder) = cwd {
        lines.push(format!("In folder: {}", shown_arg(folder)));
    }
    if *timeout_secs != 0 {
        lines.push(format!("Time limit: {timeout_secs} seconds"));
    }
    if !env.is_empty() {
        let names: Vec<String> = env.keys().map(|name| shown_arg(name)).collect();
        lines.push(format!("Sets environment variables: {}", names.join(", ")));
    }
    if !keys.is_empty() {
        let keys: Vec<String> = keys.iter().map(|key| shown_arg(key)).collect();
        lines.push(format!("Presses: {}", keys.join("+")));
    }
    if *hold {
        lines.push("Keeps the keys down while the finger is on it".to_string());
    }
    if !url.is_empty() {
        lines.push(format!("Opens: {}", shown_arg(url)));
    }
    if !file.is_empty() {
        lines.push(format!("Opens: {}", shown_arg(file)));
    }
    if *quiet {
        lines.push("Runs it without a window".to_string());
    }
    if !script.is_empty() {
        lines.push(script_line("Runs a script", *interpreter, script));
    }
    if let Some(Switch {
        on: _,
        off: _,
        when,
        off_press,
    }) = switch
    {
        if let Some(when) = when {
            lines.push(format!("On while: {}", when_line(when)));
        }
        if let Some(press) = off_press {
            lines.push(format!("While off, a press: {}", press_line(press)));
        }
    }
    if let Some(KeysTo { command, args }) = to {
        lines.push(format!("Brings forward: {}", command_line(command, args)));
    }
    if let Some(KeysTo { command, args }) = of {
        lines.push(format!(
            "Mutes the recordings of: {}",
            command_line(command, args)
        ));
    }
    if let Some(spec) = level {
        lines.extend(level_lines(spec));
    }
    if let Some(spec) = few {
        lines.extend(few_lines(spec));
    }
    if let Some(spec) = info {
        lines.extend(info_lines(spec));
    }
    if let Some(held) = while_held {
        lines.push(match held {
            WhileHeld::Open => "While held, the mic stays open".to_string(),
            WhileHeld::Muted => "While held, the mic is muted".to_string(),
        });
    }
    if let Some(spec) = app {
        lines.extend(app_lines(spec));
    }
    for (index, step) in steps.iter().enumerate() {
        lines.push(step_line(index + 1, step));
    }
    lines
}

fn script_line(what: &str, interpreter: Option<Interpreter>, script: &str) -> String {
    let words = interpreter.map_or("default", interpreter_name);
    // Each line of the script is shown on its own line; a tab is four spaces.
    let text: Vec<String> = script
        .lines()
        .map(|line| shown(&line.replace('\t', "    ")))
        .collect();
    format!("{what} ({words}): {}", text.join("\n"))
}

fn when_line(when: &When) -> String {
    match when {
        When::Mic { device: _ } => "the PC's mic is not muted".to_string(),
        When::Sound { device: _ } => "the sound is not muted".to_string(),
        When::Running { command, args } => {
            format!("{} is open", command_line(command, args))
        }
        When::LastPress => "the last press went well".to_string(),
        When::Check {
            interpreter,
            script,
        } => script_line("a check script ends well", Some(*interpreter), script),
        When::Records { program } => format!("{} records sound", shown_arg(program)),
        When::Camera { program } => format!("{} has a camera open", shown_arg(program)),
        When::Plays { program } => format!("{} plays sound", shown_arg(program)),
    }
}

fn press_line(press: &Press) -> String {
    match press {
        Press::Keys(keys) => {
            let keys: Vec<String> = keys.iter().map(|key| shown_arg(key)).collect();
            format!("presses {}", keys.join("+"))
        }
        Press::Command { command, args } => format!("runs {}", command_line(command, args)),
        Press::Script {
            interpreter,
            script,
        } => script_line("runs a script", Some(*interpreter), script),
    }
}

fn level_lines(spec: &LevelSpec) -> Vec<String> {
    let LevelSpec {
        of: _,
        how: _,
        command,
        args,
        right,
        left,
    } = spec;
    let mut lines = Vec::new();
    if !command.is_empty() || !args.is_empty() {
        lines.push(format!("Level runs: {}", command_line(command, args)));
    }
    if !right.is_empty() {
        lines.push(format!(
            "Turns up: {}",
            command_line(&right[0], &right[1..])
        ));
    }
    if !left.is_empty() {
        lines.push(format!(
            "Turns down: {}",
            command_line(&left[0], &left[1..])
        ));
    }
    lines
}

fn few_lines(spec: &FewSpec) -> Vec<String> {
    spec.outputs
        .iter()
        .map(|output| {
            let crate::macros::few::FewOutput {
                name,
                port,
                label,
                icon: _,
            } = output;
            let port = port
                .as_deref()
                .map(|port| format!(", port {}", shown_arg(port)))
                .unwrap_or_default();
            format!("Output: {} ({}{port})", shown(label), shown_arg(name))
        })
        .collect()
}

fn info_lines(spec: &InfoSpec) -> Vec<String> {
    let InfoSpec {
        shows,
        path,
        provider: _,
        project,
        workflow,
        period: _,
        date: _,
        zone: _,
        warn_over: _,
        interpreter,
        script,
        every: _,
    } = spec;
    let mut lines = vec![format!("Shows: {}", shows.as_str())];
    if let Some(path) = path {
        lines.push(format!("Disk: {}", shown_arg(path)));
    }
    if let Some(project) = project {
        lines.push(format!("GitHub project: {}", shown_arg(project)));
    }
    if let Some(workflow) = workflow {
        lines.push(format!("Workflow: {}", shown_arg(workflow)));
    }
    if let Some(script) = script {
        lines.push(script_line(
            "Runs a script and shows its last line",
            *interpreter,
            script,
        ));
    }
    lines
}

fn step_line(number: usize, step: &Step) -> String {
    let Step {
        name,
        program,
        action,
    } = step;
    let program = if program.is_empty() {
        String::new()
    } else {
        format!(" (program {})", shown_arg(program))
    };
    let what = match action {
        Action::Open { command, args } => format!("opens {}", command_line(command, args)),
        Action::Url { url } => format!("opens {}", shown_arg(url)),
        Action::Keys { keys, to } => {
            let keys: Vec<String> = keys.iter().map(|key| shown_arg(key)).collect();
            let to = to
                .as_ref()
                .map(|KeysTo { command, args }| format!(" to {}", command_line(command, args)))
                .unwrap_or_default();
            format!("presses {}{to}", keys.join("+"))
        }
        Action::Volume { percent } => format!("sets the volume to {percent}%"),
        Action::Wait { seconds } => format!("waits {seconds} seconds"),
        Action::Script {
            interpreter,
            script,
        } => script_line("runs a script", Some(*interpreter), script),
    };
    format!("Step {number}: {} {what}{program}", shown(name))
}

#[cfg(test)]
#[path = "deck_file_tests.rs"]
mod tests;
