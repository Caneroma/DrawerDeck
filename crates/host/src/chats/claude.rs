//! Claude Code: `claude agents --json` (documented; a list of sessions). Only the
//! session id, the name and the state are kept. The files under `~/.claude` are
//! never opened.

use async_trait::async_trait;
use deck_protocol::ChatState;
use serde_json::Value;

use super::run::run_capped;
use super::source::{ChatSource, Locations, Seen};

pub const PROGRAM: &str = "Claude Code";
const COMMAND: &str = "claude";

pub struct ClaudeSource {
    locations: Locations,
}

impl ClaudeSource {
    pub fn new(locations: Locations) -> Self {
        Self { locations }
    }
}

#[async_trait]
impl ChatSource for ClaudeSource {
    fn program(&self) -> &'static str {
        PROGRAM
    }

    fn installed(&self) -> bool {
        self.locations.find_command(COMMAND).is_some()
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        let command = self.locations.find_command(COMMAND)?;
        let bytes = run_capped(&command, &["agents", "--json"]).await?;
        parse_agents(&bytes)
    }
}

/// The sessions of `claude agents --json`. None when the answer is not a list.
/// A session without an id or a name is left out.
pub fn parse_agents(bytes: &[u8]) -> Option<Vec<Seen>> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    let items = value.as_array()?;
    Some(items.iter().filter_map(seen_from).collect())
}

fn seen_from(item: &Value) -> Option<Seen> {
    let object = item.as_object()?;
    let key = object.get("sessionId")?.as_str()?;
    let title = object.get("name")?.as_str()?;
    if key.is_empty() {
        return None;
    }
    // Background sessions carry their own state; interactive ones only a status, and
    // an interactive chat that is idle has finished its turn: it is done.
    let state = match object.get("state").and_then(Value::as_str) {
        Some(background) => background_state(background),
        None => match object.get("status").and_then(Value::as_str) {
            Some("busy") => Some(ChatState::Working),
            Some("waiting") => Some(ChatState::NeedsYou),
            Some("idle") => Some(ChatState::Done),
            _ => None,
        },
    };
    Some(Seen {
        key: key.to_string(),
        title: title.to_string(),
        state,
    })
}

fn background_state(state: &str) -> Option<ChatState> {
    match state {
        "working" => Some(ChatState::Working),
        "blocked" => Some(ChatState::NeedsYou),
        "done" => Some(ChatState::Done),
        "failed" => Some(ChatState::Failed),
        "stopped" => Some(ChatState::Stopped),
        _ => None,
    }
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;
