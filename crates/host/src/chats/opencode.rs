//! OpenCode: its database, opened read-only, table `session_v2`. The path is the one
//! usage finds (`OPENCODE_DB`, then `XDG_DATA_HOME`, then `~/.local/share`). Only the
//! columns in `SESSION_COLUMNS` are asked for, and only the 200 latest chats that
//! have no parent and are not archived: a chat with a parent is a helper.
//!
//! "Asks you" comes from `opencode api permission.request.list`, and only while a
//! chat works. `opencode service status` is asked at most once a minute, and the
//! list at most every 4 seconds, because each call starts a whole program. The
//! service is never started, and its password file is never read.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::ChatState;
use rusqlite::{Connection, OpenFlags, Row};
use serde_json::Value;
use tokio::time::Instant;

use super::run::run_capped;
use super::source::{ChatSource, Locations, Seen, is_folder};
use crate::usage::opencode::database_path;

pub const PROGRAM: &str = "OpenCode";
const COMMAND: &str = "opencode";
/// The only columns of the session table that are ever selected. The WHERE clause
/// also names `parent_id` and `time_archived`, and `time_busy`/`time_idle` for the order.
pub const SESSION_COLUMNS: [&str; 5] = ["id", "title", "time_busy", "time_idle", "idle_outcome"];
/// The most chats read in one read: the latest by busy or idle time.
pub const SESSION_LIMIT: usize = 200;
const BUSY_TIMEOUT: Duration = Duration::from_millis(250);
/// How often `opencode service status` is asked.
const STATUS_EVERY: Duration = Duration::from_secs(60);
/// How often `opencode api permission.request.list` is asked while a chat works.
const ASKS_EVERY: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub busy: Option<i64>,
    pub idle: Option<i64>,
    pub outcome: Option<String>,
}

/// The last answers of the two commands, and when they were asked.
#[derive(Default)]
struct Checks {
    /// When the service was last asked, and whether it runs.
    status: Option<(Instant, bool)>,
    /// When the permission list was last asked, and the session ids it named.
    asks: Option<(Instant, HashSet<String>)>,
}

pub struct OpenCodeSource {
    locations: Locations,
    checks: Mutex<Checks>,
}

impl OpenCodeSource {
    pub fn new(locations: Locations) -> Self {
        Self {
            locations,
            checks: Mutex::new(Checks::default()),
        }
    }

    fn database(&self) -> Option<PathBuf> {
        database_path(
            self.locations.opencode_db.as_deref(),
            self.locations.xdg_data_home.as_deref(),
            self.locations.home.as_deref(),
        )
    }

    /// The ids of the chats that wait for an answer. The service is asked at most once
    /// a minute, and only the list of permission requests is asked for at most every
    /// 4 seconds. Nothing is asked unless the service runs.
    async fn asks(&self, command: &Path) -> HashSet<String> {
        let now = Instant::now();
        let (status_due, running_before, asks_due) = {
            let checks = lock(&self.checks);
            (
                is_due(checks.status.map(|(at, _)| at), now, STATUS_EVERY),
                checks.status.is_some_and(|(_, running)| running),
                is_due(checks.asks.as_ref().map(|(at, _)| *at), now, ASKS_EVERY),
            )
        };
        let running = if status_due {
            let output = run_capped(command, &["service", "status"]).await;
            let running = output.is_some_and(|bytes| prints_address(&bytes));
            lock(&self.checks).status = Some((Instant::now(), running));
            running
        } else {
            running_before
        };
        if !running {
            return HashSet::new();
        }
        if !asks_due {
            return lock(&self.checks)
                .asks
                .as_ref()
                .map(|(_, ids)| ids.clone())
                .unwrap_or_default();
        }
        let ids = run_capped(command, &["api", "permission.request.list"])
            .await
            .map(|bytes| parse_asks(&bytes))
            .unwrap_or_default();
        lock(&self.checks).asks = Some((Instant::now(), ids.clone()));
        ids
    }
}

/// Whether a check that was last made at `last` is due at `now`.
pub fn is_due(last: Option<Instant>, now: Instant, every: Duration) -> bool {
    match last {
        None => true,
        Some(last) => now.saturating_duration_since(last) >= every,
    }
}

#[async_trait]
impl ChatSource for OpenCodeSource {
    fn program(&self) -> &'static str {
        PROGRAM
    }

    fn installed(&self) -> bool {
        self.locations.find_command(COMMAND).is_some()
            || is_folder(self.database().as_deref().and_then(Path::parent))
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        let path = self.database()?;
        let sessions = tokio::task::spawn_blocking(move || read_sessions(&path))
            .await
            .ok()??;
        let mut seen: Vec<Seen> = sessions.iter().filter_map(classify).collect();
        let any_working = seen
            .iter()
            .any(|chat| chat.state == Some(ChatState::Working));
        if let Some(command) = self.locations.find_command(COMMAND).filter(|_| any_working) {
            let asks = self.asks(&command).await;
            for chat in &mut seen {
                if chat.state == Some(ChatState::Working) && asks.contains(&chat.key) {
                    chat.state = Some(ChatState::NeedsYou);
                }
            }
        }
        Some(seen)
    }
}

/// The query: the named columns of the latest chats without a parent and not archived.
pub fn session_query() -> String {
    format!(
        "SELECT {} FROM session_v2 WHERE parent_id IS NULL AND time_archived IS NULL \
         ORDER BY max(coalesce(time_busy, 0), coalesce(time_idle, 0)) DESC LIMIT {}",
        SESSION_COLUMNS.join(", "),
        SESSION_LIMIT
    )
}

/// Opens the database read-only and reads the session rows. None when the file is
/// missing, cannot be opened, or has no such table.
pub fn read_sessions(path: &Path) -> Option<Vec<Session>> {
    if !path.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).ok()?;
    let _ = connection.busy_timeout(BUSY_TIMEOUT);
    let mut statement = connection.prepare(&session_query()).ok()?;
    let rows = statement
        .query_map([], session_from_row)
        .ok()?
        .filter_map(Result::ok)
        .collect();
    Some(rows)
}

fn session_from_row(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: text(row, 0).unwrap_or_default(),
        title: text(row, 1).unwrap_or_default(),
        busy: number(row, 2),
        idle: number(row, 3),
        outcome: text(row, 4),
    })
}

fn text(row: &Row<'_>, index: usize) -> Option<String> {
    use rusqlite::types::ValueRef;
    match row.get_ref(index) {
        Ok(ValueRef::Text(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    }
}

fn number(row: &Row<'_>, index: usize) -> Option<i64> {
    use rusqlite::types::ValueRef;
    match row.get_ref(index) {
        Ok(ValueRef::Integer(value)) => Some(value),
        Ok(ValueRef::Real(value)) if value.is_finite() => Some(value as i64),
        _ => None,
    }
}

/// One session as it is shown: working while its busy time is later than its idle
/// time; otherwise over with the outcome it ended with. None when neither.
pub fn classify(session: &Session) -> Option<Seen> {
    if session.id.is_empty() || session.title.is_empty() {
        return None;
    }
    let working = session
        .busy
        .is_some_and(|busy| session.idle.is_none_or(|idle| busy > idle));
    let state = if working {
        Some(ChatState::Working)
    } else {
        match session.outcome.as_deref() {
            Some("succeeded") => Some(ChatState::Done),
            Some("failed") => Some(ChatState::Failed),
            Some("interrupted") => Some(ChatState::Stopped),
            _ => None,
        }
    };
    Some(Seen {
        key: session.id.clone(),
        title: session.title.clone(),
        state,
    })
}

/// Whether `opencode service status` printed an address: the service runs.
pub fn prints_address(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).contains("://")
}

/// The session ids of a permission list. Only `sessionID` is kept; anything else
/// in the answer is dropped.
pub fn parse_asks(bytes: &[u8]) -> HashSet<String> {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return HashSet::new();
    };
    let Some(items) = value.as_array() else {
        return HashSet::new();
    };
    items
        .iter()
        .filter_map(|item| item.get("sessionID").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
