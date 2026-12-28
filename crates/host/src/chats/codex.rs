//! Codex: its chats come from the hook's events, not from a read of Codex's files. The hook
//! hands over only the session's id, the event's name and the folder; the prompt, the last
//! message and the transcript path are not among the fields that are read (see `HookEvent`).
//! The book is empty and not shown while the hook is not running.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use async_trait::async_trait;
use deck_protocol::ChatState;
use serde::Deserialize;

use super::source::{ChatSource, Locations, Seen};

pub const PROGRAM: &str = "Codex";
const COMMAND: &str = "codex";
const DATA_PARTS: [&str; 1] = [".codex"];
/// The most chats kept at once; the oldest by key goes first.
const MAX_CHATS: usize = 200;
/// The title of a chat whose folder is not known.
const NO_FOLDER_TITLE: &str = "Codex";

/// The fields of a hook event that are read. Serde drops every other field, so the prompt,
/// the last message and the transcript path never get into memory.
#[derive(Debug, Deserialize)]
pub struct HookEvent {
    pub hook_event_name: String,
    pub session_id: String,
    #[serde(default)]
    pub cwd: Option<String>,
}

#[derive(Debug, Clone)]
struct Chat {
    title: String,
    state: Option<ChatState>,
}

#[derive(Default)]
struct Inner {
    running: bool,
    heard: bool,
    chats: BTreeMap<String, Chat>,
}

/// The chats the hook has reported. Shared by the hook's listener and the chats source.
#[derive(Default)]
pub struct CodexBook {
    inner: Mutex<Inner>,
}

impl CodexBook {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// The hook is running from now: the chats start empty.
    pub fn started(&self) {
        let mut inner = self.lock();
        *inner = Inner {
            running: true,
            ..Inner::default()
        };
    }

    /// The hook has stopped: nothing is kept or shown.
    pub fn stopped(&self) {
        *self.lock() = Inner::default();
    }

    /// Whether any event has come since the hook started.
    pub fn heard(&self) -> bool {
        self.lock().heard
    }

    /// Takes one event into the chats. Unknown events change nothing.
    pub fn record(&self, event: &HookEvent) {
        let mut inner = self.lock();
        if !inner.running {
            return;
        }
        inner.heard = true;
        let key = event.session_id.as_str();
        let state = match event.hook_event_name.as_str() {
            "SessionStart" => None,
            "UserPromptSubmit" => Some(ChatState::Working),
            "PermissionRequest" => Some(ChatState::NeedsYou),
            // A tool that ran (allowed at the PC or from a device) means the turn goes on.
            "PostToolUse" => Some(ChatState::Working),
            "Stop" => Some(ChatState::Done),
            "Interrupt" => Some(ChatState::Stopped),
            "SessionEnd" => {
                inner.chats.remove(key);
                return;
            }
            _ => return,
        };
        if key.is_empty() || key.len() > 256 {
            return;
        }
        let title = event
            .cwd
            .as_deref()
            .and_then(folder_name)
            .unwrap_or_else(|| NO_FOLDER_TITLE.to_string());
        inner.chats.insert(key.to_string(), Chat { title, state });
        while inner.chats.len() > MAX_CHATS {
            let Some(first) = inner.chats.keys().next().cloned() else {
                break;
            };
            inner.chats.remove(&first);
        }
    }

    /// An answer that was taken for the chat of this event: the chat works again.
    pub fn answered(&self, event: &HookEvent) {
        self.record(&HookEvent {
            hook_event_name: "PostToolUse".to_string(),
            session_id: event.session_id.clone(),
            cwd: event.cwd.clone(),
        });
    }

    /// The chats now, or None while the hook is not running.
    pub fn snapshot(&self) -> Option<Vec<Seen>> {
        let inner = self.lock();
        inner.running.then(|| {
            inner
                .chats
                .iter()
                .map(|(key, chat)| Seen {
                    key: key.clone(),
                    title: chat.title.clone(),
                    state: chat.state,
                })
                .collect()
        })
    }
}

/// The name of the last folder of a path: the title of a chat.
fn folder_name(cwd: &str) -> Option<String> {
    Path::new(cwd)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

pub struct CodexSource {
    locations: Locations,
    book: Arc<CodexBook>,
}

impl CodexSource {
    pub fn new(locations: Locations, book: Arc<CodexBook>) -> Self {
        Self { locations, book }
    }
}

#[async_trait]
impl ChatSource for CodexSource {
    fn program(&self) -> &'static str {
        PROGRAM
    }

    fn installed(&self) -> bool {
        self.locations.find_command(COMMAND).is_some()
            || self
                .locations
                .under_home(&DATA_PARTS)
                .is_some_and(|folder| folder.is_dir())
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        self.book.snapshot()
    }
}

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;
