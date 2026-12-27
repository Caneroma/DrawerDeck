//! Claude Code's permission requests, read into asks, and the answers written back to it.
//! Pure. Only what the hook sends about the request is read; `permission_suggestions` and
//! every other field are ignored. A request of an unknown shape gives no ask and no decision,
//! so Claude Code asks on the PC as it always does. An answer is written only as allow or deny,
//! or as the answers of the questions it asked: never a lasting permission, never an interrupt.

use serde_json::{Map, Value, json};

use super::book::{Answer, Choice, Content, Line, LineKind, Question};

/// The most bytes of a command that are sent; longer ones are only denied.
pub const MAX_COMMAND: usize = 16 * 1024;
/// The most bytes of a tool's input that are sent whole.
pub const MAX_DETAIL: usize = 8 * 1024;
/// The most lines of a file change that are sent whole, and their most bytes together.
pub const MAX_FILE_LINES: usize = 600;
pub const MAX_FILE_BYTES: usize = 64 * 1024;
/// The line shown for something too long to show whole; such an ask can only be denied.
pub const TOO_LONG: &str = "Too long to show. Answer on the PC.";
/// The reason a deny gives Claude Code.
pub const DENIED_LINE: &str = "Denied from a device in DrawerDeck.";

/// The most questions of one ask, and the choices of each.
const MAX_QUESTIONS: usize = 4;
const MIN_CHOICES: usize = 2;
const MAX_CHOICES: usize = 4;

/// One permission request read into what an ask shows, with what an answer needs back.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    pub content: Content,
    pub deny_only: bool,
    /// The name of the project's folder only; empty when the request has no folder.
    pub project: String,
    /// The chat the request belongs to, as Claude Code names it; empty when it names none.
    pub session: String,
    /// The tool's input as Claude Code sent it: what the answers of questions are added to.
    input: Map<String, Value>,
}

/// Reads a permission request. None for anything that is not a request of a known shape.
/// A request whose input has anything the device could not see whole is shown as the tool
/// form with the whole input, so that an allow covers only what the device has read.
pub fn parse_request(body: &[u8]) -> Option<Request> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let object = value.as_object()?;
    if object.get("hook_event_name")?.as_str()? != "PermissionRequest" {
        return None;
    }
    let tool = object.get("tool_name")?.as_str()?;
    let input = object.get("tool_input")?.as_object()?.clone();
    let cwd = object
        .get("cwd")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let session = object
        .get("session_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let project = folder_name(cwd).to_string();
    let (content, deny_only) = match tool {
        "Bash" => bash(&input)?,
        "Edit" => edit(&input, cwd)?,
        "MultiEdit" => multi_edit(&input, cwd)?,
        "Write" => write(&input, cwd)?,
        "NotebookEdit" => tool_input("NotebookEdit", &input)?,
        "AskUserQuestion" => (questions(&input)?, false),
        other => tool_input(other, &input)?,
    };
    Some(Request {
        content,
        deny_only,
        project,
        session,
        input,
    })
}

/// The answer as the hook's JSON for Claude Code. None when the answer does not fit the
/// request: then nothing is written and Claude Code asks on the PC.
pub fn decision(answer: &Answer, request: &Request) -> Option<String> {
    let decided = match answer {
        Answer::Allow => json!({"behavior": "allow"}),
        Answer::Deny => json!({"behavior": "deny", "message": DENIED_LINE}),
        Answer::Questions(picked) => {
            let Content::Questions(questions) = &request.content else {
                return None;
            };
            let mut answers = Map::new();
            for (question, pick) in questions.iter().zip(picked) {
                if answers.contains_key(&question.text) {
                    // Two questions with one text would share an answer: silence instead.
                    return None;
                }
                answers.insert(
                    question.text.clone(),
                    Value::String(answer_text(question, pick)),
                );
            }
            let mut input = request.input.clone();
            input.insert("answers".to_string(), Value::Object(answers));
            json!({"behavior": "allow", "updatedInput": input})
        }
    };
    let out =
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decided}});
    serde_json::to_string(&out).ok()
}

/// The labels of the choices taken, in order, and one's own text after them, joined by ", ".
fn answer_text(question: &Question, pick: &super::book::Picked) -> String {
    let mut parts: Vec<String> = pick
        .chosen
        .iter()
        .filter_map(|&index| question.choices.get(index))
        .map(|choice| choice.name.clone())
        .collect();
    if !pick.own_text.trim().is_empty() {
        parts.push(pick.own_text.clone());
    }
    parts.join(", ")
}

/// The keys of an input that are not beyond what the form shows: everything else must be empty.
fn only(input: &Map<String, Value>, shown: &[&str]) -> bool {
    input
        .iter()
        .all(|(key, value)| shown.contains(&key.as_str()) || is_empty(value))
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

/// A `replace_all` that is set (true), or any other value that is not false, null or empty.
fn replaces_all(input: &Map<String, Value>) -> bool {
    input
        .get("replace_all")
        .is_some_and(|value| !is_empty(value))
}

const REPLACE_ALL: &str = "Changes every place in the file that matches.";
const WRITE_ALL: &str = "Writes the whole file.";

fn bash(input: &Map<String, Value>) -> Option<(Content, bool)> {
    if !only(input, &["command", "description"]) {
        return tool_input("Bash", input);
    }
    let command = input.get("command")?.as_str()?;
    if command.len() > MAX_COMMAND {
        return Some((tool("Bash", TOO_LONG), true));
    }
    let says = input
        .get("description")
        .and_then(Value::as_str)
        .and_then(|text| text.lines().next())
        .unwrap_or_default()
        .trim()
        .to_string();
    Some((
        Content::Command {
            command: command.to_string(),
            says,
        },
        false,
    ))
}

fn edit(input: &Map<String, Value>, cwd: &str) -> Option<(Content, bool)> {
    if !only(
        input,
        &["file_path", "old_string", "new_string", "replace_all"],
    ) {
        return tool_input("Edit", input);
    }
    let file = relative(input.get("file_path")?.as_str()?, cwd);
    let old = input.get("old_string")?.as_str()?;
    let new = input.get("new_string")?.as_str()?;
    let note = if replaces_all(input) { REPLACE_ALL } else { "" };
    Some(file_change(
        file,
        vec![(LineKind::Gone, old), (LineKind::New, new)],
        note,
    ))
}

fn multi_edit(input: &Map<String, Value>, cwd: &str) -> Option<(Content, bool)> {
    if !only(input, &["file_path", "edits"]) {
        return tool_input("MultiEdit", input);
    }
    let file = relative(input.get("file_path")?.as_str()?, cwd);
    let mut parts = Vec::new();
    let mut note = "";
    for edit in input.get("edits")?.as_array()? {
        let edit = edit.as_object()?;
        if !only(edit, &["old_string", "new_string", "replace_all"]) {
            return tool_input("MultiEdit", input);
        }
        if replaces_all(edit) {
            note = REPLACE_ALL;
        }
        let old = edit.get("old_string")?.as_str()?;
        let new = edit.get("new_string")?.as_str()?;
        parts.push((LineKind::Gone, old));
        parts.push((LineKind::New, new));
    }
    Some(file_change(file, parts, note))
}

fn write(input: &Map<String, Value>, cwd: &str) -> Option<(Content, bool)> {
    if !only(input, &["file_path", "content"]) {
        return tool_input("Write", input);
    }
    let file = relative(input.get("file_path")?.as_str()?, cwd);
    let content = input.get("content")?.as_str()?;
    Some(file_change(file, vec![(LineKind::New, content)], WRITE_ALL))
}

/// The lines of a change, whole up to the limits: the first lines within them are sent, and
/// the rest is counted as `more` and makes the ask deny-only. Lines are split at the line feed
/// only: a carriage return stays in its line, and a break at the end shows as an empty line.
fn file_change(file: String, parts: Vec<(LineKind, &str)>, note: &str) -> (Content, bool) {
    let lines = parts
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .flat_map(|(kind, text)| text.split('\n').map(move |line| (kind, line)));
    let (lines, more) = within_limits(lines);
    (
        Content::File {
            file,
            lines,
            more,
            note: note.to_string(),
        },
        more > 0,
    )
}

/// The lines of a change within the limits, and how many were left out. Every line given is
/// counted, an empty one too; the first lines that fit are kept, the rest are left out.
pub(super) fn within_limits<'a>(
    lines: impl Iterator<Item = (LineKind, &'a str)>,
) -> (Vec<Line>, usize) {
    let mut kept = Vec::new();
    let mut bytes = 0usize;
    let mut left_out = 0usize;
    for (kind, line) in lines {
        if left_out > 0 || kept.len() >= MAX_FILE_LINES || bytes + line.len() > MAX_FILE_BYTES {
            left_out += 1;
            continue;
        }
        bytes += line.len();
        kept.push(Line {
            kind,
            text: line.to_string(),
        });
    }
    (kept, left_out)
}

fn questions(input: &Map<String, Value>) -> Option<Content> {
    let list = input.get("questions")?.as_array()?;
    if list.is_empty() || list.len() > MAX_QUESTIONS {
        return None;
    }
    let mut out = Vec::with_capacity(list.len());
    for item in list {
        let text = item.get("question")?.as_str()?.to_string();
        let header = item
            .get("header")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let several = item
            .get("multiSelect")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let options = item.get("options")?.as_array()?;
        if !(MIN_CHOICES..=MAX_CHOICES).contains(&options.len()) {
            return None;
        }
        let choices = options
            .iter()
            .map(|option| {
                Some(Choice {
                    name: option.get("label")?.as_str()?.to_string(),
                    explains: option
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                })
            })
            .collect::<Option<Vec<Choice>>>()?;
        out.push(Question {
            text,
            header,
            several,
            choices,
        });
    }
    Some(Content::Questions(out))
}

/// Any other tool, or a form with something beyond what it shows: the whole input as readable
/// "name: value" lines, up to `MAX_DETAIL`. A value's further lines are indented, and a name
/// with a line break is written in its JSON form, so that no line can pretend to be another.
fn tool_input(name: &str, input: &Map<String, Value>) -> Option<(Content, bool)> {
    let detail = input_detail(input)?;
    if detail.len() > MAX_DETAIL {
        return Some((tool(name, TOO_LONG), true));
    }
    Some((tool(name, &detail), false))
}

/// The input as readable lines, "name: value" each, with the further lines of a value indented.
/// None when a value cannot be written.
pub(super) fn input_detail(input: &Map<String, Value>) -> Option<String> {
    let mut lines: Vec<String> = Vec::with_capacity(input.len());
    for (key, value) in input {
        let key_text = if key.chars().any(char::is_control) {
            serde_json::to_string(key).ok()?
        } else {
            key.clone()
        };
        let value_text = match value {
            Value::String(text) => text.clone(),
            other => serde_json::to_string(other).ok()?,
        };
        let mut value_lines = value_text.split('\n');
        lines.push(format!(
            "{key_text}: {}",
            value_lines.next().unwrap_or_default()
        ));
        for further in value_lines {
            lines.push(format!("    {further}"));
        }
    }
    Some(lines.join("\n"))
}

fn tool(name: &str, detail: &str) -> Content {
    Content::Tool {
        tool: name.to_string(),
        detail: detail.to_string(),
    }
}

/// The name of the last folder of a path, with either separator; empty when there is none.
pub fn folder_name(path: &str) -> &str {
    path.rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or_default()
}

/// A file's name relative to the project folder when it is inside it; as it is otherwise.
pub fn relative(file: &str, cwd: &str) -> String {
    let cwd = cwd.trim_end_matches(['/', '\\']);
    for separator in ['/', '\\'] {
        let prefix = format!("{cwd}{separator}");
        if !cwd.is_empty()
            && let Some(rest) = file.strip_prefix(&prefix)
        {
            return rest.to_string();
        }
    }
    file.to_string()
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Request(<withheld>)")
    }
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;
