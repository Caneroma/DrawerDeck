//! What the window needs of the connections, as one handle: the list of each connection
//! with its switch, its devices, its choices and its state in words; the switches, devices,
//! choices and projects set; the last three alerts from scripts; "Try it"; GitHub's sign-in;
//! and a counter the window repaints by.
//!
//! AI chats have no list of their own. Their switch is the AI chats right of every device,
//! and "Show on" for a device is that right of that device. Only their choices are stored.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::calendar::alerts::LEADS_MIN;
use super::calendar::service::NextMeeting;
use super::github::state::{Problem, Status};
use super::store::SaveError;
use super::{
    CALENDAR, CHAT_MATTERS, CHAT_PROGRAMS, CHATS, CODEX, Connection, DISCORD, DOCKER, GITHUB, OBS,
    PROGRAM_SWITCH, SCRIPTS, STEAM, chat_choice,
};
use crate::alerts::service::AlertService;
use crate::apps::AppLinks;
use crate::server::DeviceAdmin;

/// The words "Try it" raises: the same way as a script's alert.
pub const TEST_WORDS: &str = "This is a test";

/// A device as the window lists it for one connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub id: String,
    pub name: String,
    /// Whether the connection reaches this device: in its list, or with the chats right.
    pub shown: bool,
}

/// How long the programs found on this PC are kept before they are looked for again.
const FOUND_FOR: Duration = Duration::from_secs(30);

/// The programs found on this PC and when they were looked for, once a look has finished.
type Found = Option<(Instant, Vec<&'static str>)>;

/// One AI program as the window's column shows it: its switch, whether it is on this PC,
/// and how many of its chats are shown now (none while nobody watches the chats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatProgram {
    pub name: &'static str,
    pub on: bool,
    /// None until the look for programs on this PC has finished.
    pub found: Option<bool>,
    pub chats: usize,
}

/// One connection as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: &'static str,
    pub on: bool,
    /// The state in words for the window, such as "Off" or "On for 2 devices".
    pub state: String,
    pub devices: Vec<Shown>,
    /// Every choice the connection has, by name, and whether it is on.
    pub choices: Vec<(String, bool)>,
    /// The projects the connection counts; none means every project.
    pub projects: Vec<String>,
    /// The minutes before a meeting (the calendar); none until one is chosen.
    pub lead: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandleError {
    UnknownConnection,
    Save,
    /// The device could not be changed.
    Device,
    /// Codex's hooks file could not be changed: the sentence says why, for the window.
    Codex(String),
    /// The device's only right is this one: it keeps at least one right, so it is not changed.
    LastRight,
    /// A project is not `owner/name`.
    Project,
}

impl From<SaveError> for HandleError {
    fn from(_: SaveError) -> Self {
        Self::Save
    }
}

/// The window's view of the connections. Cheap to clone.
#[derive(Clone)]
pub struct Handle {
    alerts: AlertService,
    devices: DeviceAdmin,
    own_changes: Arc<AtomicU64>,
    /// The programs found on this PC, and when they were looked for.
    found: Arc<Mutex<Found>>,
    /// Whether a look for the programs runs in a thread now.
    looking: Arc<AtomicBool>,
    /// Codex's switch, once the host has built it: its hook, and its answers.
    codex: Arc<std::sync::OnceLock<Arc<crate::codex_switch::CodexSwitch>>>,
    /// The door of the person's own scripts, once the host has built it (Windows only).
    #[cfg(windows)]
    scripts_door: Arc<std::sync::OnceLock<Arc<crate::connections::scripts_door::ScriptDoorSwitch>>>,
    /// The links of OBS, Docker and Steam, once the host has built them.
    apps: Arc<std::sync::OnceLock<AppLinks>>,
}

impl Handle {
    pub fn new(alerts: AlertService, devices: DeviceAdmin) -> Self {
        Self {
            alerts,
            devices,
            own_changes: Arc::new(AtomicU64::new(0)),
            found: Arc::new(Mutex::new(None)),
            looking: Arc::new(AtomicBool::new(false)),
            codex: Arc::new(std::sync::OnceLock::new()),
            #[cfg(windows)]
            scripts_door: Arc::new(std::sync::OnceLock::new()),
            apps: Arc::new(std::sync::OnceLock::new()),
        }
    }

    /// Gives the handle the links of OBS, Docker and Steam. Once.
    pub fn bind_apps(&self, apps: AppLinks) {
        let _ = self.apps.set(apps);
    }

    /// Gives the handle the door of the person's own scripts. Once.
    #[cfg(windows)]
    pub fn bind_scripts_door(&self, door: Arc<crate::connections::scripts_door::ScriptDoorSwitch>) {
        let _ = self.scripts_door.set(door);
    }

    /// Gives the handle Codex's switch: its chats' hook and its answers. Once.
    pub fn bind_codex(&self, codex: Arc<crate::codex_switch::CodexSwitch>) {
        let _ = self.codex.set(codex);
    }

    /// Codex's switch, once the host has bound it.
    pub fn codex(&self) -> Option<Arc<crate::codex_switch::CodexSwitch>> {
        self.codex.get().cloned()
    }

    /// Sets devices' answers to Codex's asks on or off: the switch follows the rights of the devices.
    pub fn set_codex_answers(&self, on: bool) -> Result<(), HandleError> {
        let Some(codex) = self.codex.get() else {
            return Err(HandleError::UnknownConnection);
        };
        codex.set_answers(on);
        self.bumped();
        Ok(())
    }

    /// A number that goes up at each change of a connection or of an alert.
    pub fn changes(&self) -> u64 {
        self.alerts
            .change_count()
            .wrapping_add(self.own_changes.load(Ordering::SeqCst))
    }

    /// Every connection, in the order the window shows them.
    pub fn list(&self) -> Vec<Listed> {
        [
            CHATS, SCRIPTS, GITHUB, CALENDAR, DOCKER, OBS, STEAM, DISCORD,
        ]
        .into_iter()
        .map(|id| self.listed(id))
        .collect()
    }

    fn listed(&self, id: &'static str) -> Listed {
        let paired = self.devices.paired_devices();
        let connections = self.alerts.connections();
        let stored = connections.get(id);
        let choices = choices_of(id, &stored);
        if id == CHATS {
            let devices: Vec<Shown> = paired
                .iter()
                .map(|d| Shown {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    shown: d.chats_read,
                })
                .collect();
            let count = devices.iter().filter(|d| d.shown).count();
            return Listed {
                id,
                on: count > 0,
                state: on_for(count),
                devices,
                choices,
                projects: Vec::new(),
                lead: None,
            };
        }
        // OBS, Docker and Steam send no alerts and have no list of devices.
        let app = matches!(id, OBS | DOCKER | STEAM);
        let devices: Vec<Shown> = if app {
            Vec::new()
        } else {
            paired
                .iter()
                .map(|d| Shown {
                    id: d.id.clone(),
                    name: d.name.clone(),
                    shown: connections.sees(id, &d.id),
                })
                .collect()
        };
        let state = if !stored.on {
            "Off".to_string()
        } else if app {
            "On".to_string()
        } else if id == GITHUB {
            self.alerts.github_sentence()
        } else if id == CALENDAR {
            self.alerts.calendar().sentence()
        } else {
            match devices.iter().filter(|d| d.shown).count() {
                0 => "On, no device in the list".to_string(),
                count => on_for(count),
            }
        };
        Listed {
            id,
            on: stored.on,
            state,
            devices,
            choices,
            projects: stored.projects.clone(),
            lead: stored.lead,
        }
    }

    /// The AI programs, in the order the window lists them. Nothing is read from a program
    /// here; the programs on this PC are looked for in a thread of their own, at most every
    /// 30 seconds, so that a drawing never waits for the disk.
    pub fn programs(&self) -> Vec<ChatProgram> {
        let stored = self.alerts.connections().get(CHATS);
        let found = self.found_now();
        let shown = self.alerts.chats().latest();
        CHAT_PROGRAMS
            .into_iter()
            .map(|name| ChatProgram {
                name,
                // Codex is off until it is switched on, also for a store made before it was offered.
                on: stored.choice_or(&chat_choice(name, PROGRAM_SWITCH), name != CODEX),
                found: found.as_ref().map(|list| list.contains(&name)),
                chats: shown.iter().filter(|view| view.program == name).count(),
            })
            .collect()
    }

    /// The programs found on this PC as the last look left them, and a look started when
    /// they are older than `FOUND_FOR`. None until the first look has finished.
    fn found_now(&self) -> Option<Vec<&'static str>> {
        let stale = lock(&self.found)
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() >= FOUND_FOR);
        if stale && !self.looking.swap(true, Ordering::SeqCst) {
            let chats = self.alerts.chats();
            let found = Arc::clone(&self.found);
            let looking = Arc::clone(&self.looking);
            let started = std::thread::Builder::new()
                .name("connections-programs".into())
                .spawn(move || {
                    let list = chats.installed_programs();
                    *lock(&found) = Some((Instant::now(), list));
                    looking.store(false, Ordering::SeqCst);
                });
            if started.is_err() {
                self.looking.store(false, Ordering::SeqCst);
            }
        }
        lock(&self.found).as_ref().map(|(_, list)| list.clone())
    }

    /// Switches one AI program's "on" on or off. On gives the AI chats right to every device
    /// known now when no device sees the chats yet. Off takes no right away, not even the last one:
    /// the program's chats simply leave the list and are not read.
    pub fn set_program(&self, program: &str, on: bool) -> Result<(), HandleError> {
        let Some(name) = CHAT_PROGRAMS.into_iter().find(|known| *known == program) else {
            return Err(HandleError::UnknownConnection);
        };
        if name == CODEX
            && let Some(codex) = self.codex.get()
        {
            // The hook is written (or taken out) first: a failure keeps the switch where it was.
            codex
                .set_on(on, &crate::codex_hooks::own_program())
                .map_err(|sentence| {
                    tracing::warn!("Codex's switch did not change: {sentence}");
                    HandleError::Codex(sentence)
                })?;
        }
        self.alerts
            .set_choice(CHATS, &chat_choice(name, PROGRAM_SWITCH), on)?;
        // The right goes to every device only when no device sees the chats yet: a device the
        // person switched off stays off while another one sees them.
        let devices = self.devices.paired_devices();
        if on && !devices.iter().any(|device| device.chats_read) {
            for device in devices {
                if !device.chats_read {
                    self.devices
                        .set_chats_read(&device.id, true)
                        .map_err(|_| HandleError::Device)?;
                }
            }
        }
        self.bumped();
        Ok(())
    }

    /// Switches a connection on or off. Scripts and GitHub take the devices known now; AI
    /// chats grant or take their right on every device.
    pub fn set_on(&self, id: &str, on: bool) -> Result<(), HandleError> {
        match id {
            CHATS => {
                // Refused before anything changes when a device would keep no right at all.
                let paired = self.devices.paired_devices();
                if !on && paired.iter().any(|d| d.chats_read && d.rights == 1) {
                    return Err(HandleError::LastRight);
                }
                for device in paired {
                    self.devices
                        .set_chats_read(&device.id, on)
                        .map_err(|_| HandleError::Device)?;
                }
                self.bumped();
                Ok(())
            }
            OBS | DOCKER | STEAM => {
                self.alerts.set_connection(kept_id(id)?, on, &[])?;
                if id == OBS
                    && let Some(obs) = self.apps.get().and_then(|apps| apps.obs())
                {
                    // Tries again at once: the switch decides whether OBS is asked.
                    obs.reconnect();
                }
                Ok(())
            }
            SCRIPTS | GITHUB | CALENDAR | DISCORD => {
                let known = self.known_devices();
                self.alerts.set_connection(kept_id(id)?, on, &known)?;
                #[cfg(windows)]
                if id == SCRIPTS
                    && let Some(door) = self.scripts_door.get()
                {
                    door.set_on(on);
                }
                if id == CALENDAR && on {
                    // Switched on again with an address kept: one read at once.
                    self.alerts
                        .calendar()
                        .start_read(crate::alerts::service::unix_ms());
                }
                Ok(())
            }
            _ => Err(HandleError::UnknownConnection),
        }
    }

    /// Shows a device on a connection, or takes it off: for AI chats the device's right,
    /// for scripts and GitHub its place in the list.
    pub fn set_device(&self, id: &str, device: &str, shown: bool) -> Result<(), HandleError> {
        match id {
            CHATS => {
                let last = self
                    .devices
                    .paired_devices()
                    .into_iter()
                    .any(|d| d.id == device && d.chats_read && d.rights == 1);
                if !shown && last {
                    return Err(HandleError::LastRight);
                }
                self.devices
                    .set_chats_read(device, shown)
                    .map_err(|_| HandleError::Device)?;
                self.bumped();
                Ok(())
            }
            SCRIPTS | GITHUB | CALENDAR | DISCORD => {
                let known = self.known_devices();
                self.alerts
                    .set_connection_device(kept_id(id)?, device, shown, &known)?;
                Ok(())
            }
            _ => Err(HandleError::UnknownConnection),
        }
    }

    /// Switches one choice on or off.
    pub fn set_choice(&self, id: &str, name: &str, on: bool) -> Result<(), HandleError> {
        match id {
            CHATS | GITHUB | CALENDAR | DISCORD => {
                self.alerts.set_choice(kept_id(id)?, name, on)?;
                Ok(())
            }
            _ => Err(HandleError::UnknownConnection),
        }
    }

    /// The projects of the account for the window's list of GitHub projects. Asked when the window
    /// asks, and kept for five minutes; the window does not wait for it on its drawing.
    pub async fn project_list(
        &self,
    ) -> Result<Vec<crate::connections::github::lists::ProjectEntry>, Problem> {
        self.alerts.github().project_list().await
    }

    /// The workflows of one project for the window's list, asked when the window asks and kept
    /// for five minutes. A name that is not `owner/name` is refused.
    pub async fn workflow_list(
        &self,
        project: &str,
    ) -> Result<Vec<crate::connections::github::runs::Workflow>, Problem> {
        self.alerts.github().workflow_list(project).await
    }

    /// Sets the projects GitHub's alerts count for, as `owner/name`; none means every project.
    pub fn set_projects(&self, id: &str, projects: Vec<String>) -> Result<(), HandleError> {
        match id {
            GITHUB => {
                if projects.iter().any(|project| !valid_project(project)) {
                    return Err(HandleError::Project);
                }
                self.alerts.set_projects(GITHUB, projects)?;
                Ok(())
            }
            _ => Err(HandleError::UnknownConnection),
        }
    }

    /// Keeps the calendar's secret address and switches the calendar on for the devices known
    /// now. The error line says nothing of the address.
    pub fn calendar_connect(&self, address: &str) -> Result<(), &'static str> {
        let calendar = self.alerts.calendar();
        calendar.connect(address)?;
        let known = self.known_devices();
        self.alerts
            .set_connection(CALENDAR, true, &known)
            .map_err(|_| "The setting could not be saved.")?;
        // One read at once, with nobody watching: the window says what the address gave.
        calendar.start_read(crate::alerts::service::unix_ms());
        self.bumped();
        Ok(())
    }

    /// Deletes the calendar's address and switches the calendar off; its alerts go.
    pub fn calendar_disconnect(&self) -> Result<(), HandleError> {
        let changes = self.alerts.calendar().disconnect();
        self.alerts.apply(changes);
        let known = self.known_devices();
        self.alerts.set_connection(CALENDAR, false, &known)?;
        self.bumped();
        Ok(())
    }

    /// Whether the calendar's address is kept: the window only learns that there is one.
    pub fn calendar_has_address(&self) -> bool {
        self.alerts.calendar().has_address()
    }

    /// Whether a read of the calendar is under way.
    pub fn calendar_reading(&self) -> bool {
        self.alerts.calendar().reading()
    }

    /// The calendar's state in one sentence.
    pub fn calendar_sentence(&self) -> String {
        self.alerts.calendar().sentence()
    }

    /// The next two meetings of the calendar that have not started, with their start.
    pub fn calendar_next(&self) -> Vec<NextMeeting> {
        self.alerts
            .calendar()
            .next(crate::alerts::service::unix_ms())
    }

    /// Sets the minutes before a meeting that its alert comes: 5, 10 or 30.
    pub fn calendar_lead(&self, minutes: u32) -> Result<(), &'static str> {
        if !LEADS_MIN.contains(&minutes) {
            return Err(LEAD_LINE);
        }
        self.alerts
            .set_lead(CALENDAR, Some(minutes))
            .map_err(|_| "The setting could not be saved.")?;
        self.bumped();
        Ok(())
    }

    /// Starts GitHub's sign-in; the code and the address come in the state.
    pub fn github_sign_in(&self) -> Result<(), &'static str> {
        self.alerts.github().start_sign_in()
    }

    /// Ends GitHub's sign-in under way: the tool is stopped.
    pub fn github_cancel(&self) {
        self.alerts.github().cancel_sign_in();
    }

    /// Checks GitHub's sign-in alone, at most every 30 seconds: the window calls it while it
    /// shows GitHub's column. Nothing else is asked of GitHub.
    pub fn check_sign_in(&self) {
        self.alerts.check_github_sign_in();
    }

    /// GitHub's state, as it is: the window reads the sign-in code from it.
    pub fn github_status(&self) -> Status {
        self.alerts.github_status()
    }

    /// GitHub's state as a sentence for the window.
    pub fn github_sentence(&self) -> String {
        self.alerts.github_sentence()
    }

    /// The last three alerts from scripts, oldest first.
    pub fn recent(&self) -> Vec<(u64, String)> {
        self.alerts.recent_scripts()
    }

    /// "Try it": raises the test words the way a script's alert is raised.
    pub fn try_it(&self) -> Result<(), &'static str> {
        self.alerts.take_script_alert(TEST_WORDS)
    }

    fn known_devices(&self) -> Vec<String> {
        self.devices
            .paired_devices()
            .into_iter()
            .map(|d| d.id)
            .collect()
    }

    fn bumped(&self) {
        self.own_changes.fetch_add(1, Ordering::SeqCst);
    }
}

/// The choices of a connection, each with whether it is on.
fn choices_of(id: &str, stored: &Connection) -> Vec<(String, bool)> {
    match id {
        CHATS => CHAT_PROGRAMS
            .iter()
            .flat_map(|program| {
                CHAT_MATTERS
                    .iter()
                    .copied()
                    .chain(std::iter::once(PROGRAM_SWITCH))
                    .map(move |word| {
                        let name = chat_choice(program, word);
                        let on = stored.choice(&name);
                        (name, on)
                    })
            })
            .collect(),
        GITHUB => ["review", "build_failed", "mention", "approval"]
            .iter()
            .map(|name| (name.to_string(), stored.choice(name)))
            .collect(),
        CALENDAR => vec![("titles".to_string(), stored.choice("titles"))],
        // Message text is off at first; a mention or a call is on at first, a direct message off.
        DISCORD => vec![
            ("mute".to_string(), stored.choice("mute")),
            ("join".to_string(), stored.choice("join")),
            ("who".to_string(), stored.choice("who")),
            ("mention".to_string(), stored.choice("mention")),
            ("dm".to_string(), stored.choice_or("dm", false)),
            ("text".to_string(), stored.choice_or("text", false)),
        ],
        _ => Vec::new(),
    }
}

/// The line when the minutes before a meeting are not 5, 10 or 30.
pub const LEAD_LINE: &str = "Choose 5, 10 or 30 minutes before a meeting.";

/// The id of a connection the handle changes through the alerts' store.
fn kept_id(id: &str) -> Result<&'static str, HandleError> {
    match id {
        SCRIPTS => Ok(SCRIPTS),
        GITHUB => Ok(GITHUB),
        CHATS => Ok(CHATS),
        CALENDAR => Ok(CALENDAR),
        DOCKER => Ok(DOCKER),
        OBS => Ok(OBS),
        STEAM => Ok(STEAM),
        DISCORD => Ok(DISCORD),
        _ => Err(HandleError::UnknownConnection),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn on_for(count: usize) -> String {
    match count {
        0 => "Off".to_string(),
        1 => "On for 1 device".to_string(),
        n => format!("On for {n} devices"),
    }
}

/// A project is `owner/name`: letters, digits, dots, dashes and underscores on each side.
pub fn valid_project(project: &str) -> bool {
    let Some((owner, name)) = project.split_once('/') else {
        return false;
    };
    let part = |text: &str| {
        !text.is_empty()
            && text.len() <= 100
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    part(owner) && part(name) && !name.contains('/')
}
