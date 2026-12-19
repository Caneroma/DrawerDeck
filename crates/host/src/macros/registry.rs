use std::collections::BTreeMap;
use std::path::Path;

use deck_protocol::Macro;
use serde::{Deserialize, Serialize};

use super::MacroError;

const DEFAULT_COLOR: &str = "#5EEAD4";
const DEFAULT_TIMEOUT_SECS: u64 = 30;
const MAX_ID_LEN: usize = 64;
const MAX_LABEL_CHARS: usize = 48;
const MAX_TIMEOUT_SECS: u64 = 3600;

fn default_color() -> String {
    DEFAULT_COLOR.to_string()
}

fn default_timeout_secs() -> u64 {
    DEFAULT_TIMEOUT_SECS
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

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    #[serde(default)]
    macros: Vec<MacroDefinition>,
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
        let file: RawFile = toml::from_str(text).map_err(|error| {
            MacroError::InvalidConfig(format!("failed to parse macros: {}", error.message()))
        })?;

        let mut macros = Vec::with_capacity(file.macros.len());
        for (index, definition) in file.macros.into_iter().enumerate() {
            let validated = validate_definition(index, definition)?;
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
