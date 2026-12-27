//! OpenCode: its database, opened read-only, table `session_v2`. The path is the one
//! usage finds (`OPENCODE_DB`, then `XDG_DATA_HOME`, then `~/.local/share`). Only the
//! columns in `SESSION_COLUMNS` are asked for, and only the 200 latest chats that
//! have no parent and are not archived: a chat with a parent is a helper.
//!
//! "Asks you" comes from the asks of one folder: `opencode api GET /api/permission/request`
//! and `/api/form`, with `location[directory]` set to the folder. Each ask names its session;
//! a helper's ask is put on the chat without a parent, found through `parent_id` (at most
//! 10 steps). Only the 3 latest folders of the working chats are asked, each folder's two
//! lists side by side, and each folder at most every 4 seconds. `opencode service status`
//! is asked at most once a minute, because each call starts a whole program. The service is
//! never started, and its password file is never read.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::ChatState;
use rusqlite::{Connection, OpenFlags, Row, Statement};
use serde_json::Value;
use tokio::time::Instant;

use super::run::run_capped;
use super::source::{ChatSource, Locations, Seen, is_folder};
use crate::usage::opencode::database_path;

pub const PROGRAM: &str = "OpenCode";
const COMMAND: &str = "opencode";
/// The only columns of the session table that are ever selected. The WHERE clause
/// also names `parent_id` and `time_archived`, and `time_busy`/`time_idle` for the order.
pub const SESSION_COLUMNS: [&str; 7] = [
    "id",
    "title",
    "time_busy",
    "time_idle",
    "idle_outcome",
    "directory",
    "parent_id",
];
/// The most chats read in one read: the latest by busy or idle time.
pub const SESSION_LIMIT: usize = 200;
const BUSY_TIMEOUT: Duration = Duration::from_millis(250);
/// How often `opencode service status` is asked.
const STATUS_EVERY: Duration = Duration::from_secs(60);
/// How often a folder's two lists of asks are asked while its chats work.
const ASKS_EVERY: Duration = Duration::from_secs(4);
/// The most folders of working chats whose asks are asked: the latest first.
pub const ASKED_FOLDERS: usize = 3;
/// How many parents a helper's ask is followed up through.
const PARENT_STEPS: usize = 10;

/// One session row. Its folder is never shown: not in `Debug`, a log or an error.
#[derive(Clone, PartialEq)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub busy: Option<i64>,
    pub idle: Option<i64>,
    pub outcome: Option<String>,
    pub directory: String,
    pub parent: Option<String>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session(<withheld>)")
    }
}

/// The last answers of the commands, and when they were asked.
#[derive(Default)]
struct Checks {
    /// When the service was last asked, and whether it runs.
    status: Option<(Instant, bool)>,
    /// Per folder (its directory, and only the folders of the last read): when its two
    /// lists were last asked, and the session ids that have an ask in it.
    folders: HashMap<String, (Instant, Vec<String>)>,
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

    /// The session ids that have an ask waiting, in the folders of the working chats. The
    /// service is asked at most once a minute, and nothing is asked unless it runs. A folder
    /// whose lists fail has no asks.
    async fn asks(&self, command: &Path, folders: &[String]) -> Vec<String> {
        let now = Instant::now();
        let (status_due, running_before) = {
            let checks = lock(&self.checks);
            (
                is_due(checks.status.map(|(at, _)| at), now, STATUS_EVERY),
                checks.status.is_some_and(|(_, running)| running),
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
        {
            let mut checks = lock(&self.checks);
            checks.folders.retain(|folder, _| folders.contains(folder));
        }
        if !running {
            return Vec::new();
        }
        let due: Vec<String> = {
            let checks = lock(&self.checks);
            folders
                .iter()
                .take(ASKED_FOLDERS)
                .filter(|folder| {
                    is_due(
                        checks.folders.get(*folder).map(|(at, _)| *at),
                        now,
                        ASKS_EVERY,
                    )
                })
                .cloned()
                .collect()
        };
        let fetched = futures_util::future::join_all(due.iter().map(|folder| {
            let command = command.to_path_buf();
            let folder = folder.clone();
            async move {
                let ids = folder_asks(&command, &folder).await;
                (folder, ids)
            }
        }))
        .await;
        let mut checks = lock(&self.checks);
        for (folder, ids) in fetched {
            checks.folders.insert(folder, (Instant::now(), ids));
        }
        folders
            .iter()
            .take(ASKED_FOLDERS)
            .filter_map(|folder| checks.folders.get(folder))
            .flat_map(|(_, ids)| ids.iter().cloned())
            .collect()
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
        let read_path = path.clone();
        let sessions = tokio::task::spawn_blocking(move || read_sessions(&read_path))
            .await
            .ok()??;
        let mut seen: Vec<Seen> = sessions.iter().filter_map(classify).collect();
        let working: Vec<&Session> = sessions
            .iter()
            .filter(|session| state_of(session) == Some(ChatState::Working))
            .collect();
        if let Some(command) = self
            .locations
            .find_command(COMMAND)
            .filter(|_| !working.is_empty())
        {
            let folders = working_folders(&working);
            let asking = self.asks(&command, &folders).await;
            let listed: HashSet<String> = sessions.iter().map(|s| s.id.clone()).collect();
            let chats: HashSet<String> =
                tokio::task::spawn_blocking(move || chats_of_asks(&path, &asking, &listed))
                    .await
                    .unwrap_or_default()
                    .into_values()
                    .collect();
            for chat in &mut seen {
                if chat.state == Some(ChatState::Working) && chats.contains(&chat.key) {
                    chat.state = Some(ChatState::NeedsYou);
                }
            }
        }
        Some(seen)
    }
}

/// The folders of the working chats, each once, the latest first.
pub fn working_folders(working: &[&Session]) -> Vec<String> {
    let mut folders: Vec<String> = Vec::new();
    for session in working {
        if !session.directory.is_empty() && !folders.contains(&session.directory) {
            folders.push(session.directory.clone());
        }
    }
    folders
}

/// The session ids that have an ask waiting in one folder: the permission requests, and the
/// questions among the forms. Each list is asked only with the folder; the two run side by side.
async fn folder_asks(command: &Path, folder: &str) -> Vec<String> {
    let location = format!("location[directory]={}", percent_encode(folder));
    let permission_path = format!("/api/permission/request?{location}");
    let form_path = format!("/api/form?{location}");
    let permission_args = ["api", "GET", permission_path.as_str()];
    let form_args = ["api", "GET", form_path.as_str()];
    let (permissions, forms) = tokio::join!(
        run_capped(command, &permission_args),
        run_capped(command, &form_args),
    );
    let mut ids = permissions
        .map(|bytes| parse_asks(&bytes).into_iter().collect::<Vec<_>>())
        .unwrap_or_default();
    ids.extend(
        forms
            .map(|bytes| parse_form_sessions(&bytes))
            .unwrap_or_default(),
    );
    ids.retain(|id| valid_id(id));
    ids
}

/// The chat without a parent that each ask belongs to, by the ask's session: the session when it
/// is listed, or the first parent that is, followed through `parent_id` (at most `PARENT_STEPS`).
/// An ask whose chat is not found has no entry.
pub fn chats_of_asks(
    path: &Path,
    asking: &[String],
    listed: &HashSet<String>,
) -> HashMap<String, String> {
    let mut chats = HashMap::new();
    if asking.is_empty() {
        return chats;
    }
    let Some(connection) = open_read_only(path) else {
        return chats;
    };
    let Ok(mut parent) = connection.prepare("SELECT parent_id FROM session_v2 WHERE id = ?1")
    else {
        return chats;
    };
    for session in asking.iter().filter(|id| valid_id(id)) {
        if let Some(chat) = chat_of(&mut parent, session, listed) {
            chats.insert(session.clone(), chat);
        }
    }
    chats
}

fn chat_of(parent: &mut Statement<'_>, session: &str, listed: &HashSet<String>) -> Option<String> {
    let mut current = session.to_string();
    for _ in 0..=PARENT_STEPS {
        if listed.contains(&current) {
            return Some(current);
        }
        let next = parent
            .query_row([&current], |row| row.get::<_, Option<String>>(0))
            .ok()??;
        if !valid_id(&next) {
            return None;
        }
        current = next;
    }
    None
}

/// An id as OpenCode makes them: letters, digits, `_` and `-`. Any other id is not used at all.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// Percent-encodes a text for a query value: every byte but letters, digits and `-_.~`.
pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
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

fn open_read_only(path: &Path) -> Option<Connection> {
    if !path.is_file() {
        return None;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(path, flags).ok()?;
    let _ = connection.busy_timeout(BUSY_TIMEOUT);
    Some(connection)
}

/// Opens the database read-only and reads the session rows. None when the file is
/// missing, cannot be opened, or has no such table.
pub fn read_sessions(path: &Path) -> Option<Vec<Session>> {
    let connection = open_read_only(path)?;
    // A version of OpenCode without the folder column still lists its chats; their folder is
    // empty, so no ask is asked for them.
    query_sessions(&connection, &session_query())
        .or_else(|| query_sessions(&connection, &session_query_before_folders()))
}

fn query_sessions(connection: &Connection, sql: &str) -> Option<Vec<Session>> {
    let mut statement = connection.prepare(sql).ok()?;
    let rows = statement
        .query_map([], session_from_row)
        .ok()?
        .filter_map(Result::ok)
        .collect();
    Some(rows)
}

/// The query of the first five columns only: for a table that has no folder column yet.
pub fn session_query_before_folders() -> String {
    format!(
        "SELECT {} FROM session_v2 WHERE parent_id IS NULL AND time_archived IS NULL \
         ORDER BY max(coalesce(time_busy, 0), coalesce(time_idle, 0)) DESC LIMIT {}",
        SESSION_COLUMNS[..5].join(", "),
        SESSION_LIMIT
    )
}

fn session_from_row(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: text(row, 0).unwrap_or_default(),
        title: text(row, 1).unwrap_or_default(),
        busy: number(row, 2),
        idle: number(row, 3),
        outcome: text(row, 4),
        directory: text(row, 5).unwrap_or_default(),
        parent: text(row, 6),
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

/// The state of a session: working while its busy time is later than its idle time;
/// otherwise over with the outcome it ended with. None when neither.
pub fn state_of(session: &Session) -> Option<ChatState> {
    let working = session
        .busy
        .is_some_and(|busy| session.idle.is_none_or(|idle| busy > idle));
    if working {
        return Some(ChatState::Working);
    }
    match session.outcome.as_deref() {
        Some("succeeded") => Some(ChatState::Done),
        Some("failed") => Some(ChatState::Failed),
        Some("interrupted") => Some(ChatState::Stopped),
        _ => None,
    }
}

/// One session as it is shown. None when it has no id or no title.
pub fn classify(session: &Session) -> Option<Seen> {
    if session.id.is_empty() || session.title.is_empty() {
        return None;
    }
    Some(Seen {
        key: session.id.clone(),
        title: session.title.clone(),
        state: state_of(session),
    })
}

/// Whether `opencode service status` printed an address: the service runs.
pub fn prints_address(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).contains("://")
}

/// The items of an answer in either form: a bare list, or `{"data": [...]}`. Anything else has none.
pub fn items(bytes: &[u8]) -> Vec<Value> {
    let Ok(value) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    match value {
        Value::Array(list) => list,
        Value::Object(mut object) => match object.remove("data") {
            Some(Value::Array(list)) => list,
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The session ids of a permission list, in either form. Only `sessionID` is kept; anything
/// else in the answer is dropped.
pub fn parse_asks(bytes: &[u8]) -> HashSet<String> {
    items(bytes)
        .iter()
        .filter_map(|item| item.get("sessionID").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

/// The session ids of the questions among a form list: the forms whose `metadata.kind` is
/// `question`. Anything else in the answer is dropped.
pub fn parse_form_sessions(bytes: &[u8]) -> Vec<String> {
    items(bytes)
        .iter()
        .filter(|form| {
            form.get("metadata")
                .and_then(|metadata| metadata.get("kind"))
                .and_then(Value::as_str)
                == Some("question")
        })
        .filter_map(|form| form.get("sessionID").and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "opencode_tests.rs"]
mod tests;
