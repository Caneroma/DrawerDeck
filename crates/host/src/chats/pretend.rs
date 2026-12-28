//! The chats of a `--dev` host: pretended programs that never touch this PC. Each
//! one gives its chats read by read; the last read repeats once the list ends.

use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use deck_protocol::ChatState;

use super::source::{ChatSource, Seen};

struct PretendSource {
    program: &'static str,
    /// The reads in order; the last one is given again after the list ends.
    reads: Vec<Vec<Seen>>,
    round: Mutex<usize>,
}

#[async_trait]
impl ChatSource for PretendSource {
    fn program(&self) -> &'static str {
        self.program
    }

    fn installed(&self) -> bool {
        true
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        let mut round = self.round.lock().unwrap_or_else(PoisonError::into_inner);
        let index = (*round).min(self.reads.len().saturating_sub(1));
        *round += 1;
        self.reads.get(index).cloned()
    }

    fn reads_this_pc(&self) -> bool {
        false
    }
}

fn chat(key: &str, title: &str, state: Option<ChatState>) -> Seen {
    Seen {
        key: key.to_string(),
        title: title.to_string(),
        state,
    }
}

/// Claude Code works on one chat and asks about another; OpenCode works, then is done.
pub fn pretend_sources() -> Vec<Arc<dyn ChatSource>> {
    let claude = vec![vec![
        chat(
            "pretend-claude-photos",
            "Tidy the photo folder",
            Some(ChatState::Working),
        ),
        chat(
            "pretend-claude-trip",
            "Plan the trip",
            Some(ChatState::NeedsYou),
        ),
    ]];
    let mut opencode = vec![
        vec![chat(
            "pretend-opencode-login",
            "Fix the login page",
            Some(ChatState::Working)
        )];
        3
    ];
    opencode.push(vec![chat(
        "pretend-opencode-login",
        "Fix the login page",
        Some(ChatState::Done),
    )]);
    let codex = vec![vec![
        chat(
            "pretend-codex-config",
            "Rename the config keys",
            Some(ChatState::Working),
        ),
        chat(
            "pretend-codex-notes",
            "Write the setup notes",
            Some(ChatState::NeedsYou),
        ),
    ]];
    vec![
        Arc::new(PretendSource {
            program: "Claude Code",
            reads: claude,
            round: Mutex::new(0),
        }),
        Arc::new(PretendSource {
            program: "Codex",
            reads: codex,
            round: Mutex::new(0),
        }),
        Arc::new(PretendSource {
            program: "OpenCode",
            reads: opencode,
            round: Mutex::new(0),
        }),
    ]
}

#[cfg(test)]
#[path = "pretend_tests.rs"]
mod tests;
