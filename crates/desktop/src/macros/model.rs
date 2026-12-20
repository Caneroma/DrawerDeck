//! Editor form state for one macro button. Pure logic with no egui types:
//! `to_definition` builds the host's `MacroDefinition`, and `validate` checks
//! the form with the plain-language rules first, then with the host validator,
//! so each message can be shown next to the field it belongs to.

use std::collections::BTreeMap;

use deck_host::macros::MacroError;
use deck_host::macros::registry::{MacroDefinition, MacroKind, MacroRegistry, url_host};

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
    /// Typed text, so a half-typed number survives until validation.
    pub timeout: String,
    pub cwd: Option<String>,
    pub env: BTreeMap<String, String>,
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
            timeout: DEFAULT_TIMEOUT_SECS.to_string(),
            cwd: None,
            env: BTreeMap::new(),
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
            timeout: definition.timeout_secs.to_string(),
            cwd: definition.cwd.clone(),
            env: definition.env.clone(),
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
            MacroKind::Script => {}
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
            MacroKind::Script => {}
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
mod tests {
    use super::*;
    use serde_json::json;

    fn definition(value: serde_json::Value) -> MacroDefinition {
        serde_json::from_value(value).expect("fixture parses")
    }

    fn command_definition() -> MacroDefinition {
        definition(json!({
            "id": "open-notes",
            "label": "Open notes",
            "description": "Opens the notes app",
            "group": "Work",
            "icon": "N",
            "color": "#60A5FA",
            "confirm": true,
            "kind": "command",
            "command": "notes",
            "args": ["--new", "--quiet"],
            "cwd": "/home/user",
            "timeout_secs": 45,
            "env": {"MODE": "fast"},
        }))
    }

    fn valid_command_form() -> MacroForm {
        MacroForm {
            label: "Open notes".into(),
            program: "notes".into(),
            ..MacroForm::default()
        }
    }

    fn fields(errors: &[FieldError]) -> Vec<Field> {
        errors.iter().map(|error| error.field).collect()
    }

    #[test]
    fn default_form_has_no_panics_and_reports_the_missing_fields() {
        let form = MacroForm::default();
        let errors = form.validate(&[]);
        assert_eq!(fields(&errors), vec![Field::Label, Field::Program]);
        assert_eq!(form.to_definition(&[]).label, "");
    }

    #[test]
    fn from_definition_then_to_definition_keeps_every_field() {
        let original = command_definition();
        let form = MacroForm::from_definition(&original);
        assert_eq!(form.arguments, "--new\n--quiet");
        assert_eq!(form.timeout, "45");
        let rebuilt = form.to_definition(&[]);
        assert_eq!(rebuilt, original);
    }

    #[test]
    fn hotkey_and_url_definitions_round_trip() {
        let hotkey = definition(json!({
            "id": "mute-mic", "label": "Mute mic", "kind": "hotkey",
            "keys": ["ctrl", "shift", "m"],
        }));
        assert_eq!(
            MacroForm::from_definition(&hotkey).to_definition(&[]),
            hotkey
        );

        let link = definition(json!({
            "id": "docs", "label": "Docs", "kind": "url",
            "url": "https://example.com/docs",
        }));
        assert_eq!(MacroForm::from_definition(&link).to_definition(&[]), link);
    }

    #[test]
    fn to_definition_drops_fields_that_belong_to_another_kind() {
        let form = MacroForm {
            label: "Mute".into(),
            kind: MacroKind::Hotkey,
            chord: vec!["mute".into()],
            program: "stale".into(),
            url: "https://example.com".into(),
            arguments: "left over".into(),
            cwd: Some("/tmp".into()),
            ..MacroForm::default()
        };
        let built = form.to_definition(&[]);
        assert_eq!(built.keys, ["mute"]);
        assert!(built.command.is_empty());
        assert!(built.args.is_empty());
        assert!(built.url.is_empty());
        assert_eq!(built.cwd, None);
    }

    #[test]
    fn to_definition_trims_the_label_and_drops_blank_argument_lines() {
        let form = MacroForm {
            label: "  Open notes  ".into(),
            program: " notes ".into(),
            arguments: "--new\n\n   \n--quiet\r\n".into(),
            ..MacroForm::default()
        };
        let built = form.to_definition(&[]);
        assert_eq!(built.label, "Open notes");
        assert_eq!(built.command, "notes");
        assert_eq!(built.args, ["--new", "--quiet"]);
    }

    #[test]
    fn new_button_gets_an_id_from_its_label_unique_among_existing_ids() {
        let existing = vec!["open-notes".to_string(), "open-notes-2".to_string()];
        let built = valid_command_form().to_definition(&existing);
        assert_eq!(built.id, "open-notes-3");
        let first = valid_command_form().to_definition(&[]);
        assert_eq!(first.id, "open-notes");
    }

    #[test]
    fn editing_keeps_the_existing_id() {
        let mut form = MacroForm::from_definition(&command_definition());
        form.label = "Renamed".into();
        let built = form.to_definition(&["open-notes".to_string()]);
        assert_eq!(built.id, "open-notes");
        assert_eq!(built.label, "Renamed");
    }

    #[test]
    fn a_valid_form_has_no_errors() {
        assert!(valid_command_form().validate(&[]).is_empty());
        let hotkey = MacroForm {
            label: "Play".into(),
            kind: MacroKind::Hotkey,
            chord: vec!["play_pause".into()],
            ..MacroForm::default()
        };
        assert!(hotkey.validate(&[]).is_empty());
        let link = MacroForm {
            label: "Docs".into(),
            kind: MacroKind::Url,
            url: "https://example.com/docs".into(),
            ..MacroForm::default()
        };
        assert!(link.validate(&[]).is_empty());
    }

    #[test]
    fn empty_and_long_names_are_reported_on_the_label() {
        let blank = MacroForm {
            label: "   ".into(),
            ..valid_command_form()
        };
        let errors = blank.validate(&[]);
        assert_eq!(errors[0].field, Field::Label);
        assert_eq!(errors[0].message, "Give the button a name");

        let long = MacroForm {
            label: "x".repeat(MAX_LABEL_CHARS + 1),
            ..valid_command_form()
        };
        assert_eq!(long.validate(&[])[0].field, Field::Label);

        let exact = MacroForm {
            label: "x".repeat(MAX_LABEL_CHARS),
            ..valid_command_form()
        };
        assert!(exact.validate(&[]).is_empty());
    }

    #[test]
    fn icon_longer_than_four_characters_is_reported() {
        let form = MacroForm {
            icon: "abcde".into(),
            ..valid_command_form()
        };
        assert_eq!(form.validate(&[])[0].field, Field::Icon);
        let symbol = MacroForm {
            icon: "🔊".into(),
            ..valid_command_form()
        };
        assert!(symbol.validate(&[]).is_empty());
    }

    #[test]
    fn colour_must_be_a_six_digit_hex_value() {
        for colour in ["", "5EEAD4", "#5EEAD", "#GGGGGG"] {
            let form = MacroForm {
                colour: colour.into(),
                ..valid_command_form()
            };
            assert_eq!(form.validate(&[])[0].field, Field::Colour, "{colour:?}");
        }
    }

    #[test]
    fn timeout_must_be_a_whole_number_from_one_to_3600() {
        for timeout in ["", "0", "3601", "abc", "-5", "1.5"] {
            let form = MacroForm {
                timeout: timeout.into(),
                ..valid_command_form()
            };
            let errors = form.validate(&[]);
            assert_eq!(fields(&errors), vec![Field::Timeout], "{timeout:?}");
        }
        for timeout in ["1", " 3600 "] {
            let form = MacroForm {
                timeout: timeout.into(),
                ..valid_command_form()
            };
            assert!(form.validate(&[]).is_empty(), "{timeout:?}");
        }
    }

    #[test]
    fn command_needs_a_program() {
        let form = MacroForm {
            program: "  ".into(),
            ..valid_command_form()
        };
        let errors = form.validate(&[]);
        assert_eq!(errors[0].field, Field::Program);
        assert_eq!(errors[0].message, "Choose a program to run");
    }

    #[test]
    fn hotkey_needs_a_chord() {
        let form = MacroForm {
            label: "Play".into(),
            kind: MacroKind::Hotkey,
            ..MacroForm::default()
        };
        let errors = form.validate(&[]);
        assert_eq!(fields(&errors), vec![Field::Hotkey]);
        assert_eq!(errors[0].message, "Press the keys this button should send");
    }

    #[test]
    fn web_addresses_get_plain_sentences() {
        assert_eq!(url_problem(""), Some("Give the button a web address"));
        assert_eq!(
            url_problem("ftp://example.com"),
            Some("Web links must start with http:// or https://")
        );
        assert_eq!(
            url_problem("example.com"),
            Some("Web links must start with http:// or https://")
        );
        assert_eq!(
            url_problem("https://exa mple.com"),
            Some("Web links cannot contain spaces")
        );
        assert_eq!(
            url_problem("https://"),
            Some("Web links need a site name after http:// or https://")
        );
        assert_eq!(url_problem("HTTPS://example.com/a?b=c"), None);
    }

    #[test]
    fn a_blank_web_address_fails_on_the_url_field() {
        let form = MacroForm {
            label: "Docs".into(),
            kind: MacroKind::Url,
            ..MacroForm::default()
        };
        let errors = form.validate(&[]);
        assert_eq!(fields(&errors), vec![Field::Url]);
    }

    #[test]
    fn host_rules_back_up_the_form_checks() {
        let repeated = MacroForm {
            label: "Copy".into(),
            kind: MacroKind::Hotkey,
            chord: vec!["ctrl".into(), "ctrl".into(), "c".into()],
            ..MacroForm::default()
        };
        let errors = repeated.validate(&[]);
        assert_eq!(errors[0].field, Field::Hotkey);
        assert_eq!(errors[0].message, "Keys entry 2 repeats a modifier");

        let modifier_last = MacroForm {
            label: "Copy".into(),
            kind: MacroKind::Hotkey,
            chord: vec!["ctrl".into()],
            ..MacroForm::default()
        };
        assert_eq!(modifier_last.validate(&[])[0].field, Field::Hotkey);
    }

    #[test]
    fn a_duplicate_id_is_a_general_error() {
        let others = vec![command_definition()];
        let form = MacroForm {
            id: "open-notes".into(),
            label: "Another".into(),
            program: "notes".into(),
            ..MacroForm::default()
        };
        let errors = form.validate(&others);
        assert_eq!(fields(&errors), vec![Field::General]);
        assert_eq!(errors[0].message, "Duplicate macro id");
    }

    #[test]
    fn host_error_keeps_only_the_problem_and_names_the_field() {
        let error = host_error("macro[2] (id 'x'): url must start with http:// or https://");
        assert_eq!(error.field, Field::Url);
        assert_eq!(error.message, "Url must start with http:// or https://");

        let plain = host_error("macro[0]: id is required");
        assert_eq!(plain.field, Field::General);
        assert_eq!(plain.message, "Id is required");

        assert_eq!(host_error("").field, Field::General);
    }

    #[test]
    fn parse_hex_reads_six_digit_colours_only() {
        assert_eq!(parse_hex("#5EEAD4"), Some([0x5E, 0xEA, 0xD4]));
        assert_eq!(parse_hex("#5eead4"), Some([0x5E, 0xEA, 0xD4]));
        for text in [
            "", "#", "5EEAD4", "#5EEAD", "#5EEAD44", "#GGGGGG", " #5EEAD4", "#5EEAD4 ", "#é12345",
        ] {
            assert_eq!(parse_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn swatches_are_valid_colours_the_host_accepts() {
        assert_eq!(SWATCHES.len(), 8);
        assert!(SWATCHES.contains(&"#DAFA9C"));
        assert!(SWATCHES.contains(&DEFAULT_COLOUR));
        for colour in SWATCHES {
            assert!(parse_hex(colour).is_some(), "{colour}");
            let form = MacroForm {
                colour: colour.into(),
                ..valid_command_form()
            };
            assert!(form.validate(&[]).is_empty(), "{colour}");
        }
    }

    #[test]
    fn slug_makes_lowercase_dash_separated_ids() {
        assert_eq!(slug("Play / Pause"), "play-pause");
        assert_eq!(slug("  Mute  "), "mute");
        assert_eq!(slug("Mute 🔇"), "mute");
        assert_eq!(slug(""), "macro");
        assert_eq!(slug("🔇"), "macro");
        let long = slug(&"ab-".repeat(40));
        assert!(long.len() <= MAX_SLUG_CHARS);
        assert!(!long.ends_with('-'));
    }

    #[test]
    fn unique_id_adds_a_number_until_the_id_is_free() {
        assert_eq!(unique_id("Mute", &[]), "mute");
        let taken = vec!["mute".to_string(), "mute-2".to_string()];
        assert_eq!(unique_id("Mute", &taken), "mute-3");
    }
}
