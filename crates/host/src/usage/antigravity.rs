use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{UsageGroup, UsageWindow, WindowKind, WindowStatus};
use serde_json::Value;
use tokio::io::AsyncReadExt;

use super::{ProviderReading, UsageAdapter, UsageFetchError, clamp_percent, parse_rfc3339_ms};

const CHILD_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const MISSING_BINARY_MESSAGE: &str =
    "Antigravity CLI (agy) not found. Install Antigravity CLI 1.5.22+.";

pub struct AntigravityAdapter {
    program: String,
    args: Vec<String>,
    poll_interval: Duration,
}

impl AntigravityAdapter {
    pub fn new(command: String, poll_interval: Duration) -> Self {
        Self::with_args(
            command,
            vec!["usage".to_string(), "--json".to_string()],
            poll_interval,
        )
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
impl UsageAdapter for AntigravityAdapter {
    fn provider_id(&self) -> &'static str {
        "antigravity"
    }

    fn display_name(&self) -> &'static str {
        "Antigravity"
    }

    fn poll_interval(&self) -> Duration {
        self.poll_interval
    }

    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        let mut command = tokio::process::Command::new(&self.program);
        command
            .args(&self.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                UsageFetchError::Unavailable(MISSING_BINARY_MESSAGE.into())
            } else {
                UsageFetchError::Transient("Antigravity CLI could not be started.".into())
            }
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            UsageFetchError::Transient("Antigravity CLI output was unavailable.".into())
        })?;

        let output = tokio::time::timeout(CHILD_TIMEOUT, async {
            let mut limited = stdout.take((MAX_OUTPUT_BYTES + 1) as u64);
            let mut buffer = Vec::new();
            if limited.read_to_end(&mut buffer).await.is_err() {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(UsageFetchError::Transient(
                    "Antigravity CLI output could not be read.".into(),
                ));
            }
            if buffer.len() > MAX_OUTPUT_BYTES {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Err(UsageFetchError::Transient(
                    "Antigravity CLI output was too large.".into(),
                ));
            }
            let status = match child.wait().await {
                Ok(status) => status,
                Err(_) => {
                    return Err(UsageFetchError::Transient(
                        "Antigravity CLI failed to run.".into(),
                    ));
                }
            };
            if !status.success() {
                return Err(UsageFetchError::Transient(
                    "Antigravity CLI exited with an error.".into(),
                ));
            }
            Ok(buffer)
        })
        .await;

        let buffer = match output {
            Ok(result) => result?,
            Err(_) => {
                return Err(UsageFetchError::Transient(
                    "Antigravity CLI timed out.".into(),
                ));
            }
        };
        parse_response(&buffer)
    }
}

fn parse_response(bytes: &[u8]) -> Result<ProviderReading, UsageFetchError> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|_| UsageFetchError::Transient("Antigravity CLI returned invalid JSON.".into()))?;
    let object = value.as_object().ok_or_else(|| {
        UsageFetchError::Transient("Antigravity CLI returned invalid JSON.".into())
    })?;
    if object.get("status").and_then(Value::as_str) != Some("SUCCESS") {
        return Err(UsageFetchError::Transient(
            "Antigravity CLI reported an unsuccessful usage query.".into(),
        ));
    }
    let command = object
        .get("command")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            UsageFetchError::Transient("Antigravity CLI response was malformed.".into())
        })?;
    if command.get("name").and_then(Value::as_str) != Some("usage") {
        return Err(UsageFetchError::Transient(
            "Antigravity CLI response was not a usage payload.".into(),
        ));
    }
    let data = command
        .get("data")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            UsageFetchError::Transient("Antigravity CLI response was malformed.".into())
        })?;
    let plan = data
        .get("plan")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|plan| !plan.is_empty())
        .unwrap_or("")
        .to_string();
    let groups = data
        .get("groups")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            UsageFetchError::Transient("Antigravity CLI returned no usage groups.".into())
        })?;

    let mut usage_groups = Vec::new();
    for (group_index, group_value) in groups.iter().enumerate() {
        let Some(group) = group_value.as_object() else {
            continue;
        };
        let Some(buckets) = group.get("buckets").and_then(Value::as_array) else {
            continue;
        };
        let name = group
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string);
        let raw_id = group
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        let id = raw_id
            .clone()
            .or_else(|| name.as_deref().map(slugify))
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| format!("group-{group_index}"));
        let label = name
            .or(raw_id)
            .unwrap_or_else(|| format!("Group {}", group_index + 1));

        let mut windows = Vec::new();
        for (bucket_index, bucket_value) in buckets.iter().enumerate() {
            let Some(bucket) = bucket_value.as_object() else {
                continue;
            };
            if bucket.get("disabled").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let Some(remaining) = bucket.get("remaining_fraction").and_then(Value::as_f64) else {
                continue;
            };
            if remaining.is_nan() {
                continue;
            }
            let remaining = remaining.clamp(0.0, 1.0);
            let used_percent = clamp_percent((1.0 - remaining) * 100.0);
            let window_text = bucket.get("window").and_then(Value::as_str).unwrap_or("");
            let (kind, label) = match window_text {
                "5h" => (WindowKind::FiveHour, "5-hour"),
                "weekly" => (WindowKind::Weekly, "Weekly"),
                other => (WindowKind::Other, other),
            };
            let window_id = bucket
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    if window_text.is_empty() {
                        format!("window-{bucket_index}")
                    } else {
                        window_text.to_string()
                    }
                });
            let status = if remaining <= 0.0 {
                WindowStatus::LimitReached
            } else {
                WindowStatus::Ok
            };
            let resets_at_ms = bucket
                .get("reset_time")
                .and_then(Value::as_str)
                .map(parse_rfc3339_ms)
                .unwrap_or(0);
            windows.push(UsageWindow {
                id: window_id,
                label: label.to_string(),
                kind: kind as i32,
                used_percent,
                resets_at_ms,
                status: status as i32,
            });
        }
        if !windows.is_empty() {
            usage_groups.push(UsageGroup { id, label, windows });
        }
    }

    if usage_groups.is_empty() {
        return Err(UsageFetchError::Transient(
            "Antigravity CLI returned no usage windows.".into(),
        ));
    }
    Ok(ProviderReading {
        plan,
        groups: usage_groups,
    })
}

fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut previous_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            previous_dash = false;
        } else if !out.is_empty() && !previous_dash {
            out.push('-');
            previous_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}
