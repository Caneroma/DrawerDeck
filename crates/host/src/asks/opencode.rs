//! OpenCode's asks: its permission requests and its questions read into asks, and the answers
//! written back as its own commands. Pure: the JSON is what the service answered, and a command
//! is an argument list (no shell). An answer that does not fit gives no command; "always" is
//! never written, and an answer of one's own is never offered. A request with a field OpenCode
//! does not have today, a shown change that OpenCode cut, or a question with a condition is
//! only denied, or left to the PC: nothing that was not read whole is allowed.

use std::collections::BTreeSet;
use std::fmt;

use serde_json::{Map, Value, json};

use super::book::{Answer, Choice, Content, LineKind, Picked, Question};
use super::claude::{MAX_COMMAND, MAX_DETAIL, TOO_LONG, input_detail, within_limits};
use crate::chats::opencode::valid_id;

/// The most questions of one form, and the choices of each.
const MAX_QUESTIONS: usize = 4;
const MIN_CHOICES: usize = 2;
const MAX_CHOICES: usize = 4;
/// The events the bell listens to. Each one only makes the lists be asked again.
pub const EVENTS: &str =
    "permission.asked,permission.replied,form.created,form.replied,form.cancelled";
/// The fields of a permission request that OpenCode has today. Any other one makes the ask
/// deny-only: the device can then not see all of what it allows.
const KNOWN: [&str; 8] = [
    "id",
    "sessionID",
    "action",
    "resources",
    "save",
    "metadata",
    "source",
    "message",
];
/// The lines a patch may start with before its first hunk. Anything else there is a change of
/// another kind (a rename, a copy) and is only denied.
const HEAD_LINES: [&str; 8] = [
    "Index:",
    "====",
    "diff --git",
    "index ",
    "--- ",
    "+++ ",
    "new file mode",
    "deleted file mode",
];
/// The line that marks a file without a line break at its end; the only `\` line a patch may have.
const NO_NEWLINE: &str = "\\ No newline at end of file";
/// The keys of a question's field that the device cannot answer whole: the question is left to
/// the PC, since the answer could be refused or depends on another question.
const LEFT_TO_PROGRAM: [&str; 5] = ["when", "minItems", "maxItems", "pattern", "format"];

/// What an ask of OpenCode is: a permission request, or a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Permission,
    Question,
}

/// One ask of OpenCode as the PC knows it. `key` names the request on the PC only. For a
/// question, `request` is the form's id, `keys` the fields' keys and `values` the options'
/// values, by question and by choice. `Debug` leaves the words and the ids out.
#[derive(Clone, PartialEq, Eq)]
pub struct Waiting {
    pub key: String,
    pub session: String,
    pub request: String,
    pub kind: Kind,
    pub shown: Content,
    pub deny_only: bool,
    pub keys: Vec<String>,
    pub values: Vec<Vec<String>>,
    /// The name of the chat's folder (not its path); empty until the folder is known.
    pub project: String,
    /// An answer is on its way: no other answer is taken meanwhile.
    pub sending: bool,
}

impl Waiting {
    /// Whether another reading of the same request says the very same ask.
    pub fn same_ask(&self, other: &Waiting) -> bool {
        self.kind == other.kind
            && self.shown == other.shown
            && self.deny_only == other.deny_only
            && self.keys == other.keys
            && self.values == other.values
    }
}

impl fmt::Debug for Waiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Waiting(<withheld>)")
    }
}

/// The tool entry of a message that a shell request names: the tool's name and its input.
/// `Debug` leaves the input out.
#[derive(Clone, PartialEq, Eq)]
pub struct Whole {
    pub name: String,
    pub input: Map<String, Value>,
}

impl fmt::Debug for Whole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Whole(<withheld>)")
    }
}

/// The name of a request on the PC: its session and its id.
pub fn key_of(session: &str, request: &str) -> String {
    format!("{session}\n{request}")
}

fn text<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)?.as_str()
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|item| item.as_str().map(str::to_string))
        .collect()
}

/// The tool entry `part` of a message: its name, and its input when it has one.
pub fn message_tool(message: &Value, part: &str) -> Option<Whole> {
    let message = message.get("data").unwrap_or(message);
    let entry = message
        .get("content")?
        .as_array()?
        .iter()
        .find(|entry| text(entry, "type") == Some("tool") && text(entry, "id") == Some(part))?;
    Some(Whole {
        name: text(entry, "name").unwrap_or_default().to_string(),
        input: entry.get("state")?.get("input")?.as_object()?.clone(),
    })
}

/// A permission request read into what the ask shows, and whether it can only be denied.
/// `whole` is the message's tool entry for a shell request, when it was read.
pub fn permission_content(item: &Value, whole: Option<Whole>) -> Option<(Content, bool)> {
    let action = text(item, "action")?;
    let resources = strings(item.get("resources")?)?;
    let unknown = item
        .as_object()
        .is_some_and(|object| object.keys().any(|key| !KNOWN.contains(&key.as_str())));
    let (content, deny_only) = match action {
        "shell" => shell(item, &resources, whole),
        "edit" => edit(item),
        _ => other(action, item, &resources),
    };
    Some((content, deny_only || unknown))
}

/// A shell request is shown with its whole command when the tool entry is a shell's, its command
/// holds every part, and the input has nothing but the command and its description. Other input
/// (a working folder, a timeout) makes the whole input the detail; the request's message is shown
/// after the description. Otherwise the parts are shown and the ask can only be denied.
fn shell(item: &Value, resources: &[String], whole: Option<Whole>) -> (Content, bool) {
    let Some(whole) = whole.filter(|whole| whole.name == "shell") else {
        return parts_only(resources);
    };
    let Some(command) = whole.input.get("command").and_then(Value::as_str) else {
        return parts_only(resources);
    };
    if !resources.iter().all(|part| command.contains(part.as_str())) {
        return parts_only(resources);
    }
    let message = item.get("message").filter(|message| !is_empty(message));
    let metadata = item.get("metadata").filter(|metadata| !is_empty(metadata));
    // A message of one line of text is shown as the description's line; any other message, and
    // any metadata, is shown whole with the input.
    let one_line = message.is_none_or(|message| {
        message
            .as_str()
            .is_some_and(|text| !text.contains(['\n', '\r']))
    });
    let extra = !one_line
        || metadata.is_some()
        || whole
            .input
            .keys()
            .any(|key| key != "command" && key != "description");
    if extra {
        let mut input = whole.input.clone();
        // A key of the tool's input with the name of the request's message or metadata would hide
        // one of them: the ask is then only denied, and the input is shown as it is.
        let mut hidden = false;
        for (key, value) in [("message", message), ("metadata", metadata)] {
            let Some(value) = value else { continue };
            if input.contains_key(key) {
                hidden = true;
            } else {
                input.insert(key.to_string(), value.clone());
            }
        }
        return match input_detail(&input) {
            Some(detail) if detail.len() <= MAX_DETAIL => (tool("shell", &detail), hidden),
            _ => (tool("shell", TOO_LONG), true),
        };
    }
    if command.len() > MAX_COMMAND {
        return (tool("shell", TOO_LONG), true);
    }
    let described = whole
        .input
        .get("description")
        .and_then(Value::as_str)
        .map(first_line_of)
        .unwrap_or_default();
    let asked = message
        .and_then(Value::as_str)
        .map(first_line_of)
        .unwrap_or_default();
    let says = [described, asked]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" — ");
    (
        Content::Command {
            command: command.to_string(),
            says,
        },
        false,
    )
}

fn parts_only(resources: &[String]) -> (Content, bool) {
    (tool("shell", &resources.join("\n")), true)
}

/// An edit is shown as the lines of its one file's patch, within the limits. It can only be
/// denied when it names several files, names a file that differs from the metadata's path, has
/// a message, is cut by OpenCode, shows no line, or has a header that is not a known one.
fn edit(item: &Value) -> (Content, bool) {
    let deny = || (tool("edit", TOO_LONG), true);
    let metadata = item.get("metadata");
    let Some(list) = metadata
        .and_then(|metadata| metadata.get("files"))
        .and_then(Value::as_array)
        .filter(|list| list.len() == 1)
    else {
        return deny();
    };
    let entry = &list[0];
    let (Some(file), Some(patch)) = (text(entry, "file"), text(entry, "patch")) else {
        return deny();
    };
    let named_otherwise = metadata
        .and_then(|metadata| text(metadata, "filepath"))
        .is_some_and(|path| path != file);
    let cut = entry.get("more").and_then(Value::as_bool).unwrap_or(false);
    let asked = item
        .get("message")
        .is_some_and(|message| !is_empty(message));
    // Only the file and its path are known here: anything else in the metadata is not shown.
    let beyond = metadata
        .and_then(Value::as_object)
        .is_some_and(|object| object.keys().any(|key| key != "files" && key != "filepath"));
    let Some(parts) = diff_lines(patch) else {
        return deny();
    };
    if parts.is_empty() || named_otherwise || cut || asked || beyond {
        return deny();
    }
    let note = match text(entry, "status") {
        Some("added") => "New file",
        Some("deleted") => "Deletes the file",
        _ => "",
    };
    let (lines, more) = within_limits(parts.into_iter());
    (
        Content::File {
            file: file.to_string(),
            lines,
            more,
            note: note.to_string(),
        },
        more > 0,
    )
}

/// The removed and added lines of a unified diff of one file, in order. Each hunk's head gives
/// how many old and new lines follow, and exactly those are counted: a line that starts with
/// `--` is a removed line, not a head. None when the patch is not one file's as far as it shows:
/// a head line before the first hunk that is not a known one, a hunk whose counts do not fit,
/// or a line that is none of the kinds of a hunk.
fn diff_lines(patch: &str) -> Option<Vec<(LineKind, &str)>> {
    let mut lines: Vec<&str> = patch.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut index = 0;
    while index < lines.len() && !lines[index].starts_with("@@") {
        if !HEAD_LINES.iter().any(|head| lines[index].starts_with(head)) {
            return None;
        }
        index += 1;
    }
    if index == lines.len() {
        return None;
    }
    let mut shown = Vec::new();
    while index < lines.len() {
        let (mut old, mut new) = hunk_head(lines[index])?;
        index += 1;
        while old > 0 || new > 0 {
            let line = *lines.get(index)?;
            index += 1;
            match line.as_bytes().first()? {
                b'-' if old > 0 => {
                    old -= 1;
                    shown.push((LineKind::Gone, &line[1..]));
                }
                b'+' if new > 0 => {
                    new -= 1;
                    shown.push((LineKind::New, &line[1..]));
                }
                b' ' if old > 0 && new > 0 => {
                    old -= 1;
                    new -= 1;
                }
                // "\ No newline at end of file" follows a changed last line; it is not a line.
                b'\\' if line == NO_NEWLINE => {}
                _ => return None,
            }
        }
        while index < lines.len() && lines[index] == NO_NEWLINE {
            index += 1;
        }
        if index < lines.len() && !lines[index].starts_with("@@") {
            return None;
        }
    }
    Some(shown)
}

/// The old and new line counts of a hunk head such as `@@ -1,2 +3 @@`; a missing count is one.
fn hunk_head(line: &str) -> Option<(usize, usize)> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "@@" {
        return None;
    }
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    Some((count_of(old)?, count_of(new)?))
}

fn count_of(range: &str) -> Option<usize> {
    match range.split_once(',') {
        Some((_, count)) => count.parse().ok(),
        None => Some(1),
    }
}

/// Any other action: its resources, the message and the metadata, whole, as the lines of the
/// tool's input. Anything else in the request makes it deny-only; `save` is only for "always",
/// which is never sent, and is not shown.
fn other(action: &str, item: &Value, resources: &[String]) -> (Content, bool) {
    let mut input = Map::new();
    input.insert("resources".to_string(), json!(resources));
    for key in ["message", "metadata"] {
        if let Some(value) = item.get(key).filter(|value| !is_empty(value)) {
            input.insert(key.to_string(), value.clone());
        }
    }
    match input_detail(&input) {
        Some(detail) if detail.len() <= MAX_DETAIL => (tool(action, &detail), false),
        _ => (tool(action, TOO_LONG), true),
    }
}

/// A value that says nothing: false, null, an empty text, an empty list or an empty object.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(flag) => !flag,
        Value::String(text) => text.is_empty(),
        Value::Array(list) => list.is_empty(),
        Value::Object(map) => map.is_empty(),
        Value::Number(_) => false,
    }
}

fn first_line_of(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_string()
}

fn tool(name: &str, detail: &str) -> Content {
    Content::Tool {
        tool: name.to_string(),
        detail: detail.to_string(),
    }
}

/// The waiting ask of a permission request of `session`. None when it is not that session's
/// request, or its id is not one the PC uses.
pub fn waiting_of_permission(session: &str, item: &Value, whole: Option<Whole>) -> Option<Waiting> {
    let request = text(item, "id")?;
    if text(item, "sessionID")? != session || !valid_id(request) || !valid_id(session) {
        return None;
    }
    let (shown, deny_only) = permission_content(item, whole)?;
    Some(Waiting {
        key: key_of(session, request),
        session: session.to_string(),
        request: request.to_string(),
        kind: Kind::Permission,
        shown,
        deny_only,
        keys: Vec::new(),
        values: Vec::new(),
        project: String::new(),
        sending: false,
    })
}

/// The waiting ask of a form of OpenCode that is a question with choices. A form with a field
/// that is not a choice, a field with a condition, hidden, or with a limit, or a number of
/// choices that is not 2 to 4, is left to the PC.
pub fn waiting_of_form(session: &str, item: &Value) -> Option<Waiting> {
    if text(item.get("metadata")?, "kind")? != "question" {
        return None;
    }
    if item
        .get("sessionID")
        .is_some_and(|owner| owner.as_str() != Some(session))
    {
        return None;
    }
    let form = text(item, "id")?;
    let fields = item.get("fields")?.as_array()?;
    if fields.is_empty() || fields.len() > MAX_QUESTIONS {
        return None;
    }
    let mut questions = Vec::with_capacity(fields.len());
    let mut keys = Vec::with_capacity(fields.len());
    let mut values = Vec::with_capacity(fields.len());
    for field in fields {
        if field.get("hidden").and_then(Value::as_bool) == Some(true)
            || LEFT_TO_PROGRAM.iter().any(|key| field.get(*key).is_some())
        {
            return None;
        }
        let several = match text(field, "type")? {
            "string" => false,
            "multiselect" => true,
            _ => return None,
        };
        let options = field.get("options")?.as_array()?;
        if !(MIN_CHOICES..=MAX_CHOICES).contains(&options.len()) {
            return None;
        }
        let mut choices = Vec::with_capacity(options.len());
        let mut option_values = Vec::with_capacity(options.len());
        for option in options {
            option_values.push(text(option, "value")?.to_string());
            choices.push(Choice {
                name: text(option, "label")?.to_string(),
                explains: text(option, "description").unwrap_or_default().to_string(),
            });
        }
        let title = text(field, "title").unwrap_or_default();
        let description = text(field, "description").unwrap_or_default();
        questions.push(Question {
            text: if description.is_empty() {
                title
            } else {
                description
            }
            .to_string(),
            header: title.to_string(),
            several,
            choices,
        });
        keys.push(text(field, "key")?.to_string());
        values.push(option_values);
    }
    Some(Waiting {
        key: key_of(session, form),
        session: session.to_string(),
        request: form.to_string(),
        kind: Kind::Question,
        shown: Content::Questions(questions),
        deny_only: false,
        keys,
        values,
        project: String::new(),
        sending: false,
    })
}

/// The command that answers a waiting ask, as argument words for `opencode api` (no shell):
/// the method, the path, `-d` and the JSON body. None when the answer does not fit the ask,
/// or an id is not one the PC uses. Allow is `once`; never `always`.
pub fn reply_args(waiting: &Waiting, answer: &Answer) -> Option<Vec<String>> {
    if !valid_id(&waiting.session) || !valid_id(&waiting.request) {
        return None;
    }
    match (waiting.kind, answer) {
        (Kind::Permission, Answer::Allow) => Some(permission_reply(waiting, "once")),
        (Kind::Permission, Answer::Deny) => Some(permission_reply(waiting, "reject")),
        (Kind::Question, Answer::Questions(picked)) => form_reply(waiting, picked),
        _ => None,
    }
}

fn permission_reply(waiting: &Waiting, decision: &str) -> Vec<String> {
    vec![
        "api".to_string(),
        "POST".to_string(),
        format!(
            "/api/session/{}/permission/{}/reply",
            waiting.session, waiting.request
        ),
        "-d".to_string(),
        json!({ "decision": decision }).to_string(),
    ]
}

/// The form's answer: each field's key with the value of the choice (one text, or a list for a
/// multiselect field). A choice of the answer's own is never sent.
fn form_reply(waiting: &Waiting, picked: &[Picked]) -> Option<Vec<String>> {
    let Content::Questions(questions) = &waiting.shown else {
        return None;
    };
    if picked.len() != questions.len() || picked.len() != waiting.keys.len() {
        return None;
    }
    let mut answer = Map::new();
    for (index, pick) in picked.iter().enumerate() {
        if !pick.own_text.is_empty() || pick.chosen.is_empty() {
            return None;
        }
        let question = &questions[index];
        if !question.several && pick.chosen.len() != 1 {
            return None;
        }
        let mut chosen = BTreeSet::new();
        let mut values = Vec::with_capacity(pick.chosen.len());
        for &choice in &pick.chosen {
            let value = waiting.values.get(index)?.get(choice)?;
            if !chosen.insert(choice) {
                return None;
            }
            values.push(value.clone());
        }
        let value = if question.several {
            json!(values)
        } else {
            json!(values[0])
        };
        answer.insert(waiting.keys[index].clone(), value);
    }
    Some(vec![
        "api".to_string(),
        "POST".to_string(),
        format!(
            "/api/session/{}/form/{}/reply",
            waiting.session, waiting.request
        ),
        "-d".to_string(),
        json!({ "answer": answer }).to_string(),
    ])
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
