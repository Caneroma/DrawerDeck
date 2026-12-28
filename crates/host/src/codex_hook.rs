//! Codex's hook: the `drawerdeck-codex-hook` command of both programs. Codex runs it for each event with
//! the event's JSON on stdin and reads what it prints. The command hands the few fields it needs to
//! the running app over loopback, the address and secret being kept in `codex-hook.json` in the
//! data folder. It prints a line only when the app decides a permission request. Every failure is
//! silent and exits 0. Nothing is logged, and the prompt and the last message never leave the command.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::asks::listen::{self, AskFn};
use crate::local_hook::{self, random_secret, read_address, write_address};

/// The one path the command calls.
pub const PATH: &str = "/codex/hook";
/// The file that keeps the port and the secret, owner-only, in the data folder.
pub const ADDRESS_FILE: &str = "codex-hook.json";
/// The largest event read from stdin, and the largest answer read back.
pub const MAX_EVENT: usize = 1024 * 1024;
/// How long an event waits for the app: a second. A permission request waits for the device.
const EVENT_WAIT: Duration = Duration::from_secs(1);
const PERMISSION_WAIT: Duration = Duration::from_secs(60);
/// The fields of the event that go to the app. The prompt, the last message and the transcript
/// path are not among them.
const FIELDS: [&str; 7] = [
    "hook_event_name",
    "session_id",
    "cwd",
    "model",
    "turn_id",
    "tool_name",
    "tool_input",
];
// `tool_response`, the prompt, the last message and the transcript path are not among them.
const PERMISSION_REQUEST: &str = "PermissionRequest";

/// The command: reads the event from `input`, asks the app, and writes its answer to `output`.
/// Returns nothing: every failure is silent, so the command always exits 0.
pub fn run_client(data_dir: &Path, input: &mut dyn Read, output: &mut dyn Write) {
    let mut text = Vec::new();
    let read = Read::take(&mut *input, MAX_EVENT as u64 + 1).read_to_end(&mut text);
    if read.is_err() || text.len() > MAX_EVENT {
        return;
    }
    let Some((event, name)) = event_fields(&text) else {
        return;
    };
    let wait = if name == PERMISSION_REQUEST {
        PERMISSION_WAIT
    } else {
        EVENT_WAIT
    };
    let Some((port, secret)) = read_address(&data_dir.join(ADDRESS_FILE)) else {
        return;
    };
    let body = event.to_string();
    let Some(reply) = local_hook::ask(PATH, port, &secret, body.as_bytes(), wait) else {
        return;
    };
    if let Some(line) = printed_answer(&reply) {
        let _ = writeln!(output, "{line}");
    }
}

/// The fields of the event that the app needs, and its name. None when the JSON is not an object
/// with a name.
fn event_fields(text: &[u8]) -> Option<(Value, String)> {
    let Value::Object(object) = serde_json::from_slice::<Value>(text).ok()? else {
        return None;
    };
    let name = object.get("hook_event_name")?.as_str()?.to_string();
    if name.is_empty() || name.len() > 64 {
        return None;
    }
    let kept: Map<String, Value> = FIELDS
        .iter()
        .filter_map(|key| {
            object
                .get(*key)
                .map(|value| ((*key).to_string(), value.clone()))
        })
        .collect();
    Some((Value::Object(kept), name))
}

/// The line Codex reads: only the decision's behaviour and message, with the event's name.
fn printed_answer(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let output = value.get("hookSpecificOutput")?;
    if output.get("hookEventName")?.as_str()? != PERMISSION_REQUEST {
        return None;
    }
    let decision = output.get("decision")?;
    let behavior = decision.get("behavior")?.as_str()?;
    if behavior != "allow" && behavior != "deny" {
        return None;
    }
    let message = decision
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("");
    Some(
        json!({
            "hookSpecificOutput": {
                "hookEventName": PERMISSION_REQUEST,
                "decision": {"behavior": behavior, "message": message}
            }
        })
        .to_string(),
    )
}

/// The running hook: a listener on loopback, and the address file that the command reads. The
/// file is removed when this is dropped, and the listener stops with it.
pub struct CodexHook {
    listener: listen::Listener,
    file: PathBuf,
}

impl CodexHook {
    /// Starts the listener and writes the address file into `data_dir`.
    pub async fn start(data_dir: &Path, ask: AskFn) -> std::io::Result<Self> {
        let secret = random_secret();
        let listener = listen::start_path(PATH, None, secret.clone(), ask).await?;
        let file = data_dir.join(ADDRESS_FILE);
        write_address(&file, listener.addr.port(), &secret)?;
        Ok(Self { listener, file })
    }

    pub fn port(&self) -> u16 {
        self.listener.addr.port()
    }
}

impl Drop for CodexHook {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

#[cfg(test)]
#[path = "codex_hook_tests.rs"]
mod tests;
