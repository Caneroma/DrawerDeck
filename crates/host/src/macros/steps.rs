//! A button of several steps: what each step does, as `macros.toml` has it, and the
//! names the PC makes for them. The run is in `service::steps_run`.
//!
//! A step is one of five kinds: `open` (a program or a web link), `keys` (keys, in a
//! program when one is named), `volume` (the PC's sound, 0 to 100), `wait` (1 to 60
//! seconds) and `script`. A device sees the names only: never a command, an argument,
//! a path, a key text, a script or an address.

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::keys_to::{self, KeysTo};
use super::registry::{url_host, validate_hotkey, validate_script, validate_url};
use super::script::{Interpreter, MAX_SCRIPT_BYTES};
use crate::timers::clean_name;

/// The most steps one button has.
pub const MAX_STEPS: usize = 12;
/// The longest a wait step waits.
pub const WAIT_MAX_SECS: u64 = 60;
/// The longest a script step runs: its own limit, as the script run has it.
pub const SCRIPT_STEP_SECS: u64 = 30;
/// The longest name a step may have, in characters.
pub const NAME_MAX_CHARS: usize = 40;
/// The name of a program that is not one of plain letters, digits and a few marks.
const PROGRAM_FALLBACK: &str = "a program";

/// What a step does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// A program, started with its arguments; it stays open.
    Open { command: String, args: Vec<String> },
    /// A web link, opened in the browser.
    Url { url: String },
    /// Keys pressed, in the program `to` when there is one.
    Keys {
        keys: Vec<String>,
        to: Option<KeysTo>,
    },
    /// The PC's sound, set to this many percent and read back.
    Volume { percent: u8 },
    /// Waits this many seconds.
    Wait { seconds: u64 },
    /// A script, run with its interpreter until it ends.
    Script {
        interpreter: Interpreter,
        script: String,
    },
}

/// One step of a button: its name when it has one of its own, and what it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    #[serde(default)]
    pub name: String,
    /// The program's name for the sentences, of an `open` step with a command or a `keys`
    /// step with a `to`: "OBS" for a program that is started by a launcher. Empty: the file name.
    #[serde(default)]
    pub program: String,
    pub action: Action,
}

/// What a button does when a step fails: stop there, or go on with the next one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnFail {
    #[default]
    Stop,
    GoOn,
}

impl OnFail {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::GoOn => "go_on",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "stop" => Some(Self::Stop),
            "go_on" => Some(Self::GoOn),
            _ => None,
        }
    }
}

/// The fields a step may have, and the kinds they belong to.
const STEP_FIELDS: [(&str, &[&str]); 12] = [
    ("kind", &["open", "keys", "volume", "wait", "script"]),
    ("name", &["open", "keys", "volume", "wait", "script"]),
    ("program", &["open", "keys"]),
    ("command", &["open"]),
    ("args", &["open"]),
    ("url", &["open"]),
    ("keys", &["keys"]),
    ("to", &["keys"]),
    ("volume", &["volume"]),
    ("seconds", &["wait"]),
    ("interpreter", &["script"]),
    ("script", &["script"]),
];

const KIND_WORDS: &str = "open, keys, volume, wait, or script";

/// The step at `table`, as the file has it: the table `[[macros.step]]`.
pub(super) fn parse(table: &Table) -> Result<Step, String> {
    let kind = match table.get("kind") {
        None => return Err("field 'kind' is required".to_string()),
        Some(Value::String(value)) => value.as_str(),
        Some(_) => return Err("field 'kind' must be a string".to_string()),
    };
    if !matches!(kind, "open" | "keys" | "volume" | "wait" | "script") {
        return Err(format!("field 'kind' must be {KIND_WORDS}"));
    }
    for key in table.keys() {
        let Some((_, kinds)) = STEP_FIELDS.iter().find(|(field, _)| field == key) else {
            return Err(format!("unknown field '{key}'"));
        };
        if !kinds.contains(&kind) {
            return Err(format!("field '{key}' is not valid for kind '{kind}'"));
        }
    }
    let name = match table.get("name") {
        None => String::new(),
        Some(Value::String(value)) => value.trim().to_string(),
        Some(_) => return Err("field 'name' must be a string".to_string()),
    };
    let action = match kind {
        "open" => match (table.get("command"), table.get("url")) {
            (Some(_), Some(_)) => return Err("give command or url, not both".to_string()),
            (None, None) => return Err("an open step needs command or url".to_string()),
            (Some(Value::String(command)), None) => Action::Open {
                command: command.clone(),
                args: string_list(table, "args")?,
            },
            (None, Some(Value::String(url))) => {
                validate_url(url)?;
                Action::Url { url: url.clone() }
            }
            _ => return Err("field 'command' must be a string".to_string()),
        },
        "keys" => {
            let keys = string_list(table, "keys")?;
            validate_hotkey(&keys)?;
            let to = match table.get("to") {
                None => None,
                Some(Value::Table(entries)) => Some(keys_to::parse(entries, "to")?),
                Some(_) => return Err("field 'to' must be a table".to_string()),
            };
            Action::Keys { keys, to }
        }
        "volume" => {
            let percent = match table.get("volume") {
                Some(Value::Integer(value)) if (0..=100).contains(value) => *value as u8,
                _ => return Err("volume must be a whole number 0 to 100".to_string()),
            };
            Action::Volume { percent }
        }
        "wait" => {
            let seconds = match table.get("seconds") {
                Some(Value::Integer(value)) if (1..=WAIT_MAX_SECS as i64).contains(value) => {
                    *value as u64
                }
                _ => {
                    return Err(format!(
                        "seconds must be a whole number 1 to {WAIT_MAX_SECS}"
                    ));
                }
            };
            Action::Wait { seconds }
        }
        _ => {
            let interpreter = match table.get("interpreter") {
                Some(Value::String(value)) => Interpreter::parse(value).ok_or_else(|| {
                    "field 'interpreter' must be sh, bash, python, powershell, cmd, autohotkey, or node"
                        .to_string()
                })?,
                None => return Err("field 'interpreter' is required".to_string()),
                Some(_) => return Err("field 'interpreter' must be a string".to_string()),
            };
            let script = match table.get("script") {
                Some(Value::String(value)) => value.clone(),
                None => String::new(),
                Some(_) => return Err("field 'script' must be a string".to_string()),
            };
            validate_script(Some(interpreter), &script)?;
            Action::Script {
                interpreter,
                script,
            }
        }
    };
    let program = match table.get("program") {
        None => String::new(),
        Some(Value::String(value)) => clean_name(value),
        Some(_) => return Err("field 'program' must be a string".to_string()),
    };
    match &action {
        _ if program.is_empty() => {}
        Action::Open { .. } | Action::Keys { to: Some(_), .. } => {}
        Action::Keys { .. } => return Err("field 'program' needs a 'to' table".to_string()),
        _ => return Err("field 'program' needs a command".to_string()),
    }
    let step = Step {
        name,
        program,
        action,
    };
    check_one(&step)?;
    Ok(step)
}

fn string_list(table: &Table, field: &str) -> Result<Vec<String>, String> {
    match table.get(field) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("field '{field}' must be an array of strings")),
        Some(_) => Err(format!("field '{field}' must be an array of strings")),
    }
}

/// The checks of one step, the same whether it was read or made in code.
fn check_one(step: &Step) -> Result<(), String> {
    let name_chars = step.name.chars().count();
    if name_chars > NAME_MAX_CHARS || step.name.chars().any(char::is_control) {
        return Err(format!(
            "name must be at most {NAME_MAX_CHARS} characters, with no control characters"
        ));
    }
    if step.program.chars().count() > NAME_MAX_CHARS || step.program.chars().any(char::is_control) {
        return Err(format!(
            "program must be at most {NAME_MAX_CHARS} characters, with no control characters"
        ));
    }
    match &step.action {
        Action::Open { command, args } => {
            let fine = !command.trim().is_empty()
                && command.len() <= 512
                && !command.chars().any(char::is_control)
                && args.iter().all(|arg| !arg.contains('\0'));
            if !fine {
                return Err("command must be the command of a program".to_string());
            }
        }
        Action::Url { url } => validate_url(url)?,
        Action::Keys { keys, to } => {
            validate_hotkey(keys)?;
            if let Some(to) = to {
                keys_to::check(to, "to")?;
            }
        }
        Action::Volume { percent } if *percent > 100 => {
            return Err("volume must be a whole number 0 to 100".to_string());
        }
        Action::Volume { .. } => {}
        Action::Wait { seconds } if !(1..=WAIT_MAX_SECS).contains(seconds) => {
            return Err(format!(
                "seconds must be a whole number 1 to {WAIT_MAX_SECS}"
            ));
        }
        Action::Wait { .. } => {}
        Action::Script {
            interpreter,
            script,
        } => {
            validate_script(Some(*interpreter), script)?;
            if script.len() > MAX_SCRIPT_BYTES {
                return Err(format!("script must be at most {MAX_SCRIPT_BYTES} bytes"));
            }
        }
    }
    Ok(())
}

/// The checks of a button's steps: between 1 and `MAX_STEPS` of them, each one fine.
pub(super) fn check(steps: &[Step]) -> Result<(), String> {
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return Err(format!(
            "a button of several steps has 1 to {MAX_STEPS} steps"
        ));
    }
    for (index, step) in steps.iter().enumerate() {
        check_one(step).map_err(|problem| format!("step {}: {problem}", index + 1))?;
    }
    Ok(())
}

/// The fixed sentences a step's reason is one of. A device is given only these, never the
/// words of a program, a script, a path, a key text or a command.
pub const STOPPED_BY_PERSON: &str = "Stopped by a person.";
pub const KEYS_FAILED: &str = "The keys could not be pressed.";
pub const OPEN_FAILED: &str = "The program could not be started.";
pub const LINK_FAILED: &str = "The link could not be opened.";
pub const SOUND_FAILED: &str = "The sound could not be set.";
/// A keys step of a try: no keys are pressed here, the program is not this one.
pub const NOT_PRESSED_HERE: &str = "Not pressed here.";
/// A step before a run that starts at a later step: it is not run again.
pub const NOT_RUN_AGAIN: &str = "Not run again.";
pub const SCRIPT_FAILED: &str = "The script ended with an error.";
pub const SCRIPT_TOO_LONG: &str = "It took too long.";

/// The sentence for keys that were not pressed because the program was not in front.
pub fn not_in_front(program: &str) -> String {
    format!("{program} was not in front, so the keys were not pressed.")
}

/// The sentences a run is refused with, before its first step: nothing has happened.
pub fn not_on_pc(program: &str) -> String {
    format!("Not ready: {program} is not on this PC.")
}

pub const KEYS_NOT_READY: &str = "Not ready: keys can't be pressed on this PC.";
pub const LINK_NOT_READY: &str = "Not ready: links can't be opened on this PC.";
pub const SOUND_NOT_READY: &str = "Not ready: the sound can't be read on this PC.";

pub fn no_desk(program: &str) -> String {
    format!("Not ready: {program} can't be brought forward on this PC.")
}

/// The name a step has on the phone: its own name, else the PC's sentence for it.
pub fn name_of(step: &Step) -> String {
    if !step.name.is_empty() {
        return step.name.clone();
    }
    match &step.action {
        Action::Open { command, .. } => format!("Open {}", program_label(step, command)),
        Action::Url { url } => format!("Open {}", url_host(url).unwrap_or_default()),
        Action::Keys { keys, .. } => format!(
            "Press {}",
            keys.iter()
                .map(|key| capitalised(key))
                .collect::<Vec<_>>()
                .join(" + ")
        ),
        Action::Volume { percent } => format!("Volume {percent}%"),
        Action::Wait { seconds } => format!("Wait {seconds} s"),
        Action::Script { .. } => "Run a script".to_string(),
    }
}

/// The names of all the steps, in order.
pub fn names(steps: &[Step]) -> Vec<String> {
    steps.iter().map(name_of).collect()
}

/// The programs that start other programs: a name of one of these is not the program's name.
const LAUNCHERS: [&str; 13] = [
    "flatpak",
    "snap",
    "gtk-launch",
    "xdg-open",
    "gio",
    "env",
    "sh",
    "bash",
    "python",
    "python3",
    "cmd",
    "powershell",
    "explorer",
];

/// The name of a step's program for the sentences a device sees: the program's own name
/// when the step gives one, else the program's file name (see `program_name`).
pub fn program_label(step: &Step, command: &str) -> String {
    if step.program.is_empty() {
        program_name(command)
    } else {
        step.program.clone()
    }
}

/// The name of the program a keys step goes to, for its sentences.
pub fn keys_program_label(step: &Step, to: &KeysTo) -> String {
    program_label(step, &to.command)
}

/// A program's name for the sentences a device sees: the file name without its folder
/// and its extension. A launcher's name (`flatpak`, `sh`, ...) is not the program's, so
/// is "a program", as is a name that is not plain letters, digits and a few marks.
pub fn program_name(command: &str) -> String {
    let file = command.rsplit(['/', '\\']).next().unwrap_or_default();
    let stem = match file.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.len() <= 4 => stem,
        _ => file,
    };
    let launcher = LAUNCHERS.iter().any(|name| name.eq_ignore_ascii_case(stem));
    let plain = !launcher
        && !stem.is_empty()
        && stem.chars().count() <= NAME_MAX_CHARS
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '+'));
    if plain {
        stem.to_string()
    } else {
        PROGRAM_FALLBACK.to_string()
    }
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The lines of a step's table, as `macros.toml` writes them. Values are TOML text.
pub(super) fn lines(step: &Step) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if !step.name.is_empty() {
        out.push(("name", quote(&step.name)));
    }
    if !step.program.is_empty() {
        out.push(("program", quote(&step.program)));
    }
    match &step.action {
        Action::Open { command, args } => {
            out.push(("kind", quote("open")));
            out.push(("command", quote(command)));
            if !args.is_empty() {
                out.push(("args", string_array(args)));
            }
        }
        Action::Url { url } => {
            out.push(("kind", quote("open")));
            out.push(("url", quote(url)));
        }
        Action::Keys { keys, to } => {
            out.push(("kind", quote("keys")));
            out.push(("keys", string_array(keys)));
            if let Some(to) = to {
                let mut inline = format!("{{ command = {}", quote(&to.command));
                if !to.args.is_empty() {
                    inline.push_str(&format!(", args = {}", string_array(&to.args)));
                }
                inline.push_str(" }");
                out.push(("to", inline));
            }
        }
        Action::Volume { percent } => {
            out.push(("kind", quote("volume")));
            out.push(("volume", percent.to_string()));
        }
        Action::Wait { seconds } => {
            out.push(("kind", quote("wait")));
            out.push(("seconds", seconds.to_string()));
        }
        Action::Script {
            interpreter,
            script,
        } => {
            out.push(("kind", quote("script")));
            out.push(("interpreter", quote(interpreter.as_str())));
            out.push(("script", quote(script)));
        }
    }
    out
}

fn quote(value: &str) -> String {
    Value::String(value.to_string()).to_string()
}

fn string_array(items: &[String]) -> String {
    Value::Array(items.iter().cloned().map(Value::String).collect()).to_string()
}
