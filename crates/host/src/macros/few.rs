//! A one-of-a-few button (`kind = "few"`): the table `[macros.few]` lists two to
//! four outputs of the sound system. Choosing one makes it the PC's default output
//! (and its port, where it has one). Each output's `name` and `port` are the sound
//! system's own names: they stay on the PC. A device learns only the number, the
//! label and the picture of each output (see `MacroDefinition::metadata`).

use deck_protocol::Choice;
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

use super::icon::valid_icon;

/// The most outputs a button of one of a few offers.
pub const MAX_OUTPUTS: usize = 4;
/// The fewest outputs a button of one of a few offers: one would be no choice.
pub const MIN_OUTPUTS: usize = 2;
/// The most characters of an output's label: the word on the button, read at a glance.
pub const MAX_LABEL_CHARS: usize = 14;
/// The most bytes of a sound system name or port name.
const MAX_NAME_BYTES: usize = 256;
const SPEC_FIELDS: [&str; 1] = ["outputs"];
const OUTPUT_FIELDS: [&str; 4] = ["name", "port", "label", "icon"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FewSpec {
    pub outputs: Vec<FewOutput>,
}

/// One output a button of one of a few chooses. `name` is the sound system's
/// name of the output (a sink); `port` is the port of that sink, when it has
/// several (speakers and headphones of one laptop). `label` is the word on the
/// button and `icon` its picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FewOutput {
    pub name: String,
    #[serde(default)]
    pub port: Option<String>,
    pub label: String,
    #[serde(default)]
    pub icon: String,
}

/// The table `[macros.few]` as the file has it: `outputs` only.
pub(super) fn parse(table: &Table) -> Result<FewSpec, String> {
    if let Some(key) = table
        .keys()
        .find(|key| !SPEC_FIELDS.contains(&key.as_str()))
    {
        return Err(format!("unknown field 'few.{key}'"));
    }
    let Some(value) = table.get("outputs") else {
        return Err("field 'few.outputs' is required".to_string());
    };
    let Value::Array(items) = value else {
        return Err("field 'few.outputs' must be an array of tables".to_string());
    };
    let mut outputs = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Value::Table(entries) = item else {
            return Err("field 'few.outputs' must be an array of tables".to_string());
        };
        outputs.push(parse_output(index + 1, entries)?);
    }
    let spec = FewSpec { outputs };
    check(&spec)?;
    Ok(spec)
}

fn parse_output(number: usize, table: &Table) -> Result<FewOutput, String> {
    if let Some(key) = table
        .keys()
        .find(|key| !OUTPUT_FIELDS.contains(&key.as_str()))
    {
        return Err(format!(
            "output {number}: unknown field 'few.outputs.{key}'"
        ));
    }
    let text = |key: &str| -> Result<Option<String>, String> {
        match table.get(key) {
            None => Ok(None),
            Some(Value::String(value)) => Ok(Some(value.clone())),
            Some(_) => Err(format!(
                "output {number}: field 'few.outputs.{key}' must be a string"
            )),
        }
    };
    let name = text("name")?.ok_or_else(|| format!("output {number}: field 'name' is required"))?;
    let label =
        text("label")?.ok_or_else(|| format!("output {number}: field 'label' is required"))?;
    Ok(FewOutput {
        name,
        port: text("port")?,
        label,
        icon: text("icon")?.unwrap_or_default(),
    })
}

/// The rules a button of one of a few keeps: two to four outputs, each with a
/// plain name and port, a label of 1 to 14 characters that no other output shares
/// (whatever its case), a valid picture, and no output listed twice.
pub(super) fn check(spec: &FewSpec) -> Result<(), String> {
    let count = spec.outputs.len();
    if !(MIN_OUTPUTS..=MAX_OUTPUTS).contains(&count) {
        return Err(format!(
            "field 'few.outputs' must list {MIN_OUTPUTS} to {MAX_OUTPUTS} outputs"
        ));
    }
    for (index, output) in spec.outputs.iter().enumerate() {
        let number = index + 1;
        check_name(&output.name)
            .map_err(|problem| format!("output {number}: field 'name' {problem}"))?;
        if let Some(port) = &output.port {
            check_name(port)
                .map_err(|problem| format!("output {number}: field 'port' {problem}"))?;
        }
        let label = output.label.trim();
        let label_chars = label.chars().count();
        if label_chars == 0 || label_chars > MAX_LABEL_CHARS {
            return Err(format!(
                "output {number}: field 'label' must be 1 to {MAX_LABEL_CHARS} characters"
            ));
        }
        if label.chars().any(char::is_control) {
            return Err(format!(
                "output {number}: field 'label' must not contain control characters"
            ));
        }
        if !output.icon.is_empty() && !valid_icon(&output.icon) {
            return Err(format!(
                "output {number}: field 'icon' must be at most 4 characters, or : and a picture name such as :headphones"
            ));
        }
    }
    for (index, output) in spec.outputs.iter().enumerate() {
        let label = label_key(&output.label);
        if let Some(earlier) = spec.outputs[..index]
            .iter()
            .position(|other| label_key(&other.label) == label)
        {
            return Err(format!(
                "output {}: field 'label' is the same as output {}'s",
                index + 1,
                earlier + 1
            ));
        }
    }
    for (index, output) in spec.outputs.iter().enumerate() {
        let same = spec.outputs[..index]
            .iter()
            .any(|earlier| earlier.name == output.name && earlier.port == output.port);
        if same {
            return Err(format!(
                "output {}: the same output is listed twice",
                index + 1
            ));
        }
    }
    Ok(())
}

/// Whether `value` is a sound system name or port name the tools take: one plain
/// argument (see `check_name`).
pub fn plain_name(value: &str) -> bool {
    check_name(value).is_ok()
}

/// A sound system name or port name: one plain argument. Spaces are kept (the
/// name is passed as one argument, never through a shell); control characters
/// and a leading dash, which a tool would read as an option, are refused.
fn check_name(value: &str) -> Result<(), &'static str> {
    if value.is_empty() {
        return Err("is required");
    }
    if value.len() > MAX_NAME_BYTES {
        return Err("must be at most 256 bytes");
    }
    if value.chars().any(char::is_control) {
        return Err("must not contain control characters");
    }
    if value.starts_with('-') {
        return Err("must not start with a dash");
    }
    Ok(())
}

/// The key two labels are compared by: trimmed, and Unicode-lowercased, so that "É" and
/// "é" are one label. The window compares with this same function.
pub fn label_key(label: &str) -> String {
    label.trim().to_lowercase()
}

/// The outputs as the device sees them: the number of each, its label and its
/// picture. Nothing of the sound system's names is in them.
pub fn choices(spec: &FewSpec) -> Vec<Choice> {
    spec.outputs
        .iter()
        .enumerate()
        .map(|(index, output)| Choice {
            id: index as u32 + 1,
            label: output.label.trim().to_string(),
            icon: output.icon.clone(),
        })
        .collect()
}

/// The value of `outputs` as the file is written: an array of inline tables.
pub(super) fn outputs_text(spec: &FewSpec) -> String {
    let items = spec
        .outputs
        .iter()
        .map(|output| {
            let mut table = Table::new();
            table.insert("name".into(), Value::String(output.name.clone()));
            if let Some(port) = &output.port {
                table.insert("port".into(), Value::String(port.clone()));
            }
            table.insert("label".into(), Value::String(output.label.clone()));
            if !output.icon.is_empty() {
                table.insert("icon".into(), Value::String(output.icon.clone()));
            }
            Value::Table(table)
        })
        .collect();
    Value::Array(items).to_string()
}

#[cfg(test)]
#[path = "few_tests.rs"]
mod tests;
