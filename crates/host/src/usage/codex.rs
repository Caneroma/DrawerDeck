//! Codex usage: `codex app-server` is asked once for the account's rate limits, over its stdin
//! and stdout (one JSON message per line). The program is ended with its whole process tree when
//! the answer is in, or after `QUESTION_TIMEOUT`.

use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{UsageGroup, UsageWindow, WindowKind, WindowStatus};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines, Take};
use tokio::process::{ChildStdin, ChildStdout};

use super::{ProviderReading, UsageAdapter, UsageFetchError, clamp_percent};
use crate::process_tree::{Tree, unseen};

const QUESTION_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_OUTPUT_BYTES: u64 = 1024 * 1024;
const MISSING_BINARY_MESSAGE: &str = "Codex CLI not found. Install Codex, then check again.";
const SIGN_IN_MESSAGE: &str =
    "Sign in to Codex (run codex and complete sign-in), then check again.";
const SIGN_IN_MARKERS: [&str; 4] = ["login", "log in", "sign in", "not authenticated"];

/// The id this provider gives itself: the AI limits button names it.
pub const PROVIDER_ID: &str = "codex";

type AnswerLines = Lines<BufReader<Take<ChildStdout>>>;

pub struct CodexAdapter {
    program: String,
    args: Vec<String>,
    poll_interval: Duration,
}

impl CodexAdapter {
    pub fn new(command: String, poll_interval: Duration) -> Self {
        Self::with_args(command, vec!["app-server".to_string()], poll_interval)
    }

    pub fn with_args(program: String, args: Vec<String>, poll_interval: Duration) -> Self {
        Self {
            program,
            args,
            poll_interval,
        }
    }
}

#[async_trait]
impl UsageAdapter for CodexAdapter {
    fn provider_id(&self) -> &'static str {
        PROVIDER_ID
    }

    fn display_name(&self) -> &'static str {
        "Codex"
    }

    fn poll_interval(&self) -> Duration {
        self.poll_interval
    }

    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        let mut command = tokio::process::Command::new(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        unseen(&mut command);
        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                UsageFetchError::Unavailable(MISSING_BINARY_MESSAGE.into())
            } else {
                UsageFetchError::Transient("Codex could not be started.".into())
            }
        })?;
        // Dropped at the end of this call: the whole tree ends, answered or not.
        let _tree = Tree::new(child.id());
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(UsageFetchError::Transient(
                "Codex output was unavailable.".into(),
            ));
        };
        let lines = BufReader::new(stdout.take(MAX_OUTPUT_BYTES)).lines();
        let answer = tokio::time::timeout(QUESTION_TIMEOUT, ask(&mut stdin, lines)).await;
        let result = match answer {
            Ok(result) => result?,
            Err(_) => {
                return Err(UsageFetchError::Transient("Codex timed out.".into()));
            }
        };
        parse_response(&result)
    }
}

/// The three messages of the protocol: `initialize`, then `initialized`, then the question.
async fn ask(stdin: &mut ChildStdin, mut lines: AnswerLines) -> Result<Value, UsageFetchError> {
    send(
        stdin,
        &json!({
            "id": 0,
            "method": "initialize",
            "params": {
                "clientInfo": {
                    "name": "drawerdeck",
                    "title": "DrawerDeck",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }
        }),
    )
    .await?;
    await_reply(&mut lines, 0).await?;
    send(stdin, &json!({ "method": "initialized" })).await?;
    send(
        stdin,
        &json!({ "id": 1, "method": "account/rateLimits/read" }),
    )
    .await?;
    await_reply(&mut lines, 1).await
}

async fn send(stdin: &mut ChildStdin, message: &Value) -> Result<(), UsageFetchError> {
    let mut line = message.to_string();
    line.push('\n');
    let written = async {
        stdin.write_all(line.as_bytes()).await?;
        stdin.flush().await
    };
    written
        .await
        .map_err(|_| UsageFetchError::Transient("Codex could not be asked.".into()))
}

/// The result of the reply with this id. Other lines (notifications) are skipped.
async fn await_reply(lines: &mut AnswerLines, id: u64) -> Result<Value, UsageFetchError> {
    loop {
        let line = match lines.next_line().await {
            Ok(Some(line)) => line,
            Ok(None) | Err(_) => {
                return Err(UsageFetchError::Transient(
                    "Codex stopped before reporting usage.".into(),
                ));
            }
        };
        let Ok(value) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if value.get("id").and_then(Value::as_u64) != Some(id) {
            continue;
        }
        if let Some(error) = value.get("error") {
            return Err(classify_error(error));
        }
        return value
            .get("result")
            .cloned()
            .ok_or_else(|| UsageFetchError::Transient("Codex returned an empty answer.".into()));
    }
}

/// The text of an error is only read to choose the message; it is never copied into one.
fn classify_error(error: &Value) -> UsageFetchError {
    let text = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if SIGN_IN_MARKERS.iter().any(|marker| text.contains(marker)) {
        UsageFetchError::AuthRequired(SIGN_IN_MESSAGE.into())
    } else {
        UsageFetchError::Transient("Codex could not read usage.".into())
    }
}

/// `result` of `account/rateLimits/read`: `rateLimits.primary` and `.secondary`, either may be null.
fn parse_response(result: &Value) -> Result<ProviderReading, UsageFetchError> {
    let limits = result.get("rateLimits");
    let windows: Vec<UsageWindow> = ["primary", "secondary"]
        .into_iter()
        .filter_map(|key| parse_window(key, limits.and_then(|value| value.get(key))))
        .collect();
    if windows.is_empty() {
        return Err(UsageFetchError::Transient(
            "Codex returned no usage windows.".into(),
        ));
    }
    Ok(ProviderReading {
        plan: String::new(),
        groups: vec![UsageGroup {
            id: PROVIDER_ID.to_string(),
            label: "Codex".to_string(),
            windows,
        }],
    })
}

fn parse_window(id: &str, value: Option<&Value>) -> Option<UsageWindow> {
    let object = value?.as_object()?;
    let used = object.get("usedPercent")?.as_f64()?;
    if used.is_nan() {
        return None;
    }
    let used_percent = clamp_percent(used);
    let minutes = object.get("windowDurationMins").and_then(Value::as_u64);
    let (kind, label) = window_kind_and_label(minutes);
    let resets_at_ms = object
        .get("resetsAt")
        .and_then(Value::as_u64)
        .map(|seconds| seconds.saturating_mul(1000))
        .unwrap_or(0);
    let status = if used_percent >= 100.0 {
        WindowStatus::LimitReached
    } else {
        WindowStatus::Ok
    };
    Some(UsageWindow {
        id: id.to_string(),
        label,
        kind: kind as i32,
        used_percent,
        resets_at_ms,
        status: status as i32,
    })
}

/// Windows by their length: 300 minutes is the five hours, 10080 the week, others in hours or days.
fn window_kind_and_label(minutes: Option<u64>) -> (WindowKind, String) {
    match minutes {
        Some(300) => (WindowKind::FiveHour, "5 hours".to_string()),
        Some(10080) => (WindowKind::Weekly, "This week".to_string()),
        Some(total) if total % 1440 == 0 => (WindowKind::Other, plural(total / 1440, "day")),
        Some(total) if total % 60 == 0 => (WindowKind::Other, plural(total / 60, "hour")),
        Some(total) => (WindowKind::Other, plural(total, "minute")),
        None => (WindowKind::Other, "Limit".to_string()),
    }
}

fn plural(count: u64, unit: &str) -> String {
    if count == 1 {
        format!("1 {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
