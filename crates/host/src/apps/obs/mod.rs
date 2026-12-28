//! OBS through its own remote control (obs-websocket 5; the official description is in
//! `.superpowers/sdd/stage-3/facts/obs.md`). The link reads and acts only while a device or
//! the window watches, talks to this PC only, and keeps its password in `settings`.

mod session;
pub mod settings;
#[cfg(test)]
mod tests;
mod wire;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use deck_protocol::{InfoKind, InfoTone, InfoValue};
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::{AppLink, AppName, AppSpec, Does, Problem, Target};
use crate::connections::store::{ConnectionsStore, SaveError};
use crate::programs::Program;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// The port OBS' remote control listens on unless the connection says another.
pub const DEFAULT_PORT: u16 = 4455;
/// The words a person can read on a tile, a row or in the window.
pub const CLOSED: &str = "OBS is closed";
pub const WRONG_PASSWORD: &str = "The password is wrong";
pub const NOT_ON_PC: &str = "OBS is not on this PC.";
pub(super) const NOT_DONE: &str = "OBS did not do it.";
pub(super) const NO_ANSWER: &str = "OBS did not answer.";
const NO_SOURCE: &str = "OBS does not have that source.";
const NOT_A_LEVEL: &str = "This button is not a level.";
const NOT_FOR_OBS: &str = "This button is not for OBS.";
const STARTED_WORD: &str = "Started. Press again to save.";
const SAVED_WORD: &str = "Saved";
const STARTED_FOR: Duration = Duration::from_secs(4);
const SAVED_FOR: Duration = Duration::from_secs(2);
/// How long a list of choices waits for the connection to come up.
const WAIT_UP: Duration = Duration::from_secs(5);
/// After OBS was opened: a try every 3 s, for 30 s.
const QUICK_EVERY: Duration = Duration::from_secs(3);
const QUICK_FOR: Duration = Duration::from_secs(30);

/// What the window's row shows for OBS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObsState {
    Off,
    LookingForIt,
    Closed,
    WrongPassword,
    Connected,
}

/// Where the connection stands. Only `Up` has an OBS to read from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Trying,
    Closed,
    Wrong,
    Up,
}

/// One output (record, stream): running, paused, and since when (the PC's clock).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Output {
    pub active: bool,
    pub paused: bool,
    pub started_ms: Option<u64>,
}

/// One item of a scene: its id, its source's name and whether it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Item {
    pub id: u64,
    pub source: String,
    pub enabled: bool,
}

/// An input's level (a multiplier, 1.0 is 0 dB) and whether it is muted.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Level {
    pub mul: f64,
    pub muted: bool,
}

/// What a read of OBS is about; each is asked once per connection.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ReadKey {
    Scene(String),
    Input(String),
}

/// What the link knows of OBS now.
#[derive(Default)]
pub(super) struct Held {
    phase: Phase,
    /// No try again until the password or the port changes (a wrong or missing password).
    blocked: bool,
    record: Output,
    stream: Output,
    replay: bool,
    /// A word a replay button shows for a while, and until when.
    flash: Option<(&'static str, Instant)>,
    scene: Option<String>,
    items: BTreeMap<String, Vec<Item>>,
    inputs: BTreeMap<String, Level>,
    attempted: BTreeSet<ReadKey>,
    /// The scenes of the program now: a `scene/source` target is split by the longest of them.
    scenes: Vec<String>,
    /// Until when the tries come every 3 s (after OBS was opened).
    quick_until: Option<Instant>,
}

/// The program's opener: the command and arguments of OBS on this PC, if it is in the list.
pub(super) type Opener = Arc<dyn Fn() -> Option<(String, Vec<String>)> + Send + Sync>;

/// What the link's tasks share.
pub(super) struct Shared {
    data_dir: PathBuf,
    connections: Arc<ConnectionsStore>,
    watchers: WatcherCount,
    held: Mutex<Held>,
    changed: watch::Sender<u64>,
    /// Wakes the connection's task when a setting changed (port, password, switch).
    reconfigured: Notify,
    driving: AtomicBool,
    session: Mutex<Option<tokio::sync::mpsc::UnboundedSender<session::Cmd>>>,
    opener: Opener,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    fn on(&self) -> bool {
        self.connections.current().get(AppName::Obs.connection()).on
    }

    fn port(&self) -> u16 {
        self.connections
            .current()
            .get(AppName::Obs.connection())
            .port
            .unwrap_or(DEFAULT_PORT)
    }

    fn watched(&self) -> bool {
        *self.watchers.borrow() > 0
    }

    fn bump(&self) {
        self.changed.send_modify(|version| *version += 1);
    }

    fn set_phase(&self, phase: Phase) {
        self.lock().phase = phase;
        self.bump();
    }
}

/// Asks for a read of `key` once per connection, in a task of its own.
fn want(shared: &Arc<Shared>, held: &mut Held, key: ReadKey) {
    if !held.attempted.insert(key.clone()) {
        return;
    }
    if tokio::runtime::Handle::try_current().is_ok() {
        tokio::spawn(session::read(Arc::clone(shared), key));
    }
}

/// The reason a button cannot act now.
fn why(phase: Phase) -> &'static str {
    match phase {
        Phase::Wrong => WRONG_PASSWORD,
        _ => CLOSED,
    }
}

/// Shows a word on a replay button for a while, and asks the window to look again when it ends.
fn flash(shared: &Arc<Shared>, word: &'static str, for_how_long: Duration) {
    shared.lock().flash = Some((word, Instant::now() + for_how_long));
    shared.bump();
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        tokio::time::sleep(for_how_long).await;
        shared.bump();
    });
}

/// Starts OBS from this PC's programs list, as a program button starts it, then tries soon.
async fn open(shared: &Arc<Shared>) -> Result<(), &'static str> {
    let find = Arc::clone(&shared.opener);
    let found = tokio::task::spawn_blocking(move || find())
        .await
        .ok()
        .flatten();
    let (command, args) = found.ok_or(NOT_ON_PC)?;
    crate::macros::service::open_for_link(&command, &args).await?;
    shared.lock().quick_until = Some(Instant::now() + QUICK_FOR);
    shared.reconfigured.notify_waiters();
    Ok(())
}

/// The scene and source of a `scene/source` target: the longest known scene it begins with,
/// so that a scene or a source with "/" in its name still works.
fn split_target<'a>(scenes: &[String], target: &'a str) -> Option<(&'a str, &'a str)> {
    scenes
        .iter()
        .filter(|scene| {
            target.len() > scene.len()
                && target.starts_with(scene.as_str())
                && target.as_bytes()[scene.len()] == b'/'
        })
        .max_by_key(|scene| scene.len())
        .map(|scene| (&target[..scene.len()], &target[scene.len() + 1..]))
}

/// Waits (at most `WAIT_UP`) for the connection to be up, for a list of choices.
async fn wait_up(shared: &Arc<Shared>) -> Result<(), Problem> {
    let mut changes = shared.changed.subscribe();
    let until = Instant::now() + WAIT_UP;
    loop {
        let phase = shared.lock().phase;
        match phase {
            Phase::Up => return Ok(()),
            Phase::Wrong => return Err(Problem(WRONG_PASSWORD)),
            Phase::Closed => return Err(Problem(CLOSED)),
            _ => {}
        }
        if !shared.on() {
            return Err(Problem(CLOSED));
        }
        match tokio::time::timeout_at(until, changes.changed()).await {
            Ok(Ok(())) => {}
            _ => return Err(Problem(CLOSED)),
        }
    }
}

fn dimmed() -> InfoValue {
    InfoValue {
        kind: InfoKind::Old as i32,
        dimmed: true,
        ..Default::default()
    }
}

/// What a tile of an OBS action shows while the connection is up.
fn shown(shared: &Arc<Shared>, held: &mut Held, spec: &AppSpec) -> InfoValue {
    let mut value = InfoValue {
        kind: InfoKind::Ok as i32,
        ..Default::default()
    };
    match spec.does {
        Does::Record => {
            let record = held.record;
            if record.active {
                value.lit = true;
                if let Some(since) = record.started_ms {
                    value.started_ms = since;
                }
            }
            if record.paused {
                value.value = "Paused".into();
                value.tone = InfoTone::Waits as i32;
            }
        }
        Does::Live => {
            if held.stream.active {
                value.label = "Live".into();
                value.lit = true;
                value.started_ms = held.stream.started_ms.unwrap_or_default();
                value.ask = "Stop the stream?".into();
                value.ask_key = "Stop".into();
            } else {
                value.label = "Go live".into();
                value.ask = "Go live now?".into();
                value.ask_line = "Everyone can see your screen then.".into();
                value.ask_key = "Go live".into();
            }
        }
        Does::Replay => {
            if let Some((word, until)) = held.flash
                && Instant::now() < until
            {
                value.value = word.into();
            }
        }
        Does::Source => {
            if let Some((scene, source)) = split_target(&held.scenes, &spec.target) {
                let found = held
                    .items
                    .get(scene)
                    .and_then(|items| items.iter().find(|item| item.source == source))
                    .cloned();
                match found {
                    Some(item) => {
                        value.value = if item.enabled { "On" } else { "Off" }.into();
                        value.lit = item.enabled;
                        value.line = source.into();
                    }
                    None => want(shared, held, ReadKey::Scene(scene.into())),
                }
            }
        }
        Does::Scenes => {
            value.value = held.scene.clone().unwrap_or_default();
            value.line = "Scene".into();
        }
        Does::Sound => match held.inputs.get(&spec.target).copied() {
            Some(level) => {
                let mul = level.mul.clamp(0.0, 1.0);
                value.value = if level.muted {
                    "Muted".to_string()
                } else {
                    format!("{:.0}%", mul * 100.0)
                };
                value.lit = !level.muted;
                value.meter = Some(mul);
                value.line = spec.target.clone();
            }
            None => want(shared, held, ReadKey::Input(spec.target.clone())),
        },
        Does::SourceMute => match held.inputs.get(&spec.target).copied() {
            Some(level) => {
                if level.muted {
                    value.value = "Muted".into();
                    value.tone = InfoTone::Failed as i32;
                } else {
                    value.value = "On".into();
                    value.lit = true;
                }
                value.line = spec.target.clone();
            }
            None => want(shared, held, ReadKey::Input(spec.target.clone())),
        },
        Does::Container | Does::Project | Does::Play => {}
        Does::Mute
        | Does::Deafen
        | Does::Leave
        | Does::Join
        | Does::Voice
        | Does::MicLevel
        | Does::SoundLevel
        | Does::MicDevice
        | Does::SoundDevice
        | Does::PushToTalk => {}
    }
    value
}

/// Whether a program's entry is OBS: by its name, its command, or Flatpak's app id.
fn is_obs(program: &Program) -> bool {
    let lower = program
        .command
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let file = lower.strip_suffix(".exe").unwrap_or(&lower);
    program.name.eq_ignore_ascii_case("OBS Studio")
        || matches!(file, "obs" | "obs64" | "obs-studio")
        || program
            .args
            .iter()
            .any(|arg| arg == "com.obsproject.Studio")
}

/// The command and arguments that start OBS, from the programs list.
pub(super) fn find_obs(programs: &[Program]) -> Option<(String, Vec<String>)> {
    programs
        .iter()
        .find(|program| is_obs(program))
        .map(|program| (program.command.clone(), program.args.clone()))
}

/// The link to OBS on this PC.
pub struct ObsLink {
    shared: Arc<Shared>,
}

impl ObsLink {
    pub fn new(connections: Arc<ConnectionsStore>, data_dir: PathBuf) -> Self {
        Self::with_opener(
            connections,
            data_dir,
            Arc::new(|| find_obs(&crate::programs::without_icons())),
        )
    }

    fn with_opener(connections: Arc<ConnectionsStore>, data_dir: PathBuf, opener: Opener) -> Self {
        Self {
            shared: Arc::new(Shared {
                data_dir,
                connections,
                watchers: new_watcher_count(),
                held: Mutex::new(Held::default()),
                changed: watch::channel(0).0,
                reconfigured: Notify::new(),
                driving: AtomicBool::new(false),
                session: Mutex::new(None),
                opener,
            }),
        }
    }

    /// What the window's row shows now.
    pub fn state(&self) -> ObsState {
        if !self.shared.on() {
            return ObsState::Off;
        }
        match self.shared.lock().phase {
            Phase::Idle | Phase::Trying => ObsState::LookingForIt,
            Phase::Closed => ObsState::Closed,
            Phase::Wrong => ObsState::WrongPassword,
            Phase::Up => ObsState::Connected,
        }
    }

    /// Tries again with the connection's settings as they are now. Call it after the switch,
    /// the port or the password has changed.
    pub fn reconnect(&self) {
        self.shared.lock().blocked = false;
        self.shared.reconfigured.notify_waiters();
        session::ensure(&self.shared);
    }

    /// Stores the password and tries again with it.
    pub fn set_password(&self, text: &str) -> Result<(), settings::SettingsError> {
        settings::set_password(&self.shared.data_dir, text)?;
        self.reconnect();
        Ok(())
    }

    /// Forgets the password and tries again without one.
    pub fn forget_password(&self) -> Result<(), settings::SettingsError> {
        settings::forget_password(&self.shared.data_dir)?;
        self.reconnect();
        Ok(())
    }

    /// Whether a password is stored; it is never returned.
    pub fn password_stored(&self) -> bool {
        settings::password_stored(&self.shared.data_dir)
    }

    /// Sets the port of the connection and tries again on it.
    /// The port OBS' server is asked on: the saved one, else OBS' own 4455.
    pub fn port(&self) -> u16 {
        self.shared.port()
    }

    pub fn set_port(&self, port: NonZeroU16) -> Result<(), SaveError> {
        self.shared.connections.update(|connections| {
            connections.get_mut(AppName::Obs.connection()).port = Some(port.get());
        })?;
        self.reconnect();
        Ok(())
    }
}

#[async_trait]
impl AppLink for ObsLink {
    fn watch(&self) -> WatcherGuard {
        let guard = WatcherGuard::acquire(&self.shared.watchers);
        session::ensure(&self.shared);
        guard
    }

    fn changed(&self) -> watch::Receiver<u64> {
        self.shared.changed.subscribe()
    }

    fn value(&self, spec: &AppSpec) -> InfoValue {
        let shared = &self.shared;
        let on = shared.on();
        let mut held = shared.lock();
        if !on {
            return dimmed();
        }
        match held.phase {
            Phase::Up => shown(shared, &mut held, spec),
            Phase::Closed if spec.opener => InfoValue {
                value: CLOSED.into(),
                label: "Open OBS".into(),
                kind: InfoKind::Ok as i32,
                opens: true,
                ..Default::default()
            },
            // A wheel and a scene button say why (the same sentence for a wrong password) and are dimmed.
            Phase::Closed | Phase::Wrong if matches!(spec.does, Does::Sound | Does::Scenes) => {
                InfoValue {
                    value: CLOSED.into(),
                    kind: InfoKind::Old as i32,
                    dimmed: true,
                    ..Default::default()
                }
            }
            _ => dimmed(),
        }
    }

    fn chosen(&self, spec: &AppSpec) -> Option<String> {
        let held = self.shared.lock();
        if spec.does == Does::Scenes && held.phase == Phase::Up {
            held.scene.clone()
        } else {
            None
        }
    }

    fn level(&self, spec: &AppSpec) -> Option<f64> {
        let held = self.shared.lock();
        if spec.does != Does::Sound || held.phase != Phase::Up {
            return None;
        }
        held.inputs
            .get(&spec.target)
            .map(|level| level.mul.clamp(0.0, 1.0))
    }

    async fn set_level(&self, spec: &AppSpec, value: f64) -> Result<(), &'static str> {
        if spec.does != Does::Sound {
            return Err(NOT_A_LEVEL);
        }
        let shared = Arc::clone(&self.shared);
        let phase = shared.lock().phase;
        if phase != Phase::Up {
            return Err(why(phase));
        }
        let mul = value.clamp(0.0, 1.0);
        session::request(
            &shared,
            "SetInputVolume",
            json!({"inputName": spec.target, "inputVolumeMul": mul}),
        )
        .await
        .map(|_| ())
    }

    async fn run(&self, spec: &AppSpec, row: Option<&str>) -> Result<(), &'static str> {
        let shared = Arc::clone(&self.shared);
        let phase = shared.lock().phase;
        if phase != Phase::Up {
            if phase == Phase::Closed && spec.opener {
                return open(&shared).await;
            }
            return Err(why(phase));
        }
        match spec.does {
            Does::Record => {
                let active = shared.lock().record.active;
                let method = if active { "StopRecord" } else { "StartRecord" };
                session::request(&shared, method, json!({}))
                    .await
                    .map(|_| ())
            }
            Does::Live => {
                let active = shared.lock().stream.active;
                let method = if active { "StopStream" } else { "StartStream" };
                session::request(&shared, method, json!({}))
                    .await
                    .map(|_| ())
            }
            Does::Replay => {
                if shared.lock().replay {
                    session::request(&shared, "SaveReplayBuffer", json!({})).await?;
                    flash(&shared, SAVED_WORD, SAVED_FOR);
                } else {
                    session::request(&shared, "StartReplayBuffer", json!({})).await?;
                    flash(&shared, STARTED_WORD, STARTED_FOR);
                }
                Ok(())
            }
            Does::Source => {
                let known = shared.lock().scenes.clone();
                let Some((scene, source)) = split_target(&known, &spec.target) else {
                    return Err(NO_SOURCE);
                };
                let found = {
                    let mut held = shared.lock();
                    let found = held
                        .items
                        .get(scene)
                        .and_then(|items| items.iter().find(|item| item.source == source))
                        .cloned();
                    if found.is_none() {
                        want(&shared, &mut held, ReadKey::Scene(scene.into()));
                    }
                    found
                };
                let Some(item) = found else {
                    return Err(NO_SOURCE);
                };
                session::request(
                    &shared,
                    "SetSceneItemEnabled",
                    json!({
                        "sceneName": scene,
                        "sceneItemId": item.id,
                        "sceneItemEnabled": !item.enabled,
                    }),
                )
                .await
                .map(|_| ())
            }
            Does::Scenes => {
                let name = row.unwrap_or(spec.target.as_str());
                if name.is_empty() {
                    return Err(NOT_DONE);
                }
                session::request(
                    &shared,
                    "SetCurrentProgramScene",
                    json!({"sceneName": name}),
                )
                .await
                .map(|_| ())
            }
            Does::Sound | Does::SourceMute => session::request(
                &shared,
                "ToggleInputMute",
                json!({"inputName": spec.target}),
            )
            .await
            .map(|_| ()),
            Does::Container | Does::Project | Does::Play => Err(NOT_FOR_OBS),
            Does::Mute
            | Does::Deafen
            | Does::Leave
            | Does::Join
            | Does::Voice
            | Does::MicLevel
            | Does::SoundLevel
            | Does::MicDevice
            | Does::SoundDevice
            | Does::PushToTalk => Err(NOT_FOR_OBS),
        }
    }

    async fn targets(&self, does: Does) -> Result<Vec<Target>, Problem> {
        let _watching = self.watch();
        wait_up(&self.shared).await?;
        let shared = Arc::clone(&self.shared);
        let list = |names: Vec<(String, String)>| -> Vec<Target> {
            names
                .into_iter()
                .map(|(id, line)| Target {
                    name: id.rsplit('/').next().unwrap_or_default().to_string(),
                    id,
                    line,
                    picture: None,
                })
                .collect()
        };
        match does {
            Does::Scenes => {
                let scenes = session::request(&shared, "GetSceneList", json!({}))
                    .await
                    .map_err(Problem)?;
                Ok(list(
                    scene_names(&scenes)
                        .into_iter()
                        .map(|name| (name, String::new()))
                        .collect(),
                ))
            }
            Does::Sound | Does::SourceMute => {
                let inputs = session::request(&shared, "GetInputList", json!({}))
                    .await
                    .map_err(Problem)?;
                let mut audio = Vec::new();
                for input in inputs["inputs"].as_array().into_iter().flatten() {
                    let Some(name) = input["inputName"].as_str() else {
                        continue;
                    };
                    let has_volume =
                        session::request(&shared, "GetInputVolume", json!({"inputName": name}))
                            .await
                            .is_ok();
                    if has_volume {
                        audio.push((name.to_string(), String::new()));
                    }
                }
                Ok(list(audio))
            }
            Does::Source => {
                let scenes = session::request(&shared, "GetSceneList", json!({}))
                    .await
                    .map_err(Problem)?;
                let names = scene_names(&scenes);
                shared.lock().scenes = names.clone();
                let mut sources = Vec::new();
                for scene in names {
                    let Ok(items) =
                        session::request(&shared, "GetSceneItemList", json!({"sceneName": scene}))
                            .await
                    else {
                        continue;
                    };
                    for item in wire::items(&items) {
                        sources.push((format!("{scene}/{}", item.source), scene.clone()));
                    }
                }
                Ok(list(sources))
            }
            _ => Ok(Vec::new()),
        }
    }
}

/// The names of the scenes in a `GetSceneList` answer.
fn scene_names(answer: &Value) -> Vec<String> {
    answer["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|scene| scene["sceneName"].as_str().map(str::to_string))
        .collect()
}
