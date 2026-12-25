//! The program a keys button goes to first, `[macros.to]`, and the program whose
//! microphone a mic button mutes, `[macros.of]`. Both are an optional table of
//! their button with the command and arguments of the program, as
//! `[macros.switch]` takes its own. The program is found by the processes it
//! runs. For `to` it is brought forward before the keys are pressed, and put
//! back after (see `program_keys`). Nothing here is sent to phones.

use serde::{Deserialize, Serialize};
use toml::{Table, Value};

/// The most bytes of the command of a program.
const MAX_COMMAND_BYTES: usize = 256;

/// A program that a keys button brings forward before it presses its keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeysTo {
    /// The program as its command is written: a name, or a path to its file.
    pub command: String,
    /// The arguments it is started with, which tell it from others of its file.
    #[serde(default)]
    pub args: Vec<String>,
}

/// The table of the field `field` (`to` or `of`) as the file has it.
pub(super) fn parse(table: &Table, field: &str) -> Result<KeysTo, String> {
    if let Some(key) = table
        .keys()
        .find(|key| !matches!(key.as_str(), "command" | "args"))
    {
        return Err(format!("unknown field '{field}.{key}'"));
    }
    let command = match table.get("command") {
        None => return Err(format!("field '{field}.command' is required")),
        Some(Value::String(command)) => command.clone(),
        Some(_) => return Err(format!("field '{field}.command' must be a string")),
    };
    let args = match table.get("args") {
        None => Vec::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| item.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("field '{field}.args' must be an array of strings"))?,
        Some(_) => return Err(format!("field '{field}.args' must be an array of strings")),
    };
    let to = KeysTo { command, args };
    check(&to, field)?;
    Ok(to)
}

/// The command must name something, be short, and have no control characters.
pub(super) fn check(to: &KeysTo, field: &str) -> Result<(), String> {
    let fine = !to.command.trim().is_empty()
        && to.command.len() <= MAX_COMMAND_BYTES
        && !to.command.chars().any(char::is_control);
    fine.then_some(())
        .ok_or_else(|| format!("field '{field}.command' is not the command of a program"))
}

#[cfg(test)]
#[path = "keys_to_tests.rs"]
mod tests;
