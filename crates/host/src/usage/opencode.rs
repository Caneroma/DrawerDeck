use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{UsageGroup, UsageWindow, WindowKind, WindowStatus};
use reqwest::StatusCode;
use serde_json::Value;

use super::{
    ProviderReading, UsageAdapter, UsageFetchError, clamp_percent, http_client, parse_retry_after,
    parse_rfc3339_ms,
};

pub(crate) const DEFAULT_USAGE_URL: &str = "https://opencode.ai/inference/go/v1/usage";

enum KeySource {
    Env(String),
    Fixed(String),
}

impl KeySource {
    fn missing_message(&self) -> String {
        match self {
            KeySource::Env(name) => {
                format!("OpenCode Go API key is not set. Set {name} on the host.")
            }
            KeySource::Fixed(_) => "OpenCode Go API key is not set. Set the configured OpenCode Go API key on the host.".into(),
        }
    }

    fn rejected_message(&self) -> String {
        match self {
            KeySource::Env(name) => {
                format!("OpenCode Go key was rejected. Update {name} on the host.")
            }
            KeySource::Fixed(_) => "Configured OpenCode Go API key was rejected.".into(),
        }
    }
}

pub struct OpenCodeAdapter {
    key_source: KeySource,
    usage_url: String,
    poll_interval: Duration,
    client: reqwest::Client,
}

impl OpenCodeAdapter {
    pub fn from_env(api_key_env: String, usage_url: String, poll_interval: Duration) -> Self {
        Self {
            key_source: KeySource::Env(api_key_env),
            usage_url,
            poll_interval,
            client: http_client(),
        }
    }

    pub fn with_key(api_key: String, usage_url: String, poll_interval: Duration) -> Self {
        Self {
            key_source: KeySource::Fixed(api_key),
            usage_url,
            poll_interval,
            client: http_client(),
        }
    }

    fn resolve_key(&self) -> Result<String, UsageFetchError> {
        match &self.key_source {
            KeySource::Env(name) => match std::env::var(name) {
                Ok(value) if !value.trim().is_empty() => Ok(value.trim().to_string()),
                _ => Err(UsageFetchError::AuthRequired(
                    self.key_source.missing_message(),
                )),
            },
            KeySource::Fixed(key) => {
                let key = key.trim();
                if key.is_empty() {
                    Err(UsageFetchError::AuthRequired(
                        self.key_source.missing_message(),
                    ))
                } else {
                    Ok(key.to_string())
                }
            }
        }
    }
}

#[async_trait]
impl UsageAdapter for OpenCodeAdapter {
    fn provider_id(&self) -> &'static str {
        "opencode"
    }

    fn display_name(&self) -> &'static str {
        "OpenCode Go"
    }

    fn poll_interval(&self) -> Duration {
        self.poll_interval
    }

    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        let key = self.resolve_key()?;
        let response = self
            .client
            .get(&self.usage_url)
            .bearer_auth(&key)
            .header(reqwest::header::USER_AGENT, "deck-host/0.1")
            .header(reqwest::header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    UsageFetchError::Transient("OpenCode Go usage request timed out.".into())
                } else {
                    UsageFetchError::Transient("OpenCode Go usage request failed.".into())
                }
            })?;

        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            return Err(UsageFetchError::AuthRequired(
                self.key_source.rejected_message(),
            ));
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(UsageFetchError::RateLimited {
                message: "OpenCode Go usage is rate limited. Try again later.".into(),
                retry_after: parse_retry_after(response.headers()),
            });
        }
        if !status.is_success() {
            return Err(UsageFetchError::Transient(format!(
                "OpenCode Go usage request failed with HTTP {}.",
                status.as_u16()
            )));
        }
        let bytes = response.bytes().await.map_err(|_| {
            UsageFetchError::Transient("OpenCode Go usage response could not be read.".into())
        })?;
        parse_response(&bytes)
    }
}

fn parse_response(bytes: &[u8]) -> Result<ProviderReading, UsageFetchError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| {
        UsageFetchError::Transient("OpenCode Go usage response was malformed.".into())
    })?;
    let object = value.as_object().ok_or_else(|| {
        UsageFetchError::Transient("OpenCode Go usage response was malformed.".into())
    })?;
    let usage = object
        .get("usage")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            UsageFetchError::Transient("OpenCode Go usage response was malformed.".into())
        })?;

    let plan = object
        .get("plan")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|plan| !plan.is_empty())
        .unwrap_or("")
        .to_string();
    let top_status = usage
        .get("status")
        .and_then(Value::as_str)
        .or_else(|| object.get("status").and_then(Value::as_str));

    let mut windows = Vec::new();
    for (key, label, kind) in [
        ("rolling", "5-hour", WindowKind::FiveHour),
        ("weekly", "Weekly", WindowKind::Weekly),
        ("monthly", "Monthly", WindowKind::Monthly),
    ] {
        let Some(entry) = usage.get(key).and_then(Value::as_object) else {
            continue;
        };
        let Some(percent) = entry.get("percent").and_then(Value::as_f64) else {
            continue;
        };
        let used_percent = clamp_percent(percent);
        let status_text = entry.get("status").and_then(Value::as_str).or(top_status);
        let status = if matches!(status_text, Some("rate-limited") | Some("rate_limited"))
            || used_percent >= 100.0
        {
            WindowStatus::LimitReached
        } else {
            WindowStatus::Ok
        };
        windows.push(UsageWindow {
            id: key.to_string(),
            label: label.to_string(),
            kind: kind as i32,
            used_percent,
            resets_at_ms: parse_reset_ms(entry),
            status: status as i32,
        });
    }

    if windows.is_empty() {
        return Err(UsageFetchError::Transient(
            "OpenCode Go usage response did not contain usage windows.".into(),
        ));
    }

    Ok(ProviderReading {
        plan,
        groups: vec![UsageGroup {
            id: "opencode".into(),
            label: "OpenCode Go".into(),
            windows,
        }],
    })
}

fn parse_reset_ms(object: &serde_json::Map<String, Value>) -> u64 {
    for key in [
        "resets_at",
        "resetsAt",
        "reset_time",
        "resetTime",
        "reset_at",
        "resetAt",
    ] {
        let Some(value) = object.get(key) else {
            continue;
        };
        if let Some(text) = value.as_str() {
            let parsed = parse_rfc3339_ms(text);
            if parsed != 0 {
                return parsed;
            }
        } else if let Some(number) = value.as_f64()
            && number > 0.0
        {
            let millis = if number >= 1e12 {
                number
            } else {
                number * 1000.0
            };
            return millis.min(u64::MAX as f64) as u64;
        }
    }
    for key in ["resets_at_ms", "resetsAtMs", "reset_time_ms", "resetTimeMs"] {
        if let Some(number) = object.get(key).and_then(Value::as_f64)
            && number > 0.0
        {
            return number.min(u64::MAX as f64) as u64;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_messages_reference_configured_env_or_use_generic_fixed_wording() {
        let env = KeySource::Env("CUSTOM_OPENCODE_KEY".into());
        assert_eq!(
            env.missing_message(),
            "OpenCode Go API key is not set. Set CUSTOM_OPENCODE_KEY on the host."
        );
        assert_eq!(
            env.rejected_message(),
            "OpenCode Go key was rejected. Update CUSTOM_OPENCODE_KEY on the host."
        );

        let fixed = KeySource::Fixed("dummy-key".into());
        assert_eq!(
            fixed.missing_message(),
            "OpenCode Go API key is not set. Set the configured OpenCode Go API key on the host."
        );
        assert_eq!(
            fixed.rejected_message(),
            "Configured OpenCode Go API key was rejected."
        );
        assert!(!fixed.rejected_message().contains("dummy-key"));
    }
}
