use std::collections::BTreeMap;
use std::path::Path;

use deck_protocol::Macro;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::MacroError;
use super::script::{Interpreter, MAX_SCRIPT_BYTES};
use super::writer::write_definitions;
use crate::input::validate_key;

pub(super) const DEFAULT_COLOR: &str = "#5EEAD4";
pub(super) const DEFAULT_TIMEOUT_SECS: u64 = 30;
const MAX_ID_LEN: usize = 64;
pub(super) const MAX_LABEL_CHARS: usize = 48;
const MAX_TIMEOUT_SECS: u64 = 3600;
const MAX_HOTKEY_ENTRIES: usize = 5;
const MAX_URL_BYTES: usize = 2048;
const MAX_ICON_CHARS: usize = 4;

const ALLOWED_FIELDS: [&str; 18] = [
    "id",
    "label",
    "description",
    "group",
    "icon",
    "color",
    "confirm",
    "kind",
    "command",
    "args",
    "cwd",
    "timeout_secs",
    "env",
    "keys",
    "url",
    "interpreter",
    "script",
    "site_icon",
];

/// What a macro does when it runs. `Command` is the default and runs an
/// explicit argv array; `Hotkey` presses a key chord; `Url` opens a web link;
/// `Script` runs script text with an interpreter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MacroKind {
    #[default]
    Command,
    Hotkey,
    Url,
    Script,
}

impl MacroKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Hotkey => "hotkey",
            Self::Url => "url",
            Self::Script => "script",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroDefinition {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub confirm: bool,
    #[serde(default)]
    pub kind: MacroKind,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Hotkey chord: zero or more modifiers followed by one key name.
    #[serde(default)]
    pub keys: Vec<String>,
    /// Web link for `Url` macros. Only http and https are accepted.
    #[serde(default)]
    pub url: String,
    /// Interpreter for `Script` macros.
    #[serde(default)]
    pub interpreter: Option<Interpreter>,
    /// Script text for `Script` macros, 1 to 16384 bytes.
    #[serde(default)]
    pub script: String,
    /// Hash of the site icon stored under `macro-icons`, 16 hex characters.
    /// Set by saving a web macro's site icon; any kind may have one.
    #[serde(default)]
    pub site_icon: Option<String>,
}

fn default_color() -> String {
    DEFAULT_COLOR.to_string()
}

fn default_timeout_secs() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

impl MacroDefinition {
    /// Wire metadata for phones. Deliberately omits command, args, cwd, and env.
    pub fn metadata(&self) -> Macro {
        Macro {
            id: self.id.clone(),
            label: self.label.clone(),
            description: self.description.clone(),
            group: self.group.clone(),
            icon: self.icon.clone(),
            color: self.color.clone(),
            confirm: self.confirm,
            icon_hash: self.site_icon.clone().unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroRegistry {
    macros: Vec<MacroDefinition>,
}

impl MacroRegistry {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_toml(text: &str) -> Result<Self, MacroError> {
        let value: Value = toml::from_str(text)
            .map_err(|error| MacroError::InvalidConfig(parse_error_message(text, &error)))?;
        let table = value.as_table().ok_or_else(|| {
            MacroError::InvalidConfig("macros configuration must be a TOML table".to_string())
        })?;

        for key in table.keys() {
            if key != "macros" {
                return Err(MacroError::InvalidConfig(format!(
                    "unknown top-level key '{key}'"
                )));
            }
        }

        let Some(macros_value) = table.get("macros") else {
            return Ok(Self::empty());
        };
        let entries = macros_value.as_array().ok_or_else(|| {
            MacroError::InvalidConfig("'macros' must be an array of tables".to_string())
        })?;

        let mut definitions = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let table = entry.as_table().ok_or_else(|| {
                MacroError::InvalidConfig(format!("macro[{index}]: expected a table"))
            })?;
            definitions.push(parse_definition(index, table)?);
        }
        Self::from_definitions(definitions)
    }

    /// Validates every definition with the same rules as `from_toml`, including
    /// unique ids. Labels are trimmed. Nothing is kept when one definition fails.
    pub fn from_definitions(definitions: Vec<MacroDefinition>) -> Result<Self, MacroError> {
        let mut macros: Vec<MacroDefinition> = Vec::with_capacity(definitions.len());
        for (index, definition) in definitions.into_iter().enumerate() {
            let validated = validate_definition(index, definition)?;
            if macros.iter().any(|existing| existing.id == validated.id) {
                return Err(MacroError::InvalidConfig(format!(
                    "macro[{index}] (id '{}'): duplicate macro id",
                    validated.id
                )));
            }
            macros.push(validated);
        }
        Ok(Self { macros })
    }

    /// The file text for this registry: a header comment, then one `[[macros]]`
    /// table per definition. Fields at their default value are left out, and the
    /// text parses back to the same registry with `from_toml`.
    pub fn to_toml(&self) -> String {
        write_definitions(&self.macros)
    }

    pub fn load(path: &Path) -> Result<Self, MacroError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_toml(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::empty()),
            Err(error) => Err(MacroError::InvalidConfig(format!(
                "failed to read macros file {}: {error}",
                path.display()
            ))),
        }
    }

    pub fn macros(&self) -> &[MacroDefinition] {
        &self.macros
    }

    pub fn get(&self, id: &str) -> Option<&MacroDefinition> {
        self.macros.iter().find(|definition| definition.id == id)
    }

    /// Metadata for every macro, with no command, args, cwd, or env.
    pub fn metadata(&self) -> Vec<Macro> {
        self.macros.iter().map(MacroDefinition::metadata).collect()
    }
}

fn parse_error_message(text: &str, error: &toml::de::Error) -> String {
    let Some(span) = error.span() else {
        return "failed to parse macros TOML".to_string();
    };
    let mut offset = span.start.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let line = text[..offset].bytes().filter(|&byte| byte == b'\n').count() + 1;
    let line_start = text[..offset]
        .rfind('\n')
        .map_or(0, |position| position + 1);
    let column = text[line_start..offset].chars().count() + 1;
    format!("failed to parse macros TOML at line {line}, column {column}")
}

struct MacroContext<'a> {
    index: usize,
    id: Option<&'a str>,
}

impl MacroContext<'_> {
    fn error(&self, problem: &str) -> MacroError {
        match self.id {
            Some(id) if !id.is_empty() => {
                MacroError::InvalidConfig(format!("macro[{}] (id '{id}'): {problem}", self.index))
            }
            _ => MacroError::InvalidConfig(format!("macro[{}]: {problem}", self.index)),
        }
    }
}

fn parse_definition(index: usize, table: &Table) -> Result<MacroDefinition, MacroError> {
    let raw_id = match table.get("id") {
        None => None,
        Some(Value::String(id)) => Some(id.as_str()),
        Some(_) => {
            return Err(MacroError::InvalidConfig(format!(
                "macro[{index}]: field 'id' must be a string"
            )));
        }
    };
    let context = MacroContext {
        index,
        id: raw_id.filter(|id| !id.is_empty()),
    };

    for key in table.keys() {
        if !ALLOWED_FIELDS.contains(&key.as_str()) {
            return Err(context.error(&format!("unknown field '{key}'")));
        }
    }

    let id = match raw_id {
        Some(id) => id.to_string(),
        None => return Err(context.error("id is required")),
    };
    let kind = match table.get("kind") {
        None => MacroKind::Command,
        Some(Value::String(value)) => match value.as_str() {
            "command" => MacroKind::Command,
            "hotkey" => MacroKind::Hotkey,
            "url" => MacroKind::Url,
            "script" => MacroKind::Script,
            _ => {
                return Err(context.error("field 'kind' must be command, hotkey, url, or script"));
            }
        },
        Some(_) => return Err(context.error("field 'kind' must be a string")),
    };
    for field in kind_forbidden_fields(kind) {
        if table.contains_key(*field) {
            return Err(context.error(&format!(
                "field '{field}' is not valid for kind '{}'",
                kind.as_str()
            )));
        }
    }
    let label = string_field(table, "label", "", &context)?;
    let description = string_field(table, "description", "", &context)?;
    let group = string_field(table, "group", "", &context)?;
    let icon = string_field(table, "icon", "", &context)?;
    let color = string_field(table, "color", DEFAULT_COLOR, &context)?;
    let confirm = match table.get("confirm") {
        None => false,
        Some(Value::Boolean(value)) => *value,
        Some(_) => return Err(context.error("field 'confirm' must be a boolean")),
    };
    let keys = match table.get("keys") {
        None => Vec::new(),
        Some(Value::Array(items)) => {
            let mut keys = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::String(key) => keys.push(key.clone()),
                    _ => return Err(context.error("field 'keys' must be an array of strings")),
                }
            }
            keys
        }
        Some(_) => return Err(context.error("field 'keys' must be an array of strings")),
    };
    let url = string_field(table, "url", "", &context)?;
    let interpreter = match table.get("interpreter") {
        None => None,
        Some(Value::String(value)) => Some(Interpreter::parse(value).ok_or_else(|| {
            context.error(
                "field 'interpreter' must be sh, bash, python, powershell, cmd, or autohotkey",
            )
        })?),
        Some(_) => return Err(context.error("field 'interpreter' must be a string")),
    };
    let script = string_field(table, "script", "", &context)?;
    let site_icon = match table.get("site_icon") {
        None => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => return Err(context.error("field 'site_icon' must be a string")),
    };
    let command = string_field(table, "command", "", &context)?;
    let args = match table.get("args") {
        None => Vec::new(),
        Some(Value::Array(items)) => {
            let mut args = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::String(arg) => args.push(arg.clone()),
                    _ => return Err(context.error("field 'args' must be an array of strings")),
                }
            }
            args
        }
        Some(_) => return Err(context.error("field 'args' must be an array of strings")),
    };
    let cwd = match table.get("cwd") {
        None => None,
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => return Err(context.error("field 'cwd' must be a string")),
    };
    let timeout_secs = match table.get("timeout_secs") {
        None => DEFAULT_TIMEOUT_SECS,
        Some(Value::Integer(value)) => {
            if *value < 1 || *value > MAX_TIMEOUT_SECS as i64 {
                return Err(context.error(&format!("timeout_secs must be 1..={MAX_TIMEOUT_SECS}")));
            }
            *value as u64
        }
        Some(_) => {
            return Err(context.error("field 'timeout_secs' must be an integer"));
        }
    };
    let env = match table.get("env") {
        None => BTreeMap::new(),
        Some(Value::Table(entries)) => {
            let mut env = BTreeMap::new();
            for (key, value) in entries {
                match value {
                    Value::String(value) => {
                        env.insert(key.clone(), value.clone());
                    }
                    _ => return Err(context.error("field 'env' must map strings to strings")),
                }
            }
            env
        }
        Some(_) => return Err(context.error("field 'env' must map strings to strings")),
    };

    Ok(MacroDefinition {
        id,
        label,
        description,
        group,
        icon,
        color,
        confirm,
        kind,
        command,
        args,
        cwd,
        timeout_secs,
        env,
        keys,
        url,
        interpreter,
        script,
        site_icon,
    })
}

/// Fields that only make sense for other kinds. Presence in the file is an error.
fn kind_forbidden_fields(kind: MacroKind) -> &'static [&'static str] {
    match kind {
        MacroKind::Command => &["keys", "url", "interpreter", "script"],
        MacroKind::Hotkey => &[
            "command",
            "args",
            "cwd",
            "env",
            "url",
            "interpreter",
            "script",
        ],
        MacroKind::Url => &[
            "command",
            "args",
            "cwd",
            "env",
            "keys",
            "interpreter",
            "script",
        ],
        MacroKind::Script => &["command", "args", "cwd", "env", "keys", "url"],
    }
}

fn string_field(
    table: &Table,
    key: &str,
    default: &str,
    context: &MacroContext<'_>,
) -> Result<String, MacroError> {
    match table.get(key) {
        None => Ok(default.to_string()),
        Some(Value::String(value)) => Ok(value.clone()),
        Some(_) => Err(context.error(&format!("field '{key}' must be a string"))),
    }
}

fn validate_definition(
    index: usize,
    mut definition: MacroDefinition,
) -> Result<MacroDefinition, MacroError> {
    let raw_id = definition.id.as_str();
    if raw_id.is_empty() {
        return Err(invalid(index, "", "id is required"));
    }
    if !valid_id(raw_id) {
        return Err(invalid(index, raw_id, "id must match [a-z0-9_-]{1,64}"));
    }

    let label = definition.label.trim().to_string();
    let label_chars = label.chars().count();
    if label_chars == 0 || label_chars > MAX_LABEL_CHARS {
        return Err(invalid(
            index,
            raw_id,
            &format!("label must be 1..={MAX_LABEL_CHARS} characters after trimming"),
        ));
    }
    definition.label = label;

    if !valid_color(&definition.color) {
        return Err(invalid(index, raw_id, "color must match #RRGGBB"));
    }

    match definition.site_icon.take() {
        None => {}
        Some(hash) if hash.is_empty() => {}
        Some(hash) if is_hex_icon_hash(&hash) => {
            definition.site_icon = Some(hash.to_ascii_lowercase());
        }
        Some(_) => {
            return Err(invalid(
                index,
                raw_id,
                "site_icon must be 16 hexadecimal characters",
            ));
        }
    }

    if definition.icon.chars().count() > MAX_ICON_CHARS {
        return Err(invalid(index, raw_id, "icon must be at most 4 characters"));
    }

    if let Some(field) = field_for_other_kind(&definition) {
        return Err(invalid(
            index,
            raw_id,
            &format!(
                "field '{field}' is not valid for kind '{}'",
                definition.kind.as_str()
            ),
        ));
    }

    if definition.timeout_secs == 0 || definition.timeout_secs > MAX_TIMEOUT_SECS {
        return Err(invalid(
            index,
            raw_id,
            &format!("timeout_secs must be 1..={MAX_TIMEOUT_SECS}"),
        ));
    }

    match definition.kind {
        MacroKind::Command => {
            if definition.command.trim().is_empty() {
                return Err(invalid(index, raw_id, "command is required"));
            }
        }
        MacroKind::Hotkey => {
            if let Err(problem) = validate_hotkey(&definition.keys) {
                return Err(invalid(index, raw_id, &problem));
            }
        }
        MacroKind::Url => {
            if let Err(problem) = validate_url(&definition.url) {
                return Err(invalid(index, raw_id, &problem));
            }
        }
        MacroKind::Script => {
            if let Err(problem) = validate_script(definition.interpreter, &definition.script) {
                return Err(invalid(index, raw_id, &problem));
            }
        }
    }

    Ok(definition)
}

/// A field that is set on a definition but belongs to another kind.
fn field_for_other_kind(definition: &MacroDefinition) -> Option<&'static str> {
    kind_forbidden_fields(definition.kind)
        .iter()
        .copied()
        .find(|field| match *field {
            "command" => !definition.command.is_empty(),
            "args" => !definition.args.is_empty(),
            "cwd" => definition.cwd.is_some(),
            "env" => !definition.env.is_empty(),
            "keys" => !definition.keys.is_empty(),
            "url" => !definition.url.is_empty(),
            "interpreter" => definition.interpreter.is_some(),
            "script" => !definition.script.is_empty(),
            _ => false,
        })
}

fn validate_hotkey(keys: &[String]) -> Result<(), String> {
    let Some((last, modifiers)) = keys.split_last() else {
        return Err(format!("keys must have 1..={MAX_HOTKEY_ENTRIES} entries"));
    };
    if keys.len() > MAX_HOTKEY_ENTRIES {
        return Err(format!("keys must have 1..={MAX_HOTKEY_ENTRIES} entries"));
    }

    let mut seen: Vec<&str> = Vec::with_capacity(modifiers.len());
    for (position, key) in modifiers.iter().enumerate() {
        if !is_modifier(key) {
            return Err(format!(
                "keys entry {} must be ctrl, alt, shift, or meta",
                position + 1
            ));
        }
        if seen.contains(&key.as_str()) {
            return Err(format!("keys entry {} repeats a modifier", position + 1));
        }
        seen.push(key);
    }

    if is_modifier(last) {
        return Err("the last keys entry must be a key name, not a modifier".to_string());
    }
    if !validate_key(last) {
        return Err(format!(
            "keys entry {} is not a supported key name",
            keys.len()
        ));
    }
    Ok(())
}

/// Modifier names accepted in a hotkey chord, in the order the editor lists them.
pub const MODIFIER_NAMES: [&str; 4] = ["ctrl", "alt", "shift", "meta"];

/// The modifier names a hotkey chord may start with.
pub fn accepted_modifier_names() -> &'static [&'static str] {
    &MODIFIER_NAMES
}

fn is_modifier(key: &str) -> bool {
    MODIFIER_NAMES.contains(&key)
}

fn validate_script(interpreter: Option<Interpreter>, script: &str) -> Result<(), String> {
    if interpreter.is_none() {
        return Err("interpreter is required".to_string());
    }
    if script.trim().is_empty() {
        return Err("script is required".to_string());
    }
    if script.len() > MAX_SCRIPT_BYTES {
        return Err(format!("script must be at most {MAX_SCRIPT_BYTES} bytes"));
    }
    Ok(())
}

fn validate_url(url: &str) -> Result<(), String> {
    if url.is_empty() {
        return Err("url is required".to_string());
    }
    if url.len() > MAX_URL_BYTES {
        return Err(format!("url must be at most {MAX_URL_BYTES} bytes"));
    }
    if url
        .bytes()
        .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
    {
        return Err("url must not contain spaces or control characters".to_string());
    }
    let Some((scheme, _)) = url.split_once("://") else {
        return Err("url must start with http:// or https://".to_string());
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return Err("url must start with http:// or https://".to_string());
    }
    if url_host(url).is_none() {
        return Err("url must include a host".to_string());
    }
    Ok(())
}

/// Host part of an http or https URL: no userinfo, path, query, or fragment.
/// Returns `None` when the URL has no scheme separator or the host is empty.
pub fn url_host(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    if host.is_empty() || host.starts_with(':') {
        return None;
    }
    Some(host)
}

fn invalid(index: usize, id: &str, problem: &str) -> MacroError {
    if id.is_empty() {
        MacroError::InvalidConfig(format!("macro[{index}]: {problem}"))
    } else {
        MacroError::InvalidConfig(format!("macro[{index}] (id '{id}'): {problem}"))
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        })
}

fn is_hex_icon_hash(value: &str) -> bool {
    value.len() == 16 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::{accepted_modifier_names, validate_hotkey};

    #[test]
    fn accepted_modifier_names_are_the_only_modifiers_a_chord_may_start_with() {
        assert_eq!(accepted_modifier_names(), ["ctrl", "alt", "shift", "meta"]);
        for name in accepted_modifier_names() {
            assert!(validate_hotkey(&[(*name).to_string(), "a".to_string()]).is_ok());
        }
        for name in ["super", "win", "cmd", "control", "Ctrl"] {
            assert!(validate_hotkey(&[name.to_string(), "a".to_string()]).is_err());
        }
    }
}
