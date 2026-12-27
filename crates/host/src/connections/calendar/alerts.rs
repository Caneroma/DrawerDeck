//! The calendar's alerts (`docs/features/connections.md`, part 3): a meeting that starts
//! within the lead time the person chose is "soon", with its title or "Meeting", and its start
//! as `at_ms`, so that each device counts the minutes itself. It does not wait for the person.
//! It is raised once, its name is kept up to date, and it is settled five minutes after its
//! start, or when the meeting is moved or gone. A meeting already on when first seen is not
//! told. Pure: the meetings and the time come in; the changes go out.

use std::collections::BTreeMap;

use crate::alerts::book::Change;

/// The minutes before a meeting that the alert comes, when none is chosen.
pub const DEFAULT_LEAD_MIN: u32 = 10;
/// The minutes that are chosen from.
pub const LEADS_MIN: [u32; 3] = [5, 10, 30];
/// How long after its start a meeting keeps its alert.
pub const AFTER_START_MS: u64 = 5 * 60_000;
const MINUTE_MS: u64 = 60_000;

/// A meeting the reading has, in the form the alerts need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upcoming {
    pub uid: String,
    pub start_ms: u64,
    /// The title as it is cleaned, or "Meeting".
    pub title: String,
}

/// The person's choices for the alerts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub lead_min: u32,
    /// Whether the title is said; off says "Meeting" ("Hide what it is about").
    pub titles: bool,
}

/// The alerts raised by the calendar, by their key, with the name each one shows.
#[derive(Debug, Default)]
pub struct CalendarAlerts {
    shown: BTreeMap<String, String>,
}

impl CalendarAlerts {
    /// Looks at the meetings now: what to raise, rename or settle. `upcoming` holds the
    /// meetings that are not yet over (their start is no more than five minutes ago).
    pub fn look(&mut self, upcoming: &[Upcoming], now_ms: u64, settings: Settings) -> Vec<Change> {
        let lead = u64::from(settings.lead_min) * MINUTE_MS;
        let mut live: BTreeMap<String, (String, u64)> = BTreeMap::new();
        for meeting in upcoming {
            if now_ms >= meeting.start_ms.saturating_add(AFTER_START_MS) {
                continue;
            }
            let key = key_of(meeting);
            let soon = now_ms < meeting.start_ms && now_ms.saturating_add(lead) >= meeting.start_ms;
            if !soon && !self.shown.contains_key(&key) {
                continue;
            }
            let name = if settings.titles {
                meeting.title.clone()
            } else {
                "Meeting".to_string()
            };
            live.insert(key, (name, meeting.start_ms));
        }
        let mut changes = Vec::new();
        for (key, (name, at_ms)) in &live {
            match self.shown.get(key) {
                None => changes.push(Change::Soon {
                    key: key.clone(),
                    name: name.clone(),
                    at_ms: *at_ms,
                    new: true,
                }),
                Some(before) if before != name => changes.push(Change::Soon {
                    key: key.clone(),
                    name: name.clone(),
                    at_ms: *at_ms,
                    new: false,
                }),
                Some(_) => {}
            }
        }
        for key in self.shown.keys() {
            if !live.contains_key(key) {
                changes.push(Change::Settle { key: key.clone() });
            }
        }
        self.shown = live
            .into_iter()
            .map(|(key, (name, _))| (key, name))
            .collect();
        changes
    }

    /// Settles every alert the calendar raised, and starts again: used when the connection is
    /// switched off or the address is taken away.
    pub fn forget(&mut self) -> Vec<Change> {
        let changes = self
            .shown
            .keys()
            .map(|key| Change::Settle { key: key.clone() })
            .collect();
        self.shown.clear();
        changes
    }
}

/// The key of a meeting's alert: its UID and its start. A moved meeting is another alert.
pub fn key_of(meeting: &Upcoming) -> String {
    format!("calendar:{}:{}", meeting.uid, meeting.start_ms)
}

#[cfg(test)]
#[path = "alerts_tests.rs"]
mod tests;
