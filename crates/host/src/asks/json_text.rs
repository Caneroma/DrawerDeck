//! JSON text edited by its spans: an object's members and an array's elements are found by
//! their bytes, so a change touches only what it names and everything else stays byte for byte.
//! Shared by the hook files of Claude Code and Codex. Each edit works on one hook event of
//! `hooks`; the functions name the event, and the callers say which entries are theirs.

use serde_json::{Map, Value};

use super::settings_file::FileError;

/// Why a text cannot be edited: it is not a JSON object, or its `hooks` have another form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextError {
    NotAnObject,
    HooksUnexpected(&'static str),
}

impl From<TextError> for FileError {
    fn from(_: TextError) -> Self {
        FileError::Unreadable
    }
}

/// Takes out of `hooks.<event>` every element that `ours_element` names, and in an element that
/// holds others too only the hooks that `ours_hook` names. Nothing else changes.
pub(crate) fn remove_ours(
    text: &str,
    event: &str,
    ours_element: fn(&Value) -> bool,
    ours_hook: fn(&Value) -> bool,
) -> Result<String, TextError> {
    let mut out = text.to_string();
    loop {
        let root = object_at(&out, first_non_ws(&out).ok_or(TextError::NotAnObject)?)
            .ok_or(TextError::NotAnObject)?;
        let Some(hooks) = find_member(&root, "hooks") else {
            break;
        };
        let hooks_obj = object_at(&out, hooks.start)
            .ok_or(TextError::HooksUnexpected("hooks is not an object"))?;
        let Some(list) = find_member(&hooks_obj, event) else {
            break;
        };
        let elements = array_at(&out, list.start)
            .ok_or(TextError::HooksUnexpected("an event is not a list"))?;
        let Some(index) = elements
            .iter()
            .position(|e| ours_element(&parse_span(&out, e)))
        else {
            break;
        };
        let inner = hook_spans(&out, elements[index])?;
        let hooks: Vec<Value> = inner.iter().map(|span| parse_span(&out, span)).collect();
        if let Some(at) = hooks.iter().position(ours_hook)
            && hooks.iter().any(|hook| !ours_hook(hook))
        {
            // The entry holds somebody else's hook too: only ours goes.
            out = remove_element(&out, &inner, at);
            continue;
        }
        out = remove_element(&out, &elements, index);
    }
    Ok(out)
}

/// Adds `entry_json` at the end of `hooks.<event>`, creating what is missing.
pub(crate) fn add_element(text: &str, event: &str, entry_json: &str) -> Result<String, TextError> {
    let root_open = first_non_ws(text).ok_or(TextError::NotAnObject)?;
    let root = object_at(text, root_open).ok_or(TextError::NotAnObject)?;
    let Some(hooks) = find_member(&root, "hooks") else {
        let member = format!("\"hooks\": {{\"{event}\": [{entry_json}]}}");
        return Ok(insert_member(text, &root, &member));
    };
    let hooks_obj =
        object_at(text, hooks.start).ok_or(TextError::HooksUnexpected("hooks is not an object"))?;
    let Some(list) = find_member(&hooks_obj, event) else {
        let member = format!("\"{event}\": [{entry_json}]");
        return Ok(insert_member(text, &hooks_obj, &member));
    };
    let elements =
        array_at(text, list.start).ok_or(TextError::HooksUnexpected("an event is not a list"))?;
    Ok(match elements.last() {
        None => insert_at(text, list.start + 1, entry_json),
        Some(last) => insert_at(text, last.end, &format!(", {entry_json}")),
    })
}

/// After a removal: the `hooks.<event>` list when it is empty, and the `hooks` object when it
/// holds nothing else, are taken away, so that a file that had none is as it was.
pub(crate) fn prune_event(text: &str, event: &str) -> Result<String, TextError> {
    let root_open = first_non_ws(text).ok_or(TextError::NotAnObject)?;
    let root = object_at(text, root_open).ok_or(TextError::NotAnObject)?;
    let Some(hooks) = find_member(&root, "hooks") else {
        return Ok(text.to_string());
    };
    let hooks_obj =
        object_at(text, hooks.start).ok_or(TextError::HooksUnexpected("hooks is not an object"))?;
    let Some(list) = find_member(&hooks_obj, event) else {
        return Ok(text.to_string());
    };
    let elements =
        array_at(text, list.start).ok_or(TextError::HooksUnexpected("an event is not a list"))?;
    if !elements.is_empty() {
        return Ok(text.to_string());
    }
    if hooks_obj.members.len() == 1 {
        return Ok(remove_member(text, &root, hooks.key_start, hooks.end));
    }
    Ok(remove_member(text, &hooks_obj, list.key_start, list.end))
}

/// The elements of `hooks.<event>` that `ours_element` names, as values.
pub(crate) fn ours_of(value: &Value, event: &str, ours_element: fn(&Value) -> bool) -> Vec<Value> {
    value
        .get("hooks")
        .and_then(|hooks| hooks.get(event))
        .and_then(Value::as_array)
        .map(|list| list.iter().filter(|e| ours_element(e)).cloned().collect())
        .unwrap_or_default()
}

/// The value without our hooks, for the events given: an element that holds only ours is taken
/// out, one that holds others loses only ours, and an empty list or object left is taken out.
pub(crate) fn without_ours(
    value: &Value,
    events: &[&str],
    ours_element: fn(&Value) -> bool,
    ours_hook: fn(&Value) -> bool,
) -> Value {
    let mut value = value.clone();
    let hooks_empty = match value.get_mut("hooks").and_then(Value::as_object_mut) {
        Some(hooks) => {
            for event in events {
                strip_list(hooks, event, ours_element, ours_hook);
            }
            hooks.is_empty()
        }
        None => false,
    };
    if hooks_empty && let Some(root) = value.as_object_mut() {
        root.remove("hooks");
    }
    value
}

fn strip_list(
    hooks: &mut Map<String, Value>,
    event: &str,
    ours_element: fn(&Value) -> bool,
    ours_hook: fn(&Value) -> bool,
) {
    let Some(list) = hooks.get_mut(event).and_then(Value::as_array_mut) else {
        return;
    };
    let kept: Vec<Value> = list
        .iter()
        .filter_map(|element| {
            if !ours_element(element) {
                return Some(element.clone());
            }
            let others: Vec<Value> = element
                .get("hooks")
                .and_then(Value::as_array)
                .map(|hooks| {
                    hooks
                        .iter()
                        .filter(|hook| !ours_hook(hook))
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
        hooks.remove(event);
    }
}

/// The spans of the hooks of one entry of `PermissionRequest`.
pub(crate) fn hook_spans(text: &str, element: Span) -> Result<Vec<Span>, TextError> {
    let object = object_at(text, element.start)
        .ok_or(TextError::HooksUnexpected("an entry is not an object"))?;
    let Some(hooks) = find_member(&object, "hooks") else {
        return Ok(Vec::new());
    };
    array_at(text, hooks.start).ok_or(TextError::HooksUnexpected(
        "the hooks of an entry are not a list",
    ))
}

/// Takes out the member of a list that is one of ours, with the comma that goes with it.
pub(crate) fn remove_element(text: &str, elements: &[Span], index: usize) -> String {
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

pub(crate) fn remove_member(
    text: &str,
    object: &Object,
    key_start: usize,
    value_end: usize,
) -> String {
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

pub(crate) fn insert_member(text: &str, object: &Object, member: &str) -> String {
    match object.members.last() {
        None => insert_at(text, object.open + 1, member),
        Some(last) => insert_at(text, last.end, &format!(", {member}")),
    }
}

pub(crate) fn insert_at(text: &str, at: usize, piece: &str) -> String {
    let mut out = String::with_capacity(text.len() + piece.len());
    out.push_str(&text[..at]);
    out.push_str(piece);
    out.push_str(&text[at..]);
    out
}

/// A byte range of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) start: usize,
    pub(crate) end: usize,
}

/// A member of an object: its key's start, its value's span.
#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub key: String,
    pub key_start: usize,
    pub start: usize,
    pub end: usize,
}

/// An object's braces and members.
#[derive(Debug, Clone)]
pub(crate) struct Object {
    pub open: usize,
    pub members: Vec<Member>,
}

pub(crate) fn find_member(object: &Object, key: &str) -> Option<Member> {
    object.members.iter().find(|m| m.key == key).cloned()
}

pub(crate) fn parse_span(text: &str, span: &Span) -> Value {
    serde_json::from_str(&text[span.start..span.end]).unwrap_or(Value::Null)
}

pub(crate) fn first_non_ws(text: &str) -> Option<usize> {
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
pub(crate) fn object_at(text: &str, open: usize) -> Option<Object> {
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
pub(crate) fn array_at(text: &str, open: usize) -> Option<Vec<Span>> {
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
