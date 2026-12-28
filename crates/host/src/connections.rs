//! The connections: where alerts come from (`docs/features/connections.md`). Each one is
//! off until a person switches it on; it has its own list of devices that get its alerts,
//! and its own choices. `store` keeps them in `connections.toml`; `rules` says what a
//! switch, a list and a removed device do; `scripts` says what an alert from a script
//! may hold. Pure apart from the store: no device is read here.

pub mod calendar;
pub mod github;
pub mod handle;
pub mod rules;
pub mod scripts;
/// Only Windows opens the door; the module is built everywhere, as its tests run everywhere.
#[cfg_attr(not(windows), allow(dead_code))]
pub mod scripts_door;
pub mod store;

use std::collections::BTreeMap;

/// The AI chats: "Tell me when" for each program.
pub const CHATS: &str = "chats";
/// The person's own scripts: `drawerdeck alert`.
pub const SCRIPTS: &str = "scripts";
/// GitHub, through its tool `gh`: reviews, failed builds and mentions.
pub const GITHUB: &str = "github";
/// Google Calendar, through its private address: meetings that are soon.
pub const CALENDAR: &str = "calendar";
/// Docker, through its tool `docker`: starting and stopping containers.
pub const DOCKER: &str = "docker";
/// OBS, through its own remote control on this PC: scenes, recording, sound.
pub const OBS: &str = "obs";
/// Steam, through its library on this PC: starting games.
pub const STEAM: &str = "steam";
/// The Discord connection: its voice channel, buttons and message alerts (`docs/features/discord.md`).
pub const DISCORD: &str = "discord";

/// The chat programs whose "Tell me when" choices exist, by the name the chats show.
pub const CHAT_PROGRAMS: [&str; 4] = ["Claude Code", "Codex", "OpenCode", "Antigravity"];
/// The AI program whose chats come from its hook: its asks are answered from devices while it is on.
pub const CODEX: &str = "Codex";
/// The matters a chat has a choice for.
pub const CHAT_MATTERS: [&str; 3] = ["waits", "failed", "done"];
/// The choice that switches a chat program on or off: its chats are read and shown while on.
/// On at first.
pub const PROGRAM_SWITCH: &str = "on";

/// One connection: whether it is on, which devices get its alerts, and its choices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Connection {
    pub on: bool,
    /// The ids of the devices that get the alerts, in the order they were taken in.
    pub devices: Vec<String>,
    /// The choices by name, such as `claude-code.waits`. A choice that is not kept is on.
    pub choices: BTreeMap<String, bool>,
    /// The projects (`owner/name`) whose alerts count; none means every project.
    pub projects: Vec<String>,
    /// The minutes before a meeting that the alert comes (the calendar: 5, 10 or 30); none
    /// until a person chooses.
    pub lead: Option<u32>,
    /// The port of OBS' remote control on this PC; none means the default, 4455.
    pub port: Option<u16>,
}

impl Connection {
    /// Whether a choice is on. All are on until one is switched off.
    pub fn choice(&self, name: &str) -> bool {
        self.choice_or(name, true)
    }

    /// Whether a choice is on, with the answer `default` when it was never switched.
    pub fn choice_or(&self, name: &str, default: bool) -> bool {
        self.choices.get(name).copied().unwrap_or(default)
    }
}

/// Every connection by id. An id that is not kept is off, with no devices.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Connections {
    by_id: BTreeMap<String, Connection>,
}

impl Connections {
    /// The connection with this id, or an off one with no devices.
    pub fn get(&self, id: &str) -> Connection {
        self.by_id.get(id).cloned().unwrap_or_default()
    }

    /// The connection with this id, kept now if it was not.
    pub fn get_mut(&mut self, id: &str) -> &mut Connection {
        self.by_id.entry(id.to_string()).or_default()
    }

    /// Whether the connection is on and the device is in its list: the device gets its alerts.
    pub fn sees(&self, id: &str, device: &str) -> bool {
        self.by_id.get(id).is_some_and(|connection| {
            connection.on && connection.devices.iter().any(|d| d == device)
        })
    }

    /// Every kept connection, by id.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Connection)> {
        self.by_id
            .iter()
            .map(|(id, connection)| (id.as_str(), connection))
    }

    /// Every kept connection, by id, to change.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&str, &mut Connection)> {
        self.by_id
            .iter_mut()
            .map(|(id, connection)| (id.as_str(), connection))
    }

    /// Puts a connection with these parts in place of the one with this id.
    pub fn set(&mut self, id: &str, connection: Connection) {
        self.by_id.insert(id.to_string(), connection);
    }
}

/// The name of the choice "Tell me when" for one matter of a chat program: the program's
/// name made of lower-case letters and dashes, then the matter's word, such as
/// `claude-code.waits`.
pub fn chat_choice(program: &str, word: &str) -> String {
    let slug: String = program
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("{slug}.{word}")
}

#[cfg(test)]
#[path = "connections_tests.rs"]
mod tests;
