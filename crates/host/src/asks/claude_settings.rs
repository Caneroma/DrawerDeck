//! Claude Code's settings file, edited only when the person switches the asks on or off. One
//! entry is added to `hooks.PermissionRequest` and taken out again; everything else stays as it
//! is, byte for byte: the file is edited by the spans of its members, not written again from a
//! parsed copy. A copy of the file is made beside it first (owner-only). A file that is not a
//! JSON object, or whose `hooks` have an unexpected form, is refused and not touched. A
//! symbolic link is followed and stays a link. A file changed meanwhile is read again.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::json_text::{self, TextError};
use super::listen::{KEY_HEADER, PATH};
use super::settings_file::{self, FileError};

/// The copy made beside the settings file the first time the asks are switched on.
pub const COPY_NAME: &str = "settings.json.before-drawerdeck";
/// How long Claude Code waits for the hook: a little over the time the device has.
pub const HOOK_TIMEOUT_SECS: u64 = 65;
/// The event of `hooks` that holds our entry.
const EVENT: &str = "PermissionRequest";
/// How many times a file changed meanwhile is read again before giving up.
const TRIES: usize = 3;
/// The note for a settings file that turns off all hooks.
pub const NOTE_DISABLED: &str = "Claude Code turns off all its hooks in this file, so nothing is asked here until it is switched on.";

/// What the change does to the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Adds the entry for this address and secret, replacing one of ours.
    On { url: String, secret: String },
    /// Takes out our entry.
    Off,
}

/// Why the file could not be changed. The sentence is for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsError {
    NotAnObject,
    HooksUnexpected(&'static str),
    Changed,
    Unreadable,
    Unwritable,
}

impl From<TextError> for SettingsError {
    fn from(error: TextError) -> Self {
        match error {
            TextError::NotAnObject => SettingsError::NotAnObject,
            TextError::HooksUnexpected(what) => SettingsError::HooksUnexpected(what),
        }
    }
}

impl From<FileError> for SettingsError {
    fn from(error: FileError) -> Self {
        match error {
            FileError::Changed => SettingsError::Changed,
            FileError::Unreadable => SettingsError::Unreadable,
            FileError::Unwritable => SettingsError::Unwritable,
        }
    }
}

impl SettingsError {
    pub fn sentence(&self) -> String {
        match self {
            SettingsError::NotAnObject => "Claude Code's settings file is not a JSON object, so DrawerDeck did not change it.".to_string(),
            SettingsError::HooksUnexpected(what) => format!("Claude Code's settings have hooks of an unexpected form ({what}), so DrawerDeck did not change them."),
            SettingsError::Changed => "Claude Code's settings file kept changing, so DrawerDeck did not change it. Try again.".to_string(),
            SettingsError::Unreadable => "Claude Code's settings file could not be read.".to_string(),
            SettingsError::Unwritable => "Claude Code's settings file could not be written.".to_string(),
        }
    }
}

/// The state of the file for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Off { note: Option<&'static str> },
    On { note: Option<&'static str> },
    Refused(String),
}

/// The entry for the hook: the address, the secret in its header, and the time it may take.
fn entry(url: &str, secret: &str) -> Value {
    serde_json::json!({
        "matcher": "*",
        "hooks": [{
            "type": "http",
            "url": url,
            "headers": {KEY_HEADER: secret},
            "timeout": HOOK_TIMEOUT_SECS,
        }]
    })
}

/// Whether an entry of `PermissionRequest` is ours: one of its hooks is an http hook to this
/// listener's path on loopback.
fn is_ours(element: &Value) -> bool {
    element
        .get("hooks")
        .and_then(Value::as_array)
        .is_some_and(|hooks| hooks.iter().any(is_our_hook))
}

fn is_our_url(url: &str) -> bool {
    url.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(port, path)| {
            !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && format!("/{path}") == PATH
        })
}

/// Applies a change to the settings file at `path`.
pub fn apply(path: &Path, change: &Change) -> Result<(), SettingsError> {
    with_change_before_rename(path, change, || {})
}

/// The same, calling `before_rename` after the new text is written and before it replaces the
/// file: the file is read again there, and a change made meanwhile is taken into account.
pub fn with_change_before_rename(
    path: &Path,
    change: &Change,
    mut before_rename: impl FnMut(),
) -> Result<(), SettingsError> {
    for _ in 0..TRIES {
        let original = settings_file::read_optional(path)?;
        let text = match &original {
            Some(bytes) => {
                String::from_utf8(bytes.clone()).map_err(|_| SettingsError::NotAnObject)?
            }
            None => {
                if *change == Change::Off {
                    return Ok(());
                }
                "{}".to_string()
            }
        };
        let edited = edit(&text, change)?;
        if edited == text && original.is_some() {
            return Ok(());
        }
        let copy = match (&original, change) {
            (Some(_), Change::On { .. }) => Some(edit(&text, &Change::Off)?),
            _ => None,
        };
        let written = settings_file::write_checked(
            path,
            original.as_deref(),
            &edited,
            copy.as_deref().map(|text| (COPY_NAME, text)),
            &mut before_rename,
        );
        match written {
            Ok(()) => return Ok(()),
            Err(FileError::Changed) => continue,
            Err(other) => return Err(other.into()),
        }
    }
    Err(SettingsError::Changed)
}

/// The state of the file: off, on, or refused, with a note when Claude Code's own settings
/// turn hooks off or a managed file may override ours.
pub fn read_status(path: &Path, managed: Option<&Path>) -> Status {
    let text = match settings_file::read_optional(path) {
        Ok(None) => {
            return Status::Off {
                note: managed_note(managed),
            };
        }
        Ok(Some(bytes)) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => return Status::Refused(SettingsError::NotAnObject.sentence()),
        },
        Err(error) => return Status::Refused(SettingsError::from(error).sentence()),
    };
    if let Err(error) = edit(&text, &Change::Off) {
        return Status::Refused(error.sentence());
    }
    let value: Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(_) => return Status::Refused(SettingsError::NotAnObject.sentence()),
    };
    let disabled = value.get("disableAllHooks").and_then(Value::as_bool) == Some(true);
    let note = if disabled {
        Some(NOTE_DISABLED)
    } else {
        managed_note(managed)
    };
    let ours = !json_text::ours_of(&value, EVENT, is_ours).is_empty();
    if ours {
        Status::On { note }
    } else {
        Status::Off { note }
    }
}

/// The port and the secret of our entry in the file, when it holds one: what a restart goes on with.
pub fn our_entry(path: &Path) -> Option<(u16, String)> {
    let bytes = settings_file::read_optional(path).ok()??;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let hook = json_text::ours_of(&value, EVENT, is_ours)
        .into_iter()
        .find_map(|element| {
            element
                .get("hooks")?
                .as_array()?
                .iter()
                .find(|hook| is_our_hook(hook))
                .cloned()
        })?;
    let port = hook
        .get("url")?
        .as_str()?
        .strip_prefix("http://127.0.0.1:")?
        .split_once('/')?
        .0
        .parse()
        .ok()?;
    let secret = hook.get("headers")?.get(KEY_HEADER)?.as_str()?.to_string();
    Some((port, secret))
}

fn managed_note(managed: Option<&Path>) -> Option<&'static str> {
    managed
        .filter(|path| path.exists())
        .map(|_| "Managed settings of Claude Code may override this.")
}

/// The text of the file with the change: a parsed check first, then the edits by spans, and
/// the result is checked before it is used (see `check_edit`).
pub(crate) fn edit(text: &str, change: &Change) -> Result<String, SettingsError> {
    let out = edit_unchecked(text, change)?;
    check_edit(text, &out, change)?;
    Ok(out)
}

/// The refusal for an edit that would change more than our entry.
fn unexpected_edit() -> SettingsError {
    SettingsError::HooksUnexpected("the change would touch more than DrawerDeck's entry")
}

/// Whether `edited` is `original` with exactly the change: with On, the one entry of ours that
/// was written and no other; with Off, none. Without our entries the two are equal, an empty
/// list or object that the edit left counting as none. Anything else is refused.
pub(crate) fn check_edit(
    original: &str,
    edited: &str,
    change: &Change,
) -> Result<(), SettingsError> {
    let before: Value = serde_json::from_str(original).map_err(|_| SettingsError::NotAnObject)?;
    let after: Value = serde_json::from_str(edited).map_err(|_| unexpected_edit())?;
    let wanted: Vec<Value> = match change {
        Change::On { url, secret } => vec![entry(url, secret)],
        Change::Off => Vec::new(),
    };
    if json_text::ours_of(&after, EVENT, is_ours) != wanted
        || json_text::without_ours(&before, &[EVENT], is_ours, is_our_hook)
            != json_text::without_ours(&after, &[EVENT], is_ours, is_our_hook)
    {
        return Err(unexpected_edit());
    }
    Ok(())
}

fn edit_unchecked(text: &str, change: &Change) -> Result<String, SettingsError> {
    let value: Value = serde_json::from_str(text).map_err(|_| SettingsError::NotAnObject)?;
    if !value.is_object() {
        return Err(SettingsError::NotAnObject);
    }
    // Take our entries out first: a change puts exactly one back, and Off leaves none.
    let mut out = json_text::remove_ours(text, EVENT, is_ours, is_our_hook)?;
    if *change == Change::Off && out != text {
        // Off leaves what the removal made nothing of: an empty list and hooks that hold only it.
        out = json_text::prune_event(&out, EVENT)?;
    }
    if let Change::On { url, secret } = change {
        out = json_text::add_element(&out, EVENT, &entry(url, secret).to_string())?;
    }
    Ok(out)
}

/// Whether a hook is ours: an http hook to this listener's path on loopback.
fn is_our_hook(hook: &Value) -> bool {
    hook.get("type").and_then(Value::as_str) == Some("http")
        && hook
            .get("url")
            .and_then(Value::as_str)
            .is_some_and(is_our_url)
}

/// The settings file in a Claude Code configuration folder.
pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

#[cfg(test)]
#[path = "claude_settings_tests.rs"]
mod tests;
