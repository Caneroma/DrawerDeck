use std::collections::BTreeMap;
use std::path::Path;

use deck_protocol::Macro;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::MacroError;

const DEFAULT_COLOR: &str = "#5EEAD4";
const DEFAULT_TIMEOUT_SECS: u64 = 30;
const MAX_ID_LEN: usize = 64;
const MAX_LABEL_CHARS: usize = 48;
const MAX_TIMEOUT_SECS: u64 = 3600;

const ALLOWED_FIELDS: [&str; 12] = [
    "id",
    "label",
    "description",
    "group",
    "icon",
    "color",
    "confirm",
    "command",
    "args",
    "cwd",
    "timeout_secs",
    "env",
];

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
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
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

        let mut macros = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let table = entry.as_table().ok_or_else(|| {
                MacroError::InvalidConfig(format!("macro[{index}]: expected a table"))
            })?;
            let validated = validate_definition(index, parse_definition(index, table)?)?;
            if macros
                .iter()
                .any(|existing: &MacroDefinition| existing.id == validated.id)
            {
                return Err(MacroError::InvalidConfig(format!(
                    "macro[{index}] (id '{}'): duplicate macro id",
                    validated.id
                )));
            }
            macros.push(validated);
        }
        Ok(Self { macros })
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
        command,
        args,
        cwd,
        timeout_secs,
        env,
    })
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

    if definition.timeout_secs == 0 || definition.timeout_secs > MAX_TIMEOUT_SECS {
        return Err(invalid(
            index,
            raw_id,
            &format!("timeout_secs must be 1..={MAX_TIMEOUT_SECS}"),
        ));
    }

    if definition.command.trim().is_empty() {
        return Err(invalid(index, raw_id, "command is required"));
    }

    Ok(definition)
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

fn valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}
