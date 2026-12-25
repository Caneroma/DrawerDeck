//! A level button (`kind = "level"`): a wheel or a slider that sets a level, or a
//! wheel that presses keys. Its table `[macros.level]` says what it sets: the
//! PC's sound, the default microphone, one program's sound, the screen
//! brightness, or the keys a wheel presses. Nothing here is sent to phones; what
//! a device learns is `Macro.control` and `Macro.blind`.

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::registry::validate_hotkey;

/// The most bytes of the command of a program.
const MAX_COMMAND_BYTES: usize = 256;
const FIELDS: [&str; 6] = ["of", "how", "command", "args", "right", "left"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelSpec {
    pub of: LevelOf,
    pub how: LevelHow,
    /// The program whose sound a `Program` level sets, as its command is written.
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// For `Keys`: the chord pressed for each step forward.
    #[serde(default)]
    pub right: Vec<String>,
    /// For `Keys`: the chord pressed for each step back.
    #[serde(default)]
    pub left: Vec<String>,
}

/// What a level sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelOf {
    /// The PC's output volume: the same as the Music page's wheel.
    Pc,
    /// The output streams of one program.
    Program,
    /// The default microphone's level.
    Mic,
    /// The screen brightness, never below 5 %.
    Light,
    /// Key presses: one per step, no number.
    Keys,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelHow {
    Wheel,
    Slider,
}

impl LevelOf {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Program => "program",
            Self::Mic => "mic",
            Self::Light => "light",
            Self::Keys => "keys",
        }
    }
}

impl LevelHow {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wheel => "wheel",
            Self::Slider => "slider",
        }
    }
}

/// The table `[macros.level]` as the file has it.
pub(super) fn parse(table: &Table) -> Result<LevelSpec, String> {
    if let Some(key) = table.keys().find(|key| !FIELDS.contains(&key.as_str())) {
        return Err(format!("unknown field 'level.{key}'"));
    }
    let of = match table.get("of") {
        None => return Err("field 'level.of' is required".to_string()),
        Some(Value::String(value)) => match value.as_str() {
            "pc" => LevelOf::Pc,
            "program" => LevelOf::Program,
            "mic" => LevelOf::Mic,
            "light" => LevelOf::Light,
            "keys" => LevelOf::Keys,
            _ => {
                return Err("field 'level.of' must be pc, program, mic, light, or keys".to_string());
            }
        },
        Some(_) => return Err("field 'level.of' must be a string".to_string()),
    };
    let how = match table.get("how") {
        None => return Err("field 'level.how' is required".to_string()),
        Some(Value::String(value)) => match value.as_str() {
            "wheel" => LevelHow::Wheel,
            "slider" => LevelHow::Slider,
            _ => return Err("field 'level.how' must be wheel or slider".to_string()),
        },
        Some(_) => return Err("field 'level.how' must be a string".to_string()),
    };
    let spec = LevelSpec {
        of,
        how,
        command: string_of(table, "command")?.unwrap_or_default(),
        args: strings_of(table, "args")?,
        right: strings_of(table, "right")?,
        left: strings_of(table, "left")?,
    };
    check(&spec)?;
    Ok(spec)
}

fn string_of(table: &Table, field: &str) -> Result<Option<String>, String> {
    match table.get(field) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(format!("field 'level.{field}' must be a string")),
    }
}

fn strings_of(table: &Table, field: &str) -> Result<Vec<String>, String> {
    match table.get(field) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("field 'level.{field}' must be an array of strings")),
        Some(_) => Err(format!("field 'level.{field}' must be an array of strings")),
    }
}

/// Which fields each kind of level takes, and what each must hold.
pub(super) fn check(spec: &LevelSpec) -> Result<(), String> {
    let has_program = !spec.command.is_empty() || !spec.args.is_empty();
    let has_keys = !spec.right.is_empty() || !spec.left.is_empty();
    match spec.of {
        LevelOf::Program => {
            program_command_ok(&spec.command)?;
            if spec
                .args
                .iter()
                .any(|arg| arg.chars().any(char::is_control))
            {
                return Err("field 'level.args' must not contain control characters".to_string());
            }
            if has_keys {
                return Err("field 'level.right' is not valid for of = program".to_string());
            }
        }
        LevelOf::Keys => {
            if spec.how != LevelHow::Wheel {
                return Err("field 'level.how' must be wheel for keys".to_string());
            }
            if has_program {
                return Err("field 'level.command' is not valid for of = keys".to_string());
            }
            for (field, chord) in [("right", &spec.right), ("left", &spec.left)] {
                if chord.is_empty() {
                    return Err(format!("field 'level.{field}' is required for keys"));
                }
                validate_hotkey(chord)
                    .map_err(|problem| format!("field 'level.{field}': {problem}"))?;
            }
        }
        LevelOf::Pc | LevelOf::Mic | LevelOf::Light => {
            if has_program {
                return Err(format!(
                    "field 'level.command' is not valid for of = {}",
                    spec.of.as_str()
                ));
            }
            if has_keys {
                return Err(format!(
                    "field 'level.right' is not valid for of = {}",
                    spec.of.as_str()
                ));
            }
        }
    }
    Ok(())
}

/// The command must name something, be short, and have no control characters.
fn program_command_ok(command: &str) -> Result<(), String> {
    let fine = !command.trim().is_empty()
        && command.len() <= MAX_COMMAND_BYTES
        && !command.chars().any(char::is_control);
    fine.then_some(())
        .ok_or_else(|| "field 'level.command' is not the command of a program".to_string())
}

/// The keys of `[macros.level]` as the file is written: key and TOML value text.
pub(super) fn lines(spec: &LevelSpec) -> Vec<(&'static str, String)> {
    let quote = |value: &str| Value::String(value.to_string()).to_string();
    let list = |items: &[String]| {
        Value::Array(items.iter().cloned().map(Value::String).collect()).to_string()
    };
    let mut out = vec![
        ("of", quote(spec.of.as_str())),
        ("how", quote(spec.how.as_str())),
    ];
    if !spec.command.is_empty() {
        out.push(("command", quote(&spec.command)));
    }
    if !spec.args.is_empty() {
        out.push(("args", list(&spec.args)));
    }
    if !spec.right.is_empty() {
        out.push(("right", list(&spec.right)));
    }
    if !spec.left.is_empty() {
        out.push(("left", list(&spec.left)));
    }
    out
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
