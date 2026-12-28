//! Codex's `hooks.json`, edited only when the person switches Codex on or off. Our entries are one
//! command for each event, `<this program> drawerdeck-codex-hook`: the command text holds no port, secret or
//! version, so Codex's trust of it (given once with `/hooks`) stays valid. Foreign entries stay in
//! their order. A file that is not a JSON object, or whose `hooks` have an unexpected form, is
//! refused and not touched. The first change makes a copy beside the file (owner-only), and the
//! file is written beside and moved over.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::asks::json_text::{self, TextError};
use crate::asks::settings_file::{self, FileError};

/// The copy made beside the file before the first change.
pub const COPY_NAME: &str = "hooks.json.before-drawerdeck";
/// The events that get our command.
pub const EVENTS: [&str; 7] = [
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "PostToolUse",
    "Stop",
    "Interrupt",
    "SessionEnd",
];
/// How many times a file changed meanwhile is read again before giving up.
const TRIES: usize = 3;
/// The argument that tells the program to run the hook.
pub const ARGUMENT: &str = "drawerdeck-codex-hook";
/// Codex's waiting time for each event: a permission request waits for the device, the two
/// last events get a short one.
const PERMISSION_TIMEOUT_SECS: u64 = 65;
const SHORT_TIMEOUT_SECS: u64 = 3;
const TIMEOUT_SECS: u64 = 5;

/// What the change does to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Adds our entries, replacing ours; `program` is this program's path.
    On { program: PathBuf },
    /// Takes our entries out again.
    Off,
}

/// The state of the file for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Off,
    On,
    Refused(String),
}

/// Why the file could not be changed. The sentence is for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HooksError {
    NotAnObject,
    HooksUnexpected(&'static str),
    Unreadable,
    Unwritable,
}

impl From<TextError> for HooksError {
    fn from(error: TextError) -> Self {
        match error {
            TextError::NotAnObject => HooksError::NotAnObject,
            TextError::HooksUnexpected(what) => HooksError::HooksUnexpected(what),
        }
    }
}

impl From<FileError> for HooksError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::Unreadable | FileError::Changed => HooksError::Unreadable,
            FileError::Unwritable => HooksError::Unwritable,
        }
    }
}

impl HooksError {
    pub fn sentence(&self) -> String {
        match self {
            HooksError::NotAnObject => {
                "Codex's hooks file is not a JSON object, so DrawerDeck did not change it."
                    .to_string()
            }
            HooksError::HooksUnexpected(what) => format!(
                "Codex's hooks file has hooks of an unexpected form ({what}), so DrawerDeck did not change them."
            ),
            HooksError::Unreadable => "Codex's hooks file could not be read.".to_string(),
            HooksError::Unwritable => "Codex's hooks file could not be written.".to_string(),
        }
    }
}

/// `hooks.json` in Codex's home: `CODEX_HOME` when it is set, else `~/.codex`.
pub fn hooks_path(codex_home: &Path) -> PathBuf {
    codex_home.join("hooks.json")
}

/// Codex's home folder as Codex finds it.
pub fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|home| home.join(".codex")))
        .unwrap_or_else(|| PathBuf::from(".codex"))
}

/// The path this program runs from: the AppImage's own file when there is one, else the binary.
pub fn own_program() -> PathBuf {
    std::env::var_os("APPIMAGE")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_else(|| PathBuf::from("drawerdeck"))
}

/// The command for Unix: the program's path, quoted for a shell when it needs it, then the argument.
pub fn command_text(program: &Path) -> String {
    let text = program.to_string_lossy();
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:".contains(c));
    let quoted = if plain {
        text.into_owned()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    };
    format!("{quoted} {ARGUMENT}")
}

/// The command for Windows: the program's path in double quotes, then the argument.
pub fn command_windows_text(program: &Path) -> String {
    format!("\"{}\" {ARGUMENT}", program.to_string_lossy())
}

/// Whether a command is ours: its last argument is ours, whatever the program's name is (a renamed
/// program keeps its entries), and a program comes before it.
fn is_our_command(command: &str) -> bool {
    let Some((head, last)) = command.trim().rsplit_once(char::is_whitespace) else {
        return false;
    };
    last == ARGUMENT && !head.trim().is_empty()
}

fn is_our_hook(hook: &Value) -> bool {
    ["command", "commandWindows"].iter().any(|key| {
        hook.get(*key)
            .and_then(Value::as_str)
            .is_some_and(is_our_command)
    })
}

/// Our entry for one event: a single command hook, with the time Codex gives it.
fn entry(event: &str, program: &Path) -> Value {
    let timeout = match event {
        "PermissionRequest" => PERMISSION_TIMEOUT_SECS,
        "Interrupt" | "SessionEnd" => SHORT_TIMEOUT_SECS,
        _ => TIMEOUT_SECS,
    };
    let mut element = Map::new();
    if event == "PermissionRequest" {
        element.insert("matcher".into(), json!("*"));
    }
    element.insert(
        "hooks".into(),
        json!([{
            "type": "command",
            "command": command_text(program),
            "commandWindows": command_windows_text(program),
            "timeout": timeout,
        }]),
    );
    Value::Object(element)
}

fn is_ours(element: &Value) -> bool {
    element
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hooks| hooks.iter().any(is_our_hook))
}

/// The state of the file.
pub fn read_status(path: &Path) -> Status {
    let value = match read_value(path) {
        Ok(None) => return Status::Off,
        Ok(Some(value)) => value,
        Err(error) => return Status::Refused(error.sentence()),
    };
    match check_shape(&value) {
        Err(error) => Status::Refused(error.sentence()),
        Ok(()) => {
            if EVENTS
                .iter()
                .any(|event| !json_text::ours_of(&value, event, is_ours).is_empty())
            {
                Status::On
            } else {
                Status::Off
            }
        }
    }
}

/// Applies the change to the file at `path`, edited by its spans as Claude Code's settings are:
/// what the change does not name stays byte for byte. Nothing is written when the file would
/// not change, and a file changed meanwhile is read again.
pub fn apply(path: &Path, change: &Change) -> Result<(), HooksError> {
    for _ in 0..TRIES {
        let original = settings_file::read_optional(path)?;
        let text = match &original {
            Some(bytes) => String::from_utf8(bytes.clone()).map_err(|_| HooksError::NotAnObject)?,
            None => {
                if *change == Change::Off {
                    return Ok(());
                }
                "{}".to_string()
            }
        };
        let root: Value = serde_json::from_str(&text).map_err(|_| HooksError::NotAnObject)?;
        check_shape(&root)?;
        let without = without_ours(&text)?;
        let edited = match change {
            Change::On { program } => {
                let mut out = without.clone();
                for event in EVENTS {
                    out = json_text::add_element(&out, event, &entry(event, program).to_string())?;
                }
                out
            }
            Change::Off => without.clone(),
        };
        if edited == text {
            return Ok(());
        }
        check_result(&text, &edited, change)?;
        // The copy is the file without our entries, made when the first change of the file comes.
        let copy_path = path.with_file_name(COPY_NAME);
        let copy = match &original {
            Some(_) if !copy_path.exists() => Some((COPY_NAME, without.as_str())),
            _ => None,
        };
        // Codex may be installed and not run yet: its folder is made when the hook is switched on.
        if matches!(change, Change::On { .. })
            && let Some(dir) = path.parent()
        {
            fs::create_dir_all(dir).map_err(|_| HooksError::Unwritable)?;
        }
        match settings_file::write_checked(path, original.as_deref(), &edited, copy, &mut || {}) {
            Ok(()) => return Ok(()),
            Err(FileError::Changed) => continue,
            Err(other) => return Err(other.into()),
        }
    }
    Err(HooksError::Unreadable)
}

/// The text without our entries: each of our elements and hooks taken out, and what that left
/// empty taken away when the change is Off, as Claude Code's settings do.
fn without_ours(text: &str) -> Result<String, HooksError> {
    let mut out = text.to_string();
    for event in EVENTS {
        out = json_text::remove_ours(&out, event, is_ours, is_our_hook)?;
    }
    if out != text {
        for event in EVENTS {
            out = json_text::prune_event(&out, event)?;
        }
    }
    Ok(out)
}

/// The edit is refused when it would change more than our entries: the parsed file without them
/// must be the same before and after, and ours must be exactly the wanted ones.
fn check_result(original: &str, edited: &str, change: &Change) -> Result<(), HooksError> {
    let before: Value = serde_json::from_str(original).map_err(|_| HooksError::NotAnObject)?;
    let after: Value = serde_json::from_str(edited)
        .map_err(|_| HooksError::HooksUnexpected("the change would touch more than ours"))?;
    for event in EVENTS {
        let wanted: Vec<Value> = match change {
            Change::On { program } => vec![entry(event, program)],
            Change::Off => Vec::new(),
        };
        if json_text::ours_of(&after, event, is_ours) != wanted {
            return Err(HooksError::HooksUnexpected(
                "the change would touch more than ours",
            ));
        }
    }
    if json_text::without_ours(&before, &EVENTS, is_ours, is_our_hook)
        != json_text::without_ours(&after, &EVENTS, is_ours, is_our_hook)
    {
        return Err(HooksError::HooksUnexpected(
            "the change would touch more than ours",
        ));
    }
    Ok(())
}

/// The file's JSON, or None when there is no file.
fn read_value(path: &Path) -> Result<Option<Value>, HooksError> {
    match settings_file::read_optional(path)? {
        None => Ok(None),
        Some(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|_| HooksError::NotAnObject),
    }
}

/// The root is an object, `hooks` is absent or an object, and each event we use is absent or a list
/// of objects, each with a list of hooks when it has one.
fn check_shape(root: &Value) -> Result<(), HooksError> {
    let object = root.as_object().ok_or(HooksError::NotAnObject)?;
    let Some(hooks) = object.get("hooks") else {
        return Ok(());
    };
    let hooks = hooks
        .as_object()
        .ok_or(HooksError::HooksUnexpected("hooks is not an object"))?;
    for event in EVENTS {
        let Some(list) = hooks.get(event) else {
            continue;
        };
        let list = list
            .as_array()
            .ok_or(HooksError::HooksUnexpected("an event is not a list"))?;
        for element in list {
            let element = element
                .as_object()
                .ok_or(HooksError::HooksUnexpected("an entry is not an object"))?;
            if let Some(hooks) = element.get("hooks")
                && !hooks.is_array()
            {
                return Err(HooksError::HooksUnexpected(
                    "an entry's hooks are not a list",
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "codex_hooks_tests.rs"]
mod tests;
