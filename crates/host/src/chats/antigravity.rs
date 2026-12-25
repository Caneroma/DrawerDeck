//! Antigravity: `~/.gemini/antigravity-cli/conversation_summaries.db`, opened
//! read-only, table `conversation_summaries`. Only the columns in
//! `SUMMARY_COLUMNS` are asked for. A chat is told apart by its `conversation_id`,
//! which stays inside the PC.
//!
//! Only the idle status is known. An unknown status counts as working only together
//! with `not_fully_idle`; the "asks you" state is not known and never shown.

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::ChatState;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};

use super::source::{ChatSource, Locations, Seen, is_folder};

pub const PROGRAM: &str = "Antigravity";
const COMMAND: &str = "agy";
const DATA_PARTS: [&str; 2] = [".gemini", "antigravity-cli"];
const DB_PARTS: [&str; 3] = [".gemini", "antigravity-cli", "conversation_summaries.db"];
const IDLE_STATUS: &str = "CASCADE_RUN_STATUS_IDLE";
/// The only columns of the summary table that are ever asked for: the paper's five, and the conversation id.
pub const SUMMARY_COLUMNS: [&str; 6] = [
    "title",
    "status",
    "not_fully_idle",
    "killed",
    "parent_conversation_id",
    "conversation_id",
];
const BUSY_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub title: Option<String>,
    pub status: Option<String>,
    pub not_fully_idle: bool,
    pub killed: bool,
    pub has_parent: bool,
    pub id: Option<String>,
}

pub struct AntigravitySource {
    locations: Locations,
}

impl AntigravitySource {
    pub fn new(locations: Locations) -> Self {
        Self { locations }
    }
}

#[async_trait]
impl ChatSource for AntigravitySource {
    fn program(&self) -> &'static str {
        PROGRAM
    }

    fn installed(&self) -> bool {
        self.locations.find_command(COMMAND).is_some()
            || is_folder(self.locations.under_home(&DATA_PARTS).as_deref())
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        let path: PathBuf = self.locations.under_home(&DB_PARTS)?;
        let summaries = tokio::task::spawn_blocking(move || read_summaries(&path))
            .await
            .ok()??;
        Some(classify_all(&summaries))
    }
}

/// Opens the database read-only and reads the summary columns. None when the file
/// is missing, cannot be opened, or has no such table.
pub fn read_summaries(path: &Path) -> Option<Vec<Summary>> {
    if !path.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).ok()?;
    let _ = connection.busy_timeout(BUSY_TIMEOUT);
    let sql = format!(
        "SELECT {} FROM conversation_summaries",
        SUMMARY_COLUMNS.join(", ")
    );
    let mut statement = connection.prepare(&sql).ok()?;
    let rows = statement
        .query_map([], summary_from_row)
        .ok()?
        .filter_map(Result::ok)
        .collect();
    Some(rows)
}

fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: text(row, 5),
        title: text(row, 0),
        status: text(row, 1),
        not_fully_idle: flag(row, 2),
        killed: flag(row, 3),
        has_parent: !matches!(row.get_ref(4), Ok(ValueRef::Null)),
    })
}

fn text(row: &Row<'_>, index: usize) -> Option<String> {
    match row.get_ref(index) {
        Ok(ValueRef::Text(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}

fn flag(row: &Row<'_>, index: usize) -> bool {
    match row.get_ref(index) {
        Ok(ValueRef::Integer(value)) => value != 0,
        Ok(ValueRef::Real(value)) => value != 0.0,
        Ok(ValueRef::Text(bytes)) => matches!(bytes, b"1" | b"true" | b"TRUE"),
        _ => false,
    }
}

/// One summary as it is shown. A killed chat is stopped. An idle chat is done, or
/// working while it is not fully idle. Any other status is working only together
/// with `not_fully_idle`. Helpers (with a parent) and untitled rows are left out.
pub fn classify(summary: &Summary) -> Option<ChatState> {
    if summary.killed {
        return Some(ChatState::Stopped);
    }
    if summary.status.as_deref() == Some(IDLE_STATUS) {
        return Some(if summary.not_fully_idle {
            ChatState::Working
        } else {
            ChatState::Done
        });
    }
    summary.not_fully_idle.then_some(ChatState::Working)
}

/// The chats of a read. A chat's key is its conversation id, which never leaves the
/// PC: a new title or another order keeps the chat the same. A row without an id is
/// left out.
pub fn classify_all(summaries: &[Summary]) -> Vec<Seen> {
    let mut out = Vec::new();
    for summary in summaries {
        if summary.has_parent {
            continue;
        }
        let Some(title) = summary.title.as_deref().filter(|title| !title.is_empty()) else {
            continue;
        };
        let Some(id) = summary.id.as_deref().filter(|id| !id.is_empty()) else {
            continue;
        };
        out.push(Seen {
            key: id.to_string(),
            title: title.to_string(),
            state: classify(summary),
        });
    }
    out
}

#[cfg(test)]
#[path = "antigravity_tests.rs"]
mod tests;
