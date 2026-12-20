//! Writes a macro catalog as `macros.toml` text. Only non-default fields are
//! written, so the file stays short and reads back to the same definitions.

use toml::Value;

use super::MacroDefinition;
use super::registry::{DEFAULT_COLOR, DEFAULT_TIMEOUT_SECS, MacroKind};

const FILE_HEADER: &str = "# Open Deck macros.\n\
# Saved by Open Deck on this PC. Connected phones and tablets see each macro's\n\
# label, description, group, icon, and color. They never see its keys, URL,\n\
# command, arguments, working directory, or environment.\n";

pub(super) fn write_definitions(definitions: &[MacroDefinition]) -> String {
    let mut out = String::from(FILE_HEADER);
    for definition in definitions {
        out.push_str("\n[[macros]]\n");
        write_definition(&mut out, definition);
    }
    out
}

fn write_definition(out: &mut String, definition: &MacroDefinition) {
    push_line(out, "id", &quote(&definition.id));
    push_line(out, "label", &quote(&definition.label));
    push_text(out, "description", &definition.description);
    push_text(out, "group", &definition.group);
    push_text(out, "icon", &definition.icon);
    if definition.color != DEFAULT_COLOR {
        push_line(out, "color", &quote(&definition.color));
    }
    if definition.confirm {
        out.push_str("confirm = true\n");
    }
    if let Some(hash) = definition
        .site_icon
        .as_deref()
        .filter(|hash| !hash.is_empty())
    {
        push_line(out, "site_icon", &quote(hash));
    }
    if definition.kind != MacroKind::Command {
        push_line(out, "kind", &quote(definition.kind.as_str()));
    }
    push_text(out, "command", &definition.command);
    if !definition.args.is_empty() {
        let items = definition.args.iter().cloned().map(Value::String).collect();
        push_line(out, "args", &Value::Array(items).to_string());
    }
    if let Some(cwd) = &definition.cwd {
        push_line(out, "cwd", &quote(cwd));
    }
    if definition.timeout_secs != DEFAULT_TIMEOUT_SECS {
        push_line(out, "timeout_secs", &definition.timeout_secs.to_string());
    }
    if !definition.keys.is_empty() {
        let items = definition.keys.iter().cloned().map(Value::String).collect();
        push_line(out, "keys", &Value::Array(items).to_string());
    }
    push_text(out, "url", &definition.url);
    if let Some(interpreter) = definition.interpreter {
        push_line(out, "interpreter", &quote(interpreter.as_str()));
    }
    push_text(out, "script", &definition.script);
    if !definition.env.is_empty() {
        out.push_str("\n[macros.env]\n");
        for (key, value) in &definition.env {
            push_line(out, &env_key(key), &quote(value));
        }
    }
}

fn push_text(out: &mut String, key: &str, value: &str) {
    if !value.is_empty() {
        push_line(out, key, &quote(value));
    }
}

fn push_line(out: &mut String, key: &str, value: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(value);
    out.push('\n');
}

fn quote(value: &str) -> String {
    Value::String(value.to_string()).to_string()
}

/// Bare TOML keys are written as-is. Anything else is quoted.
fn env_key(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
    if bare { key.to_string() } else { quote(key) }
}
