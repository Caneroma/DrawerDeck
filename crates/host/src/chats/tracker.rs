//! What the chats show between two reads: which chat is shown, in which state and
//! since when. A state that is not working or asking shows only after it has held
//! for `FLICKER`, so a short idle between two turns is not "done". A chat that ends
//! stays `ENDED_FOR`. A chat that is already over when it is first seen is not shown
//! until it works again. Ids are counted up for each chat seen; the program's own
//! ids are kept only as keys in here.

use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::time::Instant;

use deck_protocol::ChatState;

use super::source::Seen;
use super::title::clean_title;

/// How long a state that is not working or asking must hold before it shows.
pub const FLICKER: Duration = Duration::from_secs(2);
/// How long a chat that has ended stays in the list.
pub const ENDED_FOR: Duration = Duration::from_secs(600);
/// How long a program's chats stay as they were while its reads fail.
pub const KEPT_WHILE_FAILING: Duration = Duration::from_secs(10);
/// The most chats that leave the PC in one list, the most urgent first.
pub const MAX_SHOWN: usize = 30;

/// One chat in the list as the devices get it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatView {
    pub id: u64,
    pub program: &'static str,
    pub title: String,
    pub state: ChatState,
    pub since_ms: u64,
}

struct Entry {
    id: u64,
    title: String,
    /// The state the program showed at the last read.
    raw: Option<ChatState>,
    raw_since: Instant,
    /// The state the list shows now.
    shown: Option<ChatState>,
    shown_since_ms: u64,
    /// When the shown state became over (done, stopped or failed).
    ended_at: Option<Instant>,
    /// Over when first seen, or ended and expired: not shown until it works again.
    ignored: bool,
}

impl Entry {
    fn new(id: u64, now: Instant, unix_ms: u64) -> Self {
        Self {
            id,
            title: String::new(),
            raw: None,
            raw_since: now,
            shown: None,
            shown_since_ms: unix_ms,
            ended_at: None,
            ignored: false,
        }
    }
}

#[derive(Default)]
pub struct Tracker {
    next_id: u64,
    entries: HashMap<(&'static str, String), Entry>,
    /// When the reads of each program started to fail, until one works again.
    failing: HashMap<&'static str, Instant>,
    /// Programs not read since a pause: their chats are not shown until they are.
    unread: HashSet<&'static str>,
}

fn is_live(state: ChatState) -> bool {
    matches!(state, ChatState::Working | ChatState::NeedsYou)
}

fn is_over(state: ChatState) -> bool {
    matches!(
        state,
        ChatState::Done | ChatState::Stopped | ChatState::Failed
    )
}

/// The order of the list: asks you, failed, working, done, stopped.
fn rank(state: ChatState) -> u8 {
    match state {
        ChatState::NeedsYou => 0,
        ChatState::Failed => 1,
        ChatState::Working => 2,
        ChatState::Done => 3,
        ChatState::Stopped => 4,
        ChatState::Unspecified => 5,
    }
}

impl Tracker {
    /// Takes one successful read of `program`: its chats in `seen`. A chat that is
    /// not in `seen` is gone, unless it has ended and is still in its time.
    pub fn apply(&mut self, program: &'static str, seen: &[Seen], now: Instant, unix_ms: u64) {
        self.failing.remove(program);
        let after_pause = self.unread.remove(program);
        let mut keys: HashSet<&str> = HashSet::new();
        for chat in seen {
            let Some(title) = clean_title(&chat.title) else {
                continue;
            };
            if !keys.insert(chat.key.as_str()) {
                continue;
            }
            if after_pause {
                self.forget_live(program, &chat.key, chat.state);
            }
            self.update(program, &chat.key, title, chat.state, now, unix_ms);
        }
        self.entries.retain(|(name, key), entry| {
            *name != program || keys.contains(key.as_str()) || entry.shown.is_some_and(is_over)
        });
    }

    /// A chat that was working or asking before a pause and is not any more: that
    /// old state is not shown while the new one settles.
    fn forget_live(&mut self, program: &'static str, key: &str, raw: Option<ChatState>) {
        if raw.is_some_and(is_live) {
            return;
        }
        if let Some(entry) = self.entries.get_mut(&(program, key.to_string()))
            && entry.shown.is_some_and(is_live)
        {
            entry.shown = None;
        }
    }

    /// Nobody has looked for a while. What is known of each program may be old, so
    /// its chats are not shown until it is read again, and reads that failed back
    /// then no longer count. The chats keep their ids and times.
    pub fn paused(&mut self) {
        self.failing.clear();
        self.unread = self.entries.keys().map(|(program, _)| *program).collect();
    }

    fn update(
        &mut self,
        program: &'static str,
        key: &str,
        title: String,
        raw: Option<ChatState>,
        now: Instant,
        unix_ms: u64,
    ) {
        let fresh = self.next_id + 1;
        let map_key = (program, key.to_string());
        let (entry, is_new) = match self.entries.entry(map_key) {
            std::collections::hash_map::Entry::Occupied(found) => (found.into_mut(), false),
            std::collections::hash_map::Entry::Vacant(slot) => {
                self.next_id = fresh;
                (slot.insert(Entry::new(fresh, now, unix_ms)), true)
            }
        };
        entry.title = title;
        if entry.raw != raw {
            entry.raw = raw;
            entry.raw_since = now;
        }
        if is_new && raw.is_some_and(is_over) {
            entry.ignored = true;
        }
        if raw.is_some_and(is_live) {
            entry.ignored = false;
        }
        let settled = now.saturating_duration_since(entry.raw_since) >= FLICKER;
        let target = if let Some(state) = raw.filter(|state| is_live(*state)) {
            Some(state)
        } else if entry.shown.is_some_and(is_over) {
            // An ended chat keeps its state until it expires.
            entry.shown
        } else if !settled {
            entry.shown
        } else {
            match raw {
                Some(state) if is_over(state) && !entry.ignored => Some(state),
                _ => None,
            }
        };
        if target != entry.shown {
            entry.shown = target;
            entry.shown_since_ms = unix_ms;
        }
        if target.is_some_and(is_over) {
            entry.ended_at.get_or_insert(now);
        } else {
            entry.ended_at = None;
        }
    }

    /// A read of `program` failed at `now`. Its chats stay as they were for
    /// `KEPT_WHILE_FAILING` from the first failure; after that its live chats leave.
    pub fn failed(&mut self, program: &'static str, now: Instant, unix_ms: u64) {
        let since = *self.failing.entry(program).or_insert(now);
        if now.saturating_duration_since(since) >= KEPT_WHILE_FAILING {
            self.apply(program, &[], now, unix_ms);
        }
    }

    /// A program is off: every chat of it leaves the list, ended ones too, and nothing of it
    /// is kept for when it is on again.
    pub fn forget(&mut self, program: &'static str) {
        self.failing.remove(program);
        self.unread.remove(program);
        self.entries.retain(|(name, _), _| *name != program);
    }

    /// Ends the chats that have been over for `ENDED_FOR`: they leave the list, and
    /// stay ignored until they work again.
    pub fn expire(&mut self, now: Instant) {
        for entry in self.entries.values_mut() {
            let Some(ended) = entry.ended_at else {
                continue;
            };
            if now.saturating_duration_since(ended) >= ENDED_FOR {
                entry.shown = None;
                entry.ended_at = None;
                entry.ignored = true;
            }
        }
    }

    /// The title of the chat that `program` calls `key` (its own id for the chat, such as a
    /// session id). For the asks only: the id itself never leaves the PC.
    pub fn title_of(&self, program: &'static str, key: &str) -> Option<String> {
        self.entries
            .get(&(program, key.to_string()))
            .map(|entry| entry.title.clone())
    }

    /// The chats to show, in order: asks you, failed, working, done, stopped; within
    /// each, the newest first.
    pub fn views(&self) -> Vec<ChatView> {
        // The most urgent ones only: at most `MAX_SHOWN` leave the PC.
        let mut views: Vec<ChatView> = self
            .entries
            .iter()
            .filter(|((program, _), _)| !self.unread.contains(program))
            .filter_map(|((program, _), entry)| {
                entry.shown.map(|state| ChatView {
                    id: entry.id,
                    program,
                    title: entry.title.clone(),
                    state,
                    since_ms: entry.shown_since_ms,
                })
            })
            .collect();
        views.sort_by(|a, b| {
            rank(a.state)
                .cmp(&rank(b.state))
                .then(b.since_ms.cmp(&a.since_ms))
                .then(b.id.cmp(&a.id))
        });
        views.truncate(MAX_SHOWN);
        views
    }
}

#[cfg(test)]
#[path = "tracker_tests.rs"]
mod tests;
