//! Claude Code's settings file, edited only when the person switches the asks on or off. One
//! entry is added to `hooks.PermissionRequest` and taken out again; everything else stays as it
//! is, byte for byte: the file is edited by the spans of its members, not written again from a
//! parsed copy. A copy of the file is made beside it first (owner-only). A file that is not a
//! JSON object, or whose `hooks` have an unexpected form, is refused and not touched. A
//! symbolic link is followed and stays a link. A file changed meanwhile is read again.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::listen::{KEY_HEADER, PATH};

/// The copy made beside the settings file the first time the asks are switched on.
pub const COPY_NAME: &str = "settings.json.before-drawerdeck";
/// How long Claude Code waits for the hook: a little over the time the device has.
pub const HOOK_TIMEOUT_SECS: u64 = 65;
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
        let original = read_optional(path)?;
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
        let written = write_checked(
            path,
            original.as_deref(),
            &edited,
            copy.as_deref(),
            &mut before_rename,
        );
        match written {
            Ok(()) => return Ok(()),
            Err(SettingsError::Changed) => continue,
            Err(other) => return Err(other),
        }
    }
    Err(SettingsError::Changed)
}

/// The state of the file: off, on, or refused, with a note when Claude Code's own settings
/// turn hooks off or a managed file may override ours.
pub fn read_status(path: &Path, managed: Option<&Path>) -> Status {
    let text = match read_optional(path) {
        Ok(None) => {
            return Status::Off {
                note: managed_note(managed),
            };
        }
        Ok(Some(bytes)) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(_) => return Status::Refused(SettingsError::NotAnObject.sentence()),
        },
        Err(error) => return Status::Refused(error.sentence()),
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
    let ours = value
        .get("hooks")
        .and_then(|hooks| hooks.get("PermissionRequest"))
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().any(is_ours));
    if ours {
        Status::On { note }
    } else {
        Status::Off { note }
    }
}

/// The port and the secret of our entry in the file, when it holds one: what a restart goes on with.
pub fn our_entry(path: &Path) -> Option<(u16, String)> {
    let bytes = read_optional(path).ok()??;
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let hook = ours_of(&value).into_iter().find_map(|element| {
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
fn edit(text: &str, change: &Change) -> Result<String, SettingsError> {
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
    if ours_of(&after) != wanted || without_ours(&before) != without_ours(&after) {
        return Err(unexpected_edit());
    }
    Ok(())
}

/// The entries of `hooks.PermissionRequest` that are ours.
fn ours_of(value: &Value) -> Vec<Value> {
    value
        .get("hooks")
        .and_then(|hooks| hooks.get("PermissionRequest"))
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter(|element| is_ours(element))
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// The value without our hooks: an entry that holds only ours is taken out, one that holds
/// others loses only ours, and an empty list or object left is taken out.
fn without_ours(value: &Value) -> Value {
    let mut value = value.clone();
    let hooks_empty = match value.get_mut("hooks").and_then(Value::as_object_mut) {
        Some(hooks) => {
            strip_list(hooks);
            hooks.is_empty()
        }
        None => false,
    };
    if hooks_empty && let Some(root) = value.as_object_mut() {
        root.remove("hooks");
    }
    value
}

fn strip_list(hooks: &mut serde_json::Map<String, Value>) {
    let Some(list) = hooks
        .get_mut("PermissionRequest")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let kept: Vec<Value> = list
        .iter()
        .filter_map(|element| {
            if !is_ours(element) {
                return Some(element.clone());
            }
            let others: Vec<Value> = element
                .get("hooks")
                .and_then(Value::as_array)
                .map(|hooks| {
                    hooks
                        .iter()
                        .filter(|hook| !is_our_hook(hook))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            (!others.is_empty()).then(|| {
                let mut element = element.clone();
                element["hooks"] = Value::Array(others);
                element
            })
        })
        .collect();
    *list = kept;
    if list.is_empty() {
        hooks.remove("PermissionRequest");
    }
}

fn edit_unchecked(text: &str, change: &Change) -> Result<String, SettingsError> {
    let value: Value = serde_json::from_str(text).map_err(|_| SettingsError::NotAnObject)?;
    if !value.is_object() {
        return Err(SettingsError::NotAnObject);
    }
    let mut out = text.to_string();
    // Take our entries out first: a change puts exactly one back, and Off leaves none.
    loop {
        let root = object_at(&out, first_non_ws(&out).ok_or(SettingsError::NotAnObject)?)
            .ok_or(SettingsError::NotAnObject)?;
        let Some(hooks) = find_member(&root, "hooks") else {
            break;
        };
        let hooks_obj = object_at(&out, hooks.start)
            .ok_or(SettingsError::HooksUnexpected("hooks is not an object"))?;
        let Some(list) = find_member(&hooks_obj, "PermissionRequest") else {
            break;
        };
        let elements = array_at(&out, list.start).ok_or(SettingsError::HooksUnexpected(
            "PermissionRequest is not a list",
        ))?;
        let Some(index) = elements.iter().position(|e| is_ours(&parse_span(&out, e))) else {
            break;
        };
        let element = elements[index];
        let inner = hook_spans(&out, element)?;
        let hooks: Vec<Value> = inner.iter().map(|span| parse_span(&out, span)).collect();
        if let Some(at) = hooks.iter().position(is_our_hook)
            && hooks.iter().any(|hook| !is_our_hook(hook))
        {
            // The entry holds somebody else's hook too: only ours goes.
            out = remove_element(&out, &inner, at);
            continue;
        }
        out = remove_element(&out, &elements, index);
        // Off leaves what it made nothing of: an empty list and hooks that hold only it are taken away.
        if *change == Change::Off {
            out = prune_empty_hooks(&out)?;
        }
    }
    if let Change::On { url, secret } = change {
        out = add_entry(&out, &entry(url, secret).to_string())?;
    }
    Ok(out)
}

/// The spans of the hooks of one entry of `PermissionRequest`.
fn hook_spans(text: &str, element: Span) -> Result<Vec<Span>, SettingsError> {
    let object = object_at(text, element.start)
        .ok_or(SettingsError::HooksUnexpected("an entry is not an object"))?;
    let Some(hooks) = find_member(&object, "hooks") else {
        return Ok(Vec::new());
    };
    array_at(text, hooks.start).ok_or(SettingsError::HooksUnexpected(
        "the hooks of an entry are not a list",
    ))
}

/// Whether a hook is ours: an http hook to this listener's path on loopback.
fn is_our_hook(hook: &Value) -> bool {
    hook.get("type").and_then(Value::as_str) == Some("http")
        && hook
            .get("url")
            .and_then(Value::as_str)
            .is_some_and(is_our_url)
}

/// Adds the entry at the end of `hooks.PermissionRequest`, creating what is missing.
fn add_entry(text: &str, entry_json: &str) -> Result<String, SettingsError> {
    let root_open = first_non_ws(text).ok_or(SettingsError::NotAnObject)?;
    let root = object_at(text, root_open).ok_or(SettingsError::NotAnObject)?;
    let Some(hooks) = find_member(&root, "hooks") else {
        let member = format!("\"hooks\": {{\"PermissionRequest\": [{entry_json}]}}");
        return Ok(insert_member(text, &root, &member));
    };
    let hooks_obj = object_at(text, hooks.start)
        .ok_or(SettingsError::HooksUnexpected("hooks is not an object"))?;
    let Some(list) = find_member(&hooks_obj, "PermissionRequest") else {
        let member = format!("\"PermissionRequest\": [{entry_json}]");
        return Ok(insert_member(text, &hooks_obj, &member));
    };
    let elements = array_at(text, list.start).ok_or(SettingsError::HooksUnexpected(
        "PermissionRequest is not a list",
    ))?;
    Ok(match elements.last() {
        None => insert_at(text, list.start + 1, entry_json),
        Some(last) => insert_at(text, last.end, &format!(", {entry_json}")),
    })
}

/// Takes out the member of a list that is one of ours, with the comma that goes with it.
fn remove_element(text: &str, elements: &[Span], index: usize) -> String {
    let element = elements[index];
    let (from, to) = if let Some(next) = elements.get(index + 1) {
        (element.start, next.start)
    } else if index > 0 {
        (elements[index - 1].end, element.end)
    } else {
        (element.start, element.end)
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..from]);
    out.push_str(&text[to..]);
    out
}

/// After Off: a `PermissionRequest` list left empty, and a `hooks` object that holds nothing
/// else, are taken away, so that a file that had none is as it was.
fn prune_empty_hooks(text: &str) -> Result<String, SettingsError> {
    let root_open = first_non_ws(text).ok_or(SettingsError::NotAnObject)?;
    let root = object_at(text, root_open).ok_or(SettingsError::NotAnObject)?;
    let Some(hooks) = find_member(&root, "hooks") else {
        return Ok(text.to_string());
    };
    let hooks_obj = object_at(text, hooks.start)
        .ok_or(SettingsError::HooksUnexpected("hooks is not an object"))?;
    let Some(list) = find_member(&hooks_obj, "PermissionRequest") else {
        return Ok(text.to_string());
    };
    let elements = array_at(text, list.start).ok_or(SettingsError::HooksUnexpected(
        "PermissionRequest is not a list",
    ))?;
    if !elements.is_empty() {
        return Ok(text.to_string());
    }
    if hooks_obj.members.len() == 1 {
        let without = remove_member(text, &root, hooks.key_start, hooks.end);
        return Ok(without);
    }
    Ok(remove_member(text, &hooks_obj, list.key_start, list.end))
}

fn remove_member(text: &str, object: &Object, key_start: usize, value_end: usize) -> String {
    let index = object
        .members
        .iter()
        .position(|m| m.key_start == key_start)
        .unwrap_or_default();
    let (from, to) = if let Some(next) = object.members.get(index + 1) {
        (key_start, next.key_start)
    } else if index > 0 {
        (object.members[index - 1].end, value_end)
    } else {
        (key_start, value_end)
    };
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..from]);
    out.push_str(&text[to..]);
    out
}

fn insert_member(text: &str, object: &Object, member: &str) -> String {
    match object.members.last() {
        None => insert_at(text, object.open + 1, member),
        Some(last) => insert_at(text, last.end, &format!(", {member}")),
    }
}

fn insert_at(text: &str, at: usize, piece: &str) -> String {
    let mut out = String::with_capacity(text.len() + piece.len());
    out.push_str(&text[..at]);
    out.push_str(piece);
    out.push_str(&text[at..]);
    out
}

/// A byte range of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

/// A member of an object: its key's start, its value's span.
#[derive(Debug, Clone)]
pub struct Member {
    pub key: String,
    pub key_start: usize,
    pub start: usize,
    pub end: usize,
}

/// An object's braces and members.
#[derive(Debug, Clone)]
pub struct Object {
    pub open: usize,
    pub members: Vec<Member>,
}

fn find_member(object: &Object, key: &str) -> Option<Member> {
    object.members.iter().find(|m| m.key == key).cloned()
}

fn parse_span(text: &str, span: &Span) -> Value {
    serde_json::from_str(&text[span.start..span.end]).unwrap_or(Value::Null)
}

fn first_non_ws(text: &str) -> Option<usize> {
    text.bytes().position(|b| !b.is_ascii_whitespace())
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// The end of the JSON value that starts at `i`, found without reading its meaning.
fn value_end(bytes: &[u8], i: usize) -> Option<usize> {
    match *bytes.get(i)? {
        b'"' => string_end(bytes, i),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut j = i;
            while j < bytes.len() {
                match bytes[j] {
                    b'"' => j = string_end(bytes, j)? - 1,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            None
        }
        _ => {
            let mut j = i;
            while j < bytes.len()
                && !matches!(bytes[j], b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
            {
                j += 1;
            }
            Some(j)
        }
    }
}

/// The index after the closing quote of the string that opens at `i`.
fn string_end(bytes: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while j < bytes.len() {
        match bytes[j] {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
    None
}

/// The members of the object that opens at `open`.
fn object_at(text: &str, open: usize) -> Option<Object> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'{') {
        return None;
    }
    let mut members = Vec::new();
    let mut i = skip_ws(bytes, open + 1);
    loop {
        if *bytes.get(i)? == b'}' {
            return Some(Object { open, members });
        }
        let key_start = i;
        let key_end = string_end(bytes, i)?;
        let key: String = serde_json::from_str(&text[key_start..key_end]).ok()?;
        i = skip_ws(bytes, key_end);
        if *bytes.get(i)? != b':' {
            return None;
        }
        let start = skip_ws(bytes, i + 1);
        let end = value_end(bytes, start)?;
        members.push(Member {
            key,
            key_start,
            start,
            end,
        });
        i = skip_ws(bytes, end);
        match *bytes.get(i)? {
            b',' => i = skip_ws(bytes, i + 1),
            b'}' => return Some(Object { open, members }),
            _ => return None,
        }
    }
}

/// The elements of the array that opens at `open`.
fn array_at(text: &str, open: usize) -> Option<Vec<Span>> {
    let bytes = text.as_bytes();
    if bytes.get(open) != Some(&b'[') {
        return None;
    }
    let mut elements = Vec::new();
    let mut i = skip_ws(bytes, open + 1);
    loop {
        if *bytes.get(i)? == b']' {
            return Some(elements);
        }
        let end = value_end(bytes, i)?;
        elements.push(Span { start: i, end });
        i = skip_ws(bytes, end);
        match *bytes.get(i)? {
            b',' => i = skip_ws(bytes, i + 1),
            b']' => return Some(elements),
            _ => return None,
        }
    }
}

/// Reads a file's bytes: None when it does not exist. A symbolic link that points nowhere is
/// refused, so that no file is made where a link was.
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, SettingsError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if fs::symlink_metadata(path).is_ok() {
                return Err(SettingsError::Unreadable);
            }
            Ok(None)
        }
        Err(_) => Err(SettingsError::Unreadable),
    }
}

/// Writes the new text beside the file and moves it over the file, when the file still holds
/// the text it held when it was read. Follows a symbolic link. Owner-only when new.
fn write_checked(
    path: &Path,
    original: Option<&[u8]>,
    new: &str,
    copy: Option<&str>,
    before_rename: &mut impl FnMut(),
) -> Result<(), SettingsError> {
    let target = match fs::canonicalize(path) {
        Ok(target) => target,
        Err(_) if fs::symlink_metadata(path).is_ok() => return Err(SettingsError::Unwritable),
        Err(_) => path.to_path_buf(),
    };
    let dir = target
        .parent()
        .ok_or(SettingsError::Unwritable)?
        .to_path_buf();
    if let Some(text) = copy {
        keep_copy(&dir, text)?;
    }
    let mode = match fs::metadata(&target) {
        Ok(meta) => permissions_mode(&meta),
        Err(_) => 0o600,
    };
    let temp = dir.join(format!(".settings.json.drawerdeck-{}.tmp", random_hex()));
    write_new_file(&temp, new.as_bytes(), mode).map_err(|_| SettingsError::Unwritable)?;
    before_rename();
    let now = read_optional(&target).map_err(|_| {
        let _ = fs::remove_file(&temp);
        SettingsError::Unreadable
    })?;
    if now.as_deref() != original {
        let _ = fs::remove_file(&temp);
        return Err(SettingsError::Changed);
    }
    fs::rename(&temp, &target).map_err(|_| {
        let _ = fs::remove_file(&temp);
        SettingsError::Unwritable
    })
}

/// The copy beside the file, made at each switching on: the file as it is without our entry.
/// Written beside the copy's place and moved over it, owner-only.
fn keep_copy(dir: &Path, text: &str) -> Result<(), SettingsError> {
    let copy = dir.join(COPY_NAME);
    let temp = dir.join(format!(".{COPY_NAME}-{}.tmp", random_hex()));
    write_new_file(&temp, text.as_bytes(), 0o600).map_err(|_| SettingsError::Unwritable)?;
    fs::rename(&temp, &copy).map_err(|_| {
        let _ = fs::remove_file(&temp);
        SettingsError::Unwritable
    })
}

fn write_new_file(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(unix)]
fn permissions_mode(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777
}

#[cfg(not(unix))]
fn permissions_mode(_: &fs::Metadata) -> u32 {
    0o600
}

fn random_hex() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 8];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// The settings file in a Claude Code configuration folder.
pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

#[cfg(test)]
#[path = "claude_settings_tests.rs"]
mod tests;
