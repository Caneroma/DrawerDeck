//! Editor form state for one macro button. Pure logic with no egui types:
//! `to_definition` builds the host's `MacroDefinition`, and `validate` checks
//! the form with the plain-language rules first, then with the host validator,
//! so each message can be shown next to the field it belongs to.

use std::collections::BTreeMap;

use deck_host::macros::MacroError;
use deck_host::macros::registry::{MacroDefinition, MacroKind, MacroRegistry, url_host};
use deck_host::macros::script::{Interpreter, MAX_SCRIPT_BYTES};

/// Colour swatches offered in the editor, in display order.
pub const SWATCHES: [&str; 8] = [
    "#DAFA9C", "#5EEAD4", "#60A5FA", "#FBBF24", "#F87171", "#C4B5FD", "#F9A8D4", "#A3A599",
];

/// Colour for a new button. Must be one of `SWATCHES`.
pub const DEFAULT_COLOUR: &str = "#5EEAD4";
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;
pub const MAX_TIMEOUT_SECS: u64 = 3600;
pub const MAX_LABEL_CHARS: usize = 48;
pub const MAX_ICON_CHARS: usize = 4;

const MAX_SLUG_CHARS: usize = 48;

/// The form field an error belongs to. `General` is for problems no single
/// field owns, such as a duplicate id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Label,
    Icon,
    Colour,
    Timeout,
    Hotkey,
    Url,
    Program,
    Interpreter,
    Script,
    General,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldError {
    pub field: Field,
    pub message: String,
}

/// Every editable field of a macro button, as the editor holds it. `cwd` and
/// `env` are not shown in the editor; they are kept so that saving a
/// hand-written command macro does not drop them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroForm {
    /// Empty for a new button. Kept as-is when editing.
    pub id: String,
    pub label: String,
    pub description: String,
    pub group: String,
    pub icon: String,
    pub colour: String,
    pub confirm: bool,
    pub kind: MacroKind,
    /// Hotkey chord: modifiers, then the key name.
    pub chord: Vec<String>,
    pub url: String,
    pub program: String,
    /// One argument per line.
    pub arguments: String,
    pub interpreter: Option<Interpreter>,
    /// Script text for the script kind. Kept exactly as typed: indentation
    /// and blank lines inside the script are part of it.
    pub script: String,
    /// Typed text, so a half-typed number survives until validation.
    pub timeout: String,
    pub cwd: Option<String>,
    pub env: BTreeMap<String, String>,
    /// Hash of the stored site icon, `None` for the symbol. Set by the editor's
    /// icon actions and kept on save; the form does not edit it.
    pub site_icon: Option<String>,
}

impl Default for MacroForm {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            description: String::new(),
            group: String::new(),
            icon: String::new(),
            colour: DEFAULT_COLOUR.to_string(),
            confirm: false,
            kind: MacroKind::Command,
            chord: Vec::new(),
            url: String::new(),
            program: String::new(),
            arguments: String::new(),
            interpreter: None,
            script: String::new(),
            timeout: DEFAULT_TIMEOUT_SECS.to_string(),
            cwd: None,
            env: BTreeMap::new(),
            site_icon: None,
        }
    }
}

impl MacroForm {
    pub fn from_definition(definition: &MacroDefinition) -> Self {
        Self {
            id: definition.id.clone(),
            label: definition.label.clone(),
            description: definition.description.clone(),
            group: definition.group.clone(),
            icon: definition.icon.clone(),
            colour: definition.color.clone(),
            confirm: definition.confirm,
            kind: definition.kind,
            chord: definition.keys.clone(),
            url: definition.url.clone(),
            program: definition.command.clone(),
            arguments: definition.args.join("\n"),
            interpreter: definition.interpreter,
            script: definition.script.clone(),
            timeout: definition.timeout_secs.to_string(),
            cwd: definition.cwd.clone(),
            env: definition.env.clone(),
            site_icon: definition.site_icon.clone(),
        }
    }

    /// Builds the definition for this form. A new button gets an id made from
    /// its label, unique among `existing_ids`. Only the fields that belong to
    /// the chosen kind are kept. Blank argument lines are dropped. Call
    /// `validate` first: an invalid timeout falls back to the default here.
    pub fn to_definition(&self, existing_ids: &[String]) -> MacroDefinition {
        let label = self.label.trim().to_string();
        let id = if self.id.is_empty() {
            unique_id(&label, existing_ids)
        } else {
            self.id.clone()
        };
        let timeout_secs = self.timeout.trim().parse().unwrap_or(DEFAULT_TIMEOUT_SECS);

        let mut definition = MacroDefinition {
            id,
            label,
            description: self.description.trim().to_string(),
            group: self.group.trim().to_string(),
            icon: self.icon.trim().to_string(),
            color: self.colour.trim().to_string(),
            confirm: self.confirm,
            kind: self.kind,
            command: String::new(),
            args: Vec::new(),
            cwd: None,
            timeout_secs,
            env: BTreeMap::new(),
            keys: Vec::new(),
            url: String::new(),
            interpreter: None,
            script: String::new(),
            site_icon: self.site_icon.clone(),
        };
        match self.kind {
            MacroKind::Command => {
                definition.command = self.program.trim().to_string();
                definition.args = self.argument_list();
                definition.cwd = self.cwd.clone();
                definition.env = self.env.clone();
            }
            MacroKind::Hotkey => definition.keys = self.chord.clone(),
            MacroKind::Url => definition.url = self.url.trim().to_string(),
            MacroKind::Script => {
                definition.interpreter = self.interpreter;
                definition.script = self.script.clone();
            }
        }
        definition
    }

    /// Problems that stop the button from saving. `others` are the macros that
    /// stay in the file, not this one. An empty result means the form is valid.
    pub fn validate(&self, others: &[MacroDefinition]) -> Vec<FieldError> {
        let errors = self.field_errors();
        if !errors.is_empty() {
            return errors;
        }

        let existing_ids: Vec<String> = others.iter().map(|other| other.id.clone()).collect();
        let mut all = others.to_vec();
        all.push(self.to_definition(&existing_ids));
        match MacroRegistry::from_definitions(all) {
            Ok(_) => Vec::new(),
            Err(MacroError::InvalidConfig(message)) => vec![host_error(&message)],
            Err(_) => vec![FieldError {
                field: Field::General,
                message: "This button cannot be saved. Check each field.".to_string(),
            }],
        }
    }

    fn field_errors(&self) -> Vec<FieldError> {
        let mut errors = Vec::new();
        let mut add = |field: Field, message: &str| {
            errors.push(FieldError {
                field,
                message: message.to_string(),
            });
        };

        let label_chars = self.label.trim().chars().count();
        if label_chars == 0 {
            add(Field::Label, "Give the button a name");
        } else if label_chars > MAX_LABEL_CHARS {
            add(Field::Label, "Keep the name to 48 characters or fewer");
        }

        if self.icon.trim().chars().count() > MAX_ICON_CHARS {
            add(Field::Icon, "Use a symbol of 4 characters or fewer");
        }

        if parse_hex(&self.colour).is_none() {
            add(Field::Colour, "Choose one of the colours");
        }

        let timeout_ok = self
            .timeout
            .trim()
            .parse::<u64>()
            .is_ok_and(|secs| (1..=MAX_TIMEOUT_SECS).contains(&secs));
        if !timeout_ok {
            add(
                Field::Timeout,
                "Timeout must be a whole number of seconds from 1 to 3600",
            );
        }

        match self.kind {
            MacroKind::Command => {
                if self.program.trim().is_empty() {
                    add(Field::Program, "Choose a program to run");
                }
            }
            MacroKind::Hotkey => {
                if self.chord.is_empty() {
                    add(Field::Hotkey, "Press the keys this button should send");
                }
            }
            MacroKind::Url => {
                if let Some(message) = url_problem(self.url.trim()) {
                    add(Field::Url, message);
                }
            }
            MacroKind::Script => {
                if self.interpreter.is_none() {
                    add(
                        Field::Interpreter,
                        "Choose the interpreter that runs this script",
                    );
                }
                if self.script.trim().is_empty() {
                    add(Field::Script, "Write the script this button runs");
                } else if self.script.len() > MAX_SCRIPT_BYTES {
                    add(
                        Field::Script,
                        &format!("Keep the script to {MAX_SCRIPT_BYTES} bytes or fewer"),
                    );
                }
            }
        }
        errors
    }

    fn argument_list(&self) -> Vec<String> {
        self.arguments
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// The first plain-language problem with a web address, or `None` when the
/// address is one the host accepts.
pub fn url_problem(url: &str) -> Option<&'static str> {
    if url.is_empty() {
        return Some("Give the button a web address");
    }
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return Some("Web links must start with http:// or https://");
    }
    if url.chars().any(char::is_whitespace) {
        return Some("Web links cannot contain spaces");
    }
    if url_host(url).is_none() {
        return Some("Web links need a site name after http:// or https://");
    }
    None
}

/// Parses `#RRGGBB` into red, green and blue bytes.
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let bytes = text.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' || !bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let channel = |start: usize| u8::from_str_radix(&text[start..start + 2], 16).ok();
    Some([channel(1)?, channel(3)?, channel(5)?])
}

/// A lowercase id from free text: ASCII letters and digits, with single dashes
/// between them. Empty text gives `macro`.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(MAX_SLUG_CHARS);
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "macro".to_string()
    } else {
        out
    }
}

/// `slug(label)`, with `-2`, `-3`, ... added until it is not in `existing_ids`.
pub fn unique_id(label: &str, existing_ids: &[String]) -> String {
    let base = slug(label);
    if !existing_ids.contains(&base) {
        return base;
    }
    let mut number = 2;
    loop {
        let candidate = format!("{base}-{number}");
        if !existing_ids.contains(&candidate) {
            return candidate;
        }
        number += 1;
    }
}

/// Turns a host validation message into a field error. Host messages read
/// `macro[0] (id 'x'): problem`; only the problem is kept.
fn host_error(message: &str) -> FieldError {
    let problem = message
        .split_once("): ")
        .or_else(|| message.split_once("]: "))
        .map_or(message, |(_, rest)| rest);
    let field = if problem.contains("label") {
        Field::Label
    } else if problem.contains("color") {
        Field::Colour
    } else if problem.contains("keys") {
        Field::Hotkey
    } else if problem.contains("url") {
        Field::Url
    } else if problem.contains("command") {
        Field::Program
    } else if problem.contains("timeout") {
        Field::Timeout
    } else if problem.contains("interpreter") {
        Field::Interpreter
    } else if problem.contains("script") {
        Field::Script
    } else {
        Field::General
    };
    FieldError {
        field,
        message: capitalise(problem),
    }
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
