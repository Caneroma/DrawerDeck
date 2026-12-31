use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock, RwLockReadGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use deck_protocol::{
    MacroList, MacroRun, MacroRunAck, MacroRunState, Modifier, RunFault, SwitchState,
};
use futures_util::future::join_all;
use tokio::process::{Child, Command};
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::actions::{MacroActions, SystemMacroActions, chord_from_keys};
use super::icon_files::MacroIcons;
use super::icons::SiteIcon;
use super::info::INFO_NOT_RUN;
use super::keys_to::KeysTo;
use super::open::{self, Plan};
use super::program_keys::{Failure, ProgramLook, ThisPcLook, Turns, press_in_program};
use super::program_mic::OfMic;
use super::registry::{MacroKind, PROGRAM_UNSET_SECS, url_host};
use super::script::{Interpreter, ScriptFile, find_on_path, script_command, script_path};
use super::script_run::{self, Ended};
use super::state::{Keeper, Reading, Seen, Shows, Started, StateProbes, TalkFlags, shows};
use super::steps::{self, OnFail, Step};
use super::switch::When;
use super::talk::{TALK_NOT_RUN, Talks};
use super::{MacroDefinition, MacroError, MacroRegistry};

mod steps_run;
use crate::input::{HoldTimes, Holding};
use crate::levels::tools::LevelTools;
use crate::media::mute::Side;
use crate::power::{PowerAction, PowerError, RefusingPowerBackend};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
pub(crate) use steps_run::open_for_link;

/// A script takes one of the places of the runs that may be together only for
/// this long: one that goes on does not keep the others waiting.
const COUNTED_FOR: Duration = Duration::from_secs(60);
const STOPPED: &str = "Stopped";
const LEVEL_NOT_RUN: &str = "A level is turned with a wheel or a slider, not run";
const FEW_NOT_RUN: &str = "One of a few is chosen, not run";
const TILE_NOT_RUN: &str = "A tile shows what it reads, it is not run";
const TIMER_NOT_RUN: &str = "A timer is set on its tile, not run";
const APP_NOT_RUN: &str = "An app button runs through its program, not here";
const STEPS_CHECKED: &str = "Several steps are started after their checks";
const STEPS_NOT_STARTED: &str = "Several steps are started with run_checked";
const STEPS_ONLY_TRY: &str = "Only a button of several steps is tried as steps";

const PRESS_FAILED: &str = "Couldn't press the keys on this PC";
const OPEN_LINK_FAILED: &str = "Couldn't open the link on this PC";
const INTERPRETER_NOT_FOUND: &str = "Interpreter not found on this PC";
const FILE_GONE: &str = "The file or shortcut is gone.";
const NOT_OPENED: &str = "Couldn't open it on this PC";
const SCRIPT_FILE_FAILED: &str = "Couldn't write the script file on this PC";
const MUTE_FAILED: &str = "Couldn't mute or unmute on this PC";
/// A program that closes with an error sooner than this did not open. Later on,
/// closing it is just closing it: games often end with odd codes.
const OPENED_AFTER: Duration = Duration::from_secs(5);
/// How long the opener of a website may take to hand over. One that is still
/// there has become the browser.
const OPENER_HANDS_OVER: Duration = Duration::from_secs(3);
/// How often the states of the buttons are read while somebody looks. A change
/// made elsewhere shows within a second and a half.
const READ_EVERY: Duration = Duration::from_secs(1);
/// While nobody looks, a microphone held muted is read this often at the most.
const HOLD_EVERY: Duration = Duration::from_secs(2);
/// The most a window service may take to answer while a program is opening.
const WINDOWS_WAIT: Duration = Duration::from_secs(1);
/// The window looks every time it draws; it has stopped after this long without.
const LOOK_LASTS: Duration = Duration::from_secs(2);
/// How often a check of a button that shows a state is asked while somebody looks.
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// How long a check's script may take: one that takes longer is unknown.
const CHECK_LIMIT: Duration = Duration::from_secs(2);
/// What the AppImage's starter puts in the environment for this app alone.
const APPIMAGE_VARIABLES: [&str; 4] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroSettings {
    pub max_concurrent: usize,
    pub max_recent_runs: usize,
    pub output_tail_bytes: usize,
}

impl Default for MacroSettings {
    fn default() -> Self {
        Self {
            max_concurrent: 4,
            max_recent_runs: 20,
            output_tail_bytes: 8192,
        }
    }
}

#[derive(Clone)]
pub struct MacroService {
    inner: Arc<Inner>,
}

struct Inner {
    registry: RwLock<MacroRegistry>,
    settings: MacroSettings,
    actions: Arc<dyn MacroActions>,
    tx: watch::Sender<MacroList>,
    runs: Mutex<Vec<MacroRun>>,
    /// What more is known of each running run. Locked only while `runs` is held.
    live: Mutex<HashMap<String, Live>>,
    /// How long a run takes one of the places of the runs that may be together.
    counted_for: Mutex<Duration>,
    icons: Option<MacroIcons>,
    states: States,
    /// The turns of the presses that go to a program (see `program_keys`).
    turns: Turns,
    /// The holds of the talk buttons (see `talk`).
    talks: Talks,
}

/// A running run.
struct Live {
    /// It takes a place of the runs that may be together: an open program and a
    /// mute take none.
    counts: bool,
    /// It is the press for off of a switch that is on.
    for_off: bool,
    since: Instant,
    /// Told when a person stops it; only a script can be stopped.
    stop: Option<Arc<Notify>>,
    /// The id of the process that a program's run started, while the run goes on.
    /// The program may have become another one since, under the same id.
    pid: Option<u32>,
    /// The steps and the failure choice of a steps run, as they were when it started: a
    /// change to the button ends the run.
    plan: Option<(Vec<Step>, OnFail)>,
}

/// The buttons that show a state: who looks, and what is known.
struct States {
    probes: OnceLock<Arc<dyn StateProbes>>,
    /// Locked only while `runs` is held.
    keeper: Mutex<Keeper>,
    /// The number of the last reading begun.
    readings: AtomicU64,
    /// Devices that watch the buttons.
    watchers: WatcherCount,
    /// When the window last showed them.
    looked: Mutex<Option<Instant>>,
    poke: Notify,
    /// When each check was last asked.
    asked: Mutex<HashMap<String, Instant>>,
    /// The checks that are going now: one at a time for each button.
    checking: Mutex<HashSet<String>>,
    /// The last reading of the microphone of each program a mic button holds. Kept
    /// for the window only: it is never sent to a phone.
    mic_of: Mutex<HashMap<(String, Vec<String>), OfMic>>,
    /// The PC's sound, for the volume steps of a button of several steps.
    sound: OnceLock<Arc<dyn LevelTools>>,
    /// Where the keys of a step look for their program; this PC's unless a test gives its own.
    looks: OnceLock<Arc<dyn ProgramLook>>,
}

/// Since when the run of `macro_id` that is going has been.
fn running_since(runs: &[MacroRun], macro_id: &str) -> Option<u64> {
    runs.iter()
        .find(|run| run.macro_id == macro_id && run.state == MacroRunState::Running as i32)
        .map(|run| run.started_at_ms)
}

impl Inner {
    /// Where the keys of a step look for their program.
    fn program_look(&self) -> Arc<dyn ProgramLook> {
        self.states
            .looks
            .get()
            .cloned()
            .unwrap_or_else(|| Arc::new(ThisPcLook))
    }

    fn lock_runs(&self) -> std::sync::MutexGuard<'_, Vec<MacroRun>> {
        self.runs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_live(&self) -> std::sync::MutexGuard<'_, HashMap<String, Live>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_registry(&self) -> RwLockReadGuard<'_, MacroRegistry> {
        self.registry.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_keeper(&self) -> std::sync::MutexGuard<'_, Keeper> {
        self.states
            .keeper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Brings the states up to the buttons and `runs`, with `reading` if there
    /// is a new one. True when a state has changed. `runs` must be held.
    fn settle(&self, runs: &[MacroRun], reading: Option<&Reading>, now: u64) -> bool {
        if self.states.probes.get().is_none() {
            return false;
        }
        let registry = self.read_registry();
        self.lock_keeper().settle(
            registry.macros(),
            |id| running_since(runs, id),
            reading,
            now,
        )
    }

    /// Publishes the buttons, the runs and the states together.
    fn publish(&self, runs: &[MacroRun]) {
        self.settle(runs, None, now_ms());
        let states = self.lock_keeper().list();
        self.tx.send_replace(MacroList {
            deck_programs: Vec::new(),
            macros: self.read_registry().metadata(),
            runs: runs.to_vec(),
            states,
        });
    }

    /// Whether a device watches the buttons or the window shows them.
    fn watched(&self) -> bool {
        let looked = *self
            .states
            .looked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *self.states.watchers.borrow() > 0 || looked.is_some_and(|at| at.elapsed() < LOOK_LASTS)
    }

    /// Reads what the states are made of: of every button, or of `only` one.
    async fn read_states(&self, only: Option<&str>) -> Option<Reading> {
        let probes = Arc::clone(self.states.probes.get()?);
        let mut audio: Vec<(Side, Option<String>)> = Vec::new();
        let mut programs: Vec<(String, Vec<String>)> = Vec::new();
        let mut recorders: Vec<String> = Vec::new();
        let mut cameras: Vec<String> = Vec::new();
        let mut players: Vec<String> = Vec::new();
        let mut mics: Vec<(String, Vec<String>)> = Vec::new();
        {
            let registry = self.read_registry();
            let buttons = registry
                .macros()
                .iter()
                .filter(|button| button.allowed)
                .filter(|button| only.is_none_or(|id| button.id == id));
            for shows in buttons.filter_map(shows) {
                let (device, program) = match shows {
                    Shows::Program(program) => (None, Some(program)),
                    Shows::Switch(When::Mic { device }) => (Some((Side::Mic, device)), None),
                    Shows::Switch(When::Sound { device }) => (Some((Side::Sound, device)), None),
                    Shows::Switch(When::Running { command, args }) => (None, Some((command, args))),
                    // Set by presses or by a check: nothing to read here.
                    Shows::Switch(When::LastPress | When::Check { .. }) => (None, None),
                    Shows::Switch(When::Records { program }) => {
                        if !recorders.contains(&program) {
                            recorders.push(program);
                        }
                        (None, None)
                    }
                    Shows::Switch(When::Camera { program }) => {
                        if !cameras.contains(&program) {
                            cameras.push(program);
                        }
                        (None, None)
                    }
                    Shows::Switch(When::Plays { program }) => {
                        if !players.contains(&program) {
                            players.push(program);
                        }
                        (None, None)
                    }
                    Shows::MicOf(program) => {
                        if !mics.contains(&program) {
                            mics.push(program);
                        }
                        (None, None)
                    }
                };
                if let Some(device) = device.filter(|device| !audio.contains(device)) {
                    audio.push(device);
                }
                if let Some(program) = program.filter(|program| !programs.contains(program)) {
                    programs.push(program);
                }
            }
        }
        let mut reading = Reading::new(self.states.readings.fetch_add(1, Ordering::SeqCst) + 1);
        let muted = join_all(
            audio
                .iter()
                .map(|(side, device)| probes.muted(*side, device.clone())),
        );
        let open = async {
            if programs.is_empty() {
                return Some(Vec::new());
            }
            probes.open_since(programs.clone()).await
        };
        // Every program that records is asked in one go.
        let heard = async {
            match recorders.is_empty() {
                true => Vec::new(),
                false => probes.records(recorders.clone()).await,
            }
        };
        // Every camera and every playing program is asked in one go, too.
        let in_use = async {
            match cameras.is_empty() {
                true => Vec::new(),
                false => probes.cameras(cameras.clone()).await,
            }
        };
        let playing = async {
            match players.is_empty() {
                true => Vec::new(),
                false => probes.plays(players.clone()).await,
            }
        };
        let mic_of = async {
            match mics.is_empty() {
                true => Vec::new(),
                false => probes.program_mics(mics.clone()).await,
            }
        };
        let (muted, open, heard, in_use, playing, mic_of) =
            tokio::join!(muted, open, heard, in_use, playing, mic_of);
        reading.mic_of = mics.into_iter().zip(mic_of).collect();
        reading.muted = audio.into_iter().zip(muted).collect();
        reading.records = recorders.into_iter().zip(heard).collect();
        reading.cameras = cameras.into_iter().zip(in_use).collect();
        reading.plays = players.into_iter().zip(playing).collect();
        let seen: Vec<Seen> = match open {
            Some(open) => open
                .into_iter()
                .map(|since| since.map_or(Seen::Not, Seen::Since))
                .collect(),
            None => vec![Seen::Unreadable; programs.len()],
        };
        reading.open = programs.into_iter().zip(seen).collect();
        // A program that is opening is asked about its windows, and only that
        // one. A window service that does not answer in time is not readable,
        // and the states are not held up for it longer.
        let opening = self.lock_keeper().opening_programs();
        if !opening.is_empty() {
            let asked = self.started_by_runs(&opening);
            let windows = tokio::time::timeout(WINDOWS_WAIT, probes.windowed(asked.clone()))
                .await
                .ok()
                .flatten();
            // A run that ended while the windows were asked may have given its id
            // to another process: then the answer is not used.
            let windows = windows.filter(|_| self.started_by_runs(&opening) == asked);
            reading.shown = opening
                .into_iter()
                .enumerate()
                .map(|(index, program)| {
                    let shown = windows
                        .as_ref()
                        .and_then(|windows| windows.get(index).copied());
                    (program, shown)
                })
                .collect();
        }
        Some(reading)
    }

    /// Each of these programs with the ids of the processes that the runs of
    /// its buttons, going now, started. A button's run belongs to the program
    /// it opens; a run that has ended gives none.
    fn started_by_runs(&self, programs: &[(String, Vec<String>)]) -> Vec<Started> {
        let started: HashMap<String, u32> = {
            let runs = self.lock_runs();
            let live = self.lock_live();
            runs.iter()
                .filter(|run| run.state == MacroRunState::Running as i32)
                .filter_map(|run| {
                    let pid = live.get(&run.run_id)?.pid?;
                    Some((run.macro_id.clone(), pid))
                })
                .collect()
        };
        let registry = self.read_registry();
        programs
            .iter()
            .map(|program| {
                let pids = registry
                    .macros()
                    .iter()
                    .filter(|button| button.allowed)
                    .filter(|button| shows(button) == Some(Shows::Program(program.clone())))
                    .filter_map(|button| started.get(&button.id).copied())
                    .collect();
                (program.clone(), pids)
            })
            .collect()
    }

    /// Keeps the id of the process that run `run_id` started, for as long as
    /// the run goes on. Nothing is kept once the run has ended.
    fn keep_run_pid(&self, run_id: &str, pid: Option<u32>) {
        let _runs = self.lock_runs();
        if let Some(live) = self.lock_live().get_mut(run_id) {
            live.pid = pid;
        }
    }

    fn take_reading(&self, reading: &Reading) {
        self.states
            .mic_of
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(
                reading
                    .mic_of
                    .iter()
                    .map(|(program, mic)| (program.clone(), *mic)),
            );
        let runs = self.lock_runs();
        if self.settle(&runs, Some(reading), now_ms()) {
            self.publish(&runs);
        }
    }

    fn forget_states(&self) {
        let runs = self.lock_runs();
        let before = {
            let mut keeper = self.lock_keeper();
            let before = keeper.list();
            keeper.forget();
            before
        };
        self.settle(&runs, None, now_ms());
        if before != self.lock_keeper().list() {
            self.publish(&runs);
        }
    }

    /// Asks the checks that are due: every one every few seconds while somebody
    /// looks, or only the button `only` right after its press. A check that is
    /// going is not asked again, so one button never runs two at once.
    fn ask_checks(self: &Arc<Self>, only: Option<&str>) {
        let checks: Vec<(String, Interpreter, String)> = self
            .read_registry()
            .macros()
            .iter()
            .filter(|button| button.allowed)
            .filter_map(|button| match button.read_from() {
                Some(When::Check {
                    interpreter,
                    script,
                }) => Some((button.id.clone(), interpreter, script)),
                _ => None,
            })
            .collect();
        for (id, interpreter, script) in checks {
            if only.is_some_and(|only| only != id) {
                continue;
            }
            let mut checking = self
                .states
                .checking
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if checking.contains(&id) {
                continue;
            }
            let due = only.is_some()
                || self
                    .states
                    .asked
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(&id)
                    .is_none_or(|at| at.elapsed() >= CHECK_EVERY);
            if !due {
                continue;
            }
            checking.insert(id.clone());
            drop(checking);
            self.states
                .asked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(id.clone(), Instant::now());
            let inner = Arc::clone(self);
            tokio::spawn(async move {
                let on = check_says_on(interpreter, &script).await;
                inner
                    .states
                    .checking
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&id);
                inner.take_check(&id, on);
            });
        }
    }

    /// The check of button `id` has said `on` (or nothing). Shown while somebody looks.
    fn take_check(&self, id: &str, on: Option<bool>) {
        if !self.watched() {
            return;
        }
        let runs = self.lock_runs();
        self.lock_keeper().checked(id, on);
        if self.settle(&runs, None, now_ms()) {
            self.publish(&runs);
        }
    }

    /// Mutes the recordings that the programs of the held microphones opened
    /// since the last look. Nothing is read when no microphone is held muted.
    async fn hold_program_mics(&self) {
        if let Some(probes) = self.states.probes.get() {
            probes.hold_program_mics().await;
        }
    }

    /// Whether a mic button of one program is in the registry: those are held
    /// while nobody looks, at most every couple of seconds.
    fn has_program_mic(&self) -> bool {
        self.read_registry().macros().iter().any(|button| {
            button.allowed
                && matches!(button.kind, MacroKind::Mic | MacroKind::Talk)
                && button.of.is_some()
        })
    }

    /// Reads the states while somebody looks, and at once when poked.
    async fn keep_reading(self: Arc<Self>) {
        let mut watchers = self.states.watchers.subscribe();
        if let Some(probes) = self.states.probes.get() {
            probes.recover_program_mics().await;
        }
        loop {
            if self.watched() {
                if let Some(reading) = self.read_states(None).await {
                    self.take_reading(&reading);
                }
                self.ask_checks(None);
                tokio::select! {
                    () = tokio::time::sleep(READ_EVERY) => {}
                    () = self.states.poke.notified() => {}
                    _ = watchers.changed() => {}
                }
            } else {
                self.forget_states();
                let holds = self.has_program_mic();
                tokio::select! {
                    () = self.states.poke.notified() => {}
                    _ = watchers.changed() => {}
                    () = tokio::time::sleep(HOLD_EVERY), if holds => {
                        self.hold_program_mics().await;
                    }
                }
            }
        }
    }
}

/// Hashes of every site icon that a macro in `definitions` refers to.
pub(super) fn referenced_icons(definitions: &[MacroDefinition]) -> HashSet<String> {
    definitions
        .iter()
        .filter_map(|definition| definition.site_icon.clone())
        .collect()
}

impl MacroService {
    /// The actions of this PC: the opener of a website button is one of them.
    pub fn actions(&self) -> Arc<dyn MacroActions> {
        Arc::clone(&self.inner.actions)
    }

    /// Service whose hotkey macros report input as unsupported.
    pub fn new(registry: MacroRegistry, settings: MacroSettings) -> Self {
        Self::with_actions(
            registry,
            settings,
            Arc::new(SystemMacroActions::without_input(Arc::new(
                RefusingPowerBackend,
            ))),
        )
    }

    pub fn with_actions(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
    ) -> Self {
        Self::build(registry, settings, actions, None)
    }

    /// Like `with_actions`, and serves site icons stored in `icon_dir`.
    pub fn with_icon_dir(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
        icon_dir: PathBuf,
    ) -> Self {
        Self::build(registry, settings, actions, Some(MacroIcons::new(icon_dir)))
    }

    fn build(
        registry: MacroRegistry,
        settings: MacroSettings,
        actions: Arc<dyn MacroActions>,
        icons: Option<MacroIcons>,
    ) -> Self {
        let initial = MacroList {
            deck_programs: Vec::new(),
            macros: registry.metadata(),
            runs: Vec::new(),
            states: Vec::new(),
        };
        let (tx, _receiver) = watch::channel(initial);
        Self {
            inner: Arc::new(Inner {
                registry: RwLock::new(registry),
                settings,
                actions,
                tx,
                runs: Mutex::new(Vec::new()),
                live: Mutex::new(HashMap::new()),
                counted_for: Mutex::new(COUNTED_FOR),
                icons,
                turns: Turns::default(),
                talks: Talks::default(),
                states: States {
                    probes: OnceLock::new(),
                    keeper: Mutex::new(Keeper::default()),
                    readings: AtomicU64::new(0),
                    watchers: new_watcher_count(),
                    looked: Mutex::new(None),
                    poke: Notify::new(),
                    asked: Mutex::new(HashMap::new()),
                    checking: Mutex::new(HashSet::new()),
                    mic_of: Mutex::new(HashMap::new()),
                    sound: OnceLock::new(),
                    looks: OnceLock::new(),
                },
            }),
        }
    }

    /// The stored site icon for a macro. A missing macro, a macro without an
    /// icon, and an icon file that is gone all report `NotFound`.
    pub fn site_icon(&self, macro_id: &str) -> Result<Arc<SiteIcon>, MacroError> {
        let hash = {
            let registry = self.inner.read_registry();
            let definition = registry
                .get(macro_id)
                .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
            definition
                .site_icon
                .clone()
                .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?
        };
        let icons = self
            .inner
            .icons
            .as_ref()
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
        icons.read(&hash)
    }

    /// Deletes stored site icons that no macro refers to. Called at startup.
    pub fn sweep_icons(&self) {
        let Some(icons) = self.inner.icons.as_ref() else {
            return;
        };
        icons.sweep(&referenced_icons(&self.definitions()));
    }

    /// The icon store, when this service has one. Used by `MacroStore`.
    pub(super) fn icons(&self) -> Option<&MacroIcons> {
        self.inner.icons.as_ref()
    }

    /// The holds of the talk buttons.
    pub(super) fn talks(&self) -> &Talks {
        &self.inner.talks
    }

    /// The probes that read and set the PC, once they are watched.
    pub fn state_probes(&self) -> Option<Arc<dyn StateProbes>> {
        self.inner.states.probes.get().cloned()
    }

    /// Changes the talk flags of `macro_id` and publishes the states they change.
    pub(super) fn set_talk_flags(&self, macro_id: &str, change: impl FnOnce(&mut TalkFlags)) {
        {
            let mut keeper = self.inner.lock_keeper();
            change(keeper.talk.entry(macro_id.to_string()).or_default());
        }
        let runs = self.inner.lock_runs();
        self.inner.publish(&runs);
    }

    /// Starts showing the states of the buttons, read through `probes` while
    /// somebody looks. Call it once, inside a tokio runtime.
    pub fn watch_states(&self, probes: Arc<dyn StateProbes>) {
        if self.inner.states.probes.set(probes).is_err() {
            return;
        }
        self.inner.publish(&self.inner.lock_runs());
        tokio::spawn(Arc::clone(&self.inner).keep_reading());
    }

    /// Counts one device watching the buttons, until the guard is dropped.
    pub fn watcher_guard(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.inner.states.watchers)
    }

    /// The window shows the buttons now. It says so again and again while it does.
    pub fn looked_at(&self) {
        let was_watched = self.inner.watched();
        *self
            .inner
            .states
            .looked
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
        if !was_watched {
            self.inner.states.poke.notify_one();
        }
    }

    /// Something a state may be read from was just changed: read it now.
    pub fn poke_states(&self) {
        self.inner.states.poke.notify_one();
    }

    pub fn catalog(&self) -> MacroList {
        self.inner.tx.borrow().clone()
    }

    /// Every definition in catalog order, including the command data that phones never see.
    pub fn definitions(&self) -> Vec<MacroDefinition> {
        self.inner.read_registry().macros().to_vec()
    }

    /// The stored button `macro_id`; none when there is no such button.
    pub fn definition(&self, macro_id: &str) -> Option<MacroDefinition> {
        self.inner.read_registry().get(macro_id).cloned()
    }

    /// Unmutes what DrawerDeck muted for the microphones of programs, as the host ends.
    pub async fn release_program_mics(&self) {
        if let Some(probes) = self.inner.states.probes.get() {
            probes.release_program_mics().await;
        }
    }

    /// Makes `registry` the live catalog and publishes it to watchers. Runs that
    /// are already in progress keep their definition and run to the end.
    pub fn replace_registry(&self, registry: MacroRegistry) {
        let runs = self.inner.lock_runs();
        let live = self.inner.lock_live();
        // A steps run ends when its button is deleted or its steps are changed.
        for run in runs
            .iter()
            .filter(|run| run.state == MacroRunState::Running as i32)
        {
            let Some((plan_steps, plan_on_fail)) =
                live.get(&run.run_id).and_then(|entry| entry.plan.as_ref())
            else {
                continue;
            };
            let same = registry.get(&run.macro_id).is_some_and(|definition| {
                definition.kind == MacroKind::Steps
                    && &definition.steps == plan_steps
                    && definition.if_a_step_fails == *plan_on_fail
            });
            if let Some(stop) = live
                .get(&run.run_id)
                .and_then(|entry| entry.stop.as_ref())
                .filter(|_| !same)
            {
                stop.notify_one();
            }
        }
        drop(live);
        *self
            .inner
            .registry
            .write()
            .unwrap_or_else(PoisonError::into_inner) = registry;
        self.inner.publish(&runs);
        self.poke_states();
    }

    /// Makes the PC's sound the one that the volume steps set and read. Call it once.
    pub fn watch_sound(&self, sound: Arc<dyn LevelTools>) {
        let _ = self.inner.states.sound.set(sound);
    }

    /// Whether the volume steps have a sound to set and read. A question for the hosts' tests and
    /// for a check of the wiring; nothing else depends on it.
    #[doc(hidden)]
    pub fn has_sound(&self) -> bool {
        self.inner.states.sound.get().is_some()
    }

    /// Makes the programs that the keys steps look at the ones a test gives. Call it once.
    #[cfg(test)]
    pub(crate) fn watch_program_look(&self, look: Arc<dyn ProgramLook>) {
        let _ = self.inner.states.looks.set(look);
    }

    /// The turns of the presses, for a test that holds one.
    #[cfg(test)]
    pub(crate) fn turns_for_tests(&self) -> Turns {
        Arc::clone(&self.inner.turns)
    }

    pub fn subscribe(&self) -> watch::Receiver<MacroList> {
        self.inner.tx.subscribe()
    }

    pub fn run(
        &self,
        macro_id: &str,
        confirm_acknowledged: bool,
    ) -> Result<MacroRunAck, MacroError> {
        let definition = self
            .inner
            .read_registry()
            .get(macro_id)
            .cloned()
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
        definition.check_allowed()?;
        // A switch that is on does its press for off, when it has one.
        let on = self.inner.lock_keeper().state_of(macro_id) == SwitchState::On;
        self.start(definition, on, confirm_acknowledged, None, false)
    }

    /// Runs button `macro_id` as a phone or the window asks: the same as `run`, and a
    /// button of several steps starts at its step `from_step` (counted from 1; 0 and 1 are
    /// the first). Every step is checked first, also from a later step; a step that cannot
    /// work refuses the run with `NotReady`, and nothing has happened then. The button is
    /// read again after the checks: a change made meanwhile is checked once more, and a
    /// second change is `Busy`; a button that is gone is `NotFound`.
    pub async fn run_checked(
        &self,
        macro_id: &str,
        confirm_acknowledged: bool,
        from_step: u32,
    ) -> Result<MacroRunAck, MacroError> {
        let first = self.stored(macro_id)?;
        first.check_allowed()?;
        if first.kind != MacroKind::Steps {
            return self.run(macro_id, confirm_acknowledged);
        }
        if first.confirm && !confirm_acknowledged {
            return Err(MacroError::ConfirmRequired);
        }
        steps_run::check(&self.inner, &first, false).await?;
        let second = self.stored(macro_id)?;
        let checked = if same_steps(&first, &second) {
            first
        } else {
            steps_run::check(&self.inner, &second, false).await?;
            let third = self.stored(macro_id)?;
            if !same_steps(&second, &third) {
                return Err(MacroError::Busy);
            }
            second
        };
        if checked.confirm && !confirm_acknowledged {
            return Err(MacroError::ConfirmRequired);
        }
        let from = start_index(from_step, checked.steps.len())?;
        self.start(checked, false, confirm_acknowledged, Some(from), false)
    }

    /// Runs a button of several steps as a try: the definition is checked as a stored one
    /// is, but nothing is stored. Keys without a program are not pressed here, so those
    /// steps are skipped. The run is listed as any run is.
    pub async fn try_steps(
        &self,
        definition: MacroDefinition,
        confirm_acknowledged: bool,
    ) -> Result<MacroRunAck, MacroError> {
        MacroRegistry::from_definitions(vec![definition.clone()])?;
        definition.check_allowed()?;
        if definition.kind != MacroKind::Steps {
            return Err(MacroError::InvalidConfig(STEPS_ONLY_TRY.to_string()));
        }
        if definition.confirm && !confirm_acknowledged {
            return Err(MacroError::ConfirmRequired);
        }
        steps_run::check(&self.inner, &definition, true).await?;
        self.start(definition, false, confirm_acknowledged, Some(0), true)
    }

    /// The stored button `macro_id`, or `NotFound`.
    fn stored(&self, macro_id: &str) -> Result<MacroDefinition, MacroError> {
        self.inner
            .read_registry()
            .get(macro_id)
            .cloned()
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))
    }

    /// Runs a button that is not stored: the try of a button before it is added.
    /// The definition is checked as a stored one is checked, and nothing is
    /// written or added to the catalog; the run itself is reported as any run is.
    pub fn run_unstored(
        &self,
        definition: MacroDefinition,
        confirm_acknowledged: bool,
    ) -> Result<MacroRunAck, MacroError> {
        MacroRegistry::from_definitions(vec![definition.clone()])?;
        definition.check_allowed()?;
        self.start(definition, false, confirm_acknowledged, None, false)
    }

    /// Starts the run of `definition`; `on` is whether its switch is on. A button of
    /// several steps starts only with `from` (its checks made by `run_checked`), at that
    /// step, counted from 0.
    fn start(
        &self,
        definition: MacroDefinition,
        on: bool,
        confirm_acknowledged: bool,
        from: Option<usize>,
        trying: bool,
    ) -> Result<MacroRunAck, MacroError> {
        definition.check_allowed()?;
        if definition.kind == MacroKind::Steps && from.is_none() {
            return Err(MacroError::InvalidConfig(STEPS_NOT_STARTED.to_string()));
        }
        let from = from.unwrap_or(0);
        if definition.kind == MacroKind::Level {
            return Err(MacroError::InvalidConfig(LEVEL_NOT_RUN.to_string()));
        }
        if definition.kind == MacroKind::Few {
            return Err(MacroError::InvalidConfig(FEW_NOT_RUN.to_string()));
        }
        if matches!(definition.kind, MacroKind::Music | MacroKind::Limits) {
            return Err(MacroError::InvalidConfig(TILE_NOT_RUN.to_string()));
        }
        if definition.kind == MacroKind::Timer {
            return Err(MacroError::InvalidConfig(TIMER_NOT_RUN.to_string()));
        }
        if definition.kind == MacroKind::Talk {
            return Err(MacroError::InvalidConfig(TALK_NOT_RUN.to_string()));
        }
        if definition.kind == MacroKind::Info {
            return Err(MacroError::InvalidConfig(INFO_NOT_RUN.to_string()));
        }
        let definition = definition.press_now(on);
        let steps_run = definition.kind == MacroKind::Steps;
        let for_off = on
            && definition
                .switch
                .as_ref()
                .is_some_and(|switch| switch.off_press.is_some());

        if definition.confirm && !confirm_acknowledged {
            return Err(MacroError::ConfirmRequired);
        }

        if tokio::runtime::Handle::try_current().is_err() {
            return Err(MacroError::Internal(
                "macro runner requires a tokio runtime".to_string(),
            ));
        }

        let run_id = uuid::Uuid::new_v4().to_string();
        let started_at_ms = now_ms();

        // A program stays open as long as its user likes, and a mute is needed
        // at once: neither takes one of the places for runs that are together.
        // A file that is opened is left open like a program; one that runs quietly is a script's run.
        let quiet = definition.kind == MacroKind::Open && definition.quiet;
        let counts = match definition.kind {
            MacroKind::Command | MacroKind::Mic | MacroKind::Sound => false,
            MacroKind::Open => quiet,
            _ => true,
        };
        let stop = (matches!(definition.kind, MacroKind::Script | MacroKind::Steps) || quiet)
            .then(|| Arc::new(Notify::new()));
        {
            let mut runs = self.inner.lock_runs();
            let mut live = self.inner.lock_live();
            // The same press twice at once is refused; a press for off may run beside the press for on.
            let same_press_running = runs.iter().any(|run| {
                run.macro_id == definition.id
                    && run.state == MacroRunState::Running as i32
                    && live
                        .get(&run.run_id)
                        .is_none_or(|running| running.for_off == for_off)
            });
            let counted_for = *self
                .inner
                .counted_for
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let active = live
                .values()
                .filter(|run| run.counts && run.since.elapsed() < counted_for)
                .count();
            if same_press_running || (counts && active >= self.inner.settings.max_concurrent) {
                return Err(MacroError::Busy);
            }
            live.insert(
                run_id.clone(),
                Live {
                    counts,
                    for_off,
                    since: Instant::now(),
                    stop: stop.clone(),
                    pid: None,
                    plan: steps_run.then(|| (definition.steps.clone(), definition.if_a_step_fails)),
                },
            );

            runs.insert(
                0,
                MacroRun {
                    run_id: run_id.clone(),
                    macro_id: definition.id.clone(),
                    macro_label: definition.label.clone(),
                    state: MacroRunState::Running as i32,
                    exit_code: None,
                    started_at_ms,
                    finished_at_ms: 0,
                    output_tail: String::new(),
                    error: String::new(),
                    stopped: false,
                    fault: RunFault::Unspecified as i32,
                    needs: String::new(),
                    steps: if steps_run {
                        steps_of_run(&definition.steps, from)
                    } else {
                        Vec::new()
                    },
                },
            );
            truncate_runs(&mut runs, self.inner.settings.max_recent_runs);
            self.inner.publish(&runs);
        }

        tracing::info!(
            macro_id = %definition.id,
            kind = definition.kind.as_str(),
            run_id = %run_id,
            "macro run started"
        );

        let inner = Arc::clone(&self.inner);
        let task_run_id = run_id.clone();
        if steps_run {
            let stop = stop.unwrap_or_default();
            tokio::spawn(async move {
                steps_run::execute(inner, definition, task_run_id, from, stop, trying).await;
            });
        } else {
            tokio::spawn(async move {
                execute_run(inner, definition, task_run_id, stop).await;
            });
        }

        Ok(MacroRunAck { run_id })
    }

    /// Ends the running script of button `macro_id`, as a person asked. Nothing
    /// to end is no error.
    pub fn stop(&self, macro_id: &str) -> Result<(), MacroError> {
        if self.inner.read_registry().get(macro_id).is_none() {
            return Err(MacroError::NotFound(macro_id.to_string()));
        }
        let runs = self.inner.lock_runs();
        let live = self.inner.lock_live();
        if let Some(stop) = stopper(&runs, &live, macro_id) {
            // Kept until the run is waiting for it, if it is not there yet.
            stop.notify_one();
        }
        Ok(())
    }

    /// Ends the script that run `run_id` is, as a person asked. A button that is
    /// not stored has no id the registry knows, so its try is ended by its run;
    /// a run that is not a script, or has ended, is left alone.
    pub fn stop_run(&self, run_id: &str) {
        let live = self.inner.lock_live();
        if let Some(stop) = live.get(run_id).and_then(|run| run.stop.as_ref()) {
            // Kept until the run is waiting for it, if it is not there yet.
            stop.notify_one();
        }
    }

    /// Whether a run of button `macro_id` is going that [`stop`](Self::stop)
    /// would end: a script's.
    pub fn stoppable(&self, macro_id: &str) -> bool {
        let runs = self.inner.lock_runs();
        let live = self.inner.lock_live();
        stopper(&runs, &live, macro_id).is_some()
    }

    /// Whether a keys button presses its keys in a program.
    pub fn goes_to_program(&self, macro_id: &str) -> bool {
        self.inner
            .read_registry()
            .get(macro_id)
            .is_some_and(|definition| definition.to.is_some())
    }

    /// The keys of a button that holds them.
    pub fn held_keys(&self, macro_id: &str) -> Result<(Vec<Modifier>, String), MacroError> {
        let registry = self.inner.read_registry();
        let definition = registry
            .get(macro_id)
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))?;
        definition.check_allowed()?;
        definition
            .hold
            .then(|| chord_from_keys(&definition.keys))
            .flatten()
            .map(|(modifiers, key)| (modifiers, key.to_string()))
            .ok_or_else(|| MacroError::NotFound(macro_id.to_string()))
    }

    /// Holds the keys of a keys button that goes to a program, in that program,
    /// until the returned value is dropped. See `program_keys`.
    pub async fn hold_in_program(
        &self,
        macro_id: &str,
        times: HoldTimes,
    ) -> Result<Box<dyn Holding>, Failure> {
        let definition = self
            .inner
            .read_registry()
            .get(macro_id)
            .cloned()
            .ok_or(Failure::Press)?;
        if !definition.allowed {
            return Err(Failure::NotAllowed);
        }
        let (modifiers, key) = chord_from_keys(&definition.keys).ok_or(Failure::Press)?;
        let to = definition.to.as_ref().ok_or(Failure::Press)?;
        let held = press_in_program(
            self.inner.actions.as_ref(),
            self.inner.turns.clone(),
            to,
            &modifiers,
            key,
            Some(times),
        )
        .await?;
        held.map(|hold| Box::new(hold) as Box<dyn Holding>)
            .ok_or(Failure::Press)
    }

    /// What the last reading said of the microphone of the program `to`, as the
    /// window shows it: `OfMic::Not` when the program is not recording, None when
    /// no reading has come yet. Not sent to phones.
    pub fn program_mic_now(&self, to: &KeysTo) -> Option<OfMic> {
        self.inner
            .states
            .mic_of
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(to.command.clone(), to.args.clone()))
            .copied()
    }

    /// Counts a running script among the runs that may be together for `time`
    /// instead of a minute. For tests.
    pub fn count_scripts_for(&self, time: Duration) {
        *self
            .inner
            .counted_for
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = time;
    }
}

/// Who to tell to end the running script of button `macro_id`.
fn stopper<'a>(
    runs: &[MacroRun],
    live: &'a HashMap<String, Live>,
    macro_id: &str,
) -> Option<&'a Arc<Notify>> {
    runs.iter()
        .filter(|run| run.macro_id == macro_id && run.state == MacroRunState::Running as i32)
        .find_map(|run| live.get(&run.run_id)?.stop.as_ref())
}

/// The steps of a run as it starts: the names of all of them, the ones before `from` skipped
/// with the reason that they are not run again, the others waiting.
fn steps_of_run(steps: &[Step], from: usize) -> Vec<deck_protocol::RunStep> {
    steps
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let before = index < from;
            deck_protocol::RunStep {
                name: steps::name_of(step),
                state: if before {
                    deck_protocol::RunStepState::Skipped as i32
                } else {
                    deck_protocol::RunStepState::Waiting as i32
                },
                reason: if before {
                    steps::NOT_RUN_AGAIN.to_string()
                } else {
                    String::new()
                },
            }
        })
        .collect()
}

/// Whether two stored versions of a button have the same steps and the same failure choice.
fn same_steps(first: &MacroDefinition, second: &MacroDefinition) -> bool {
    first.steps == second.steps && first.if_a_step_fails == second.if_a_step_fails
}

/// The step a run starts at, counted from 0, for `from_step` counted from 1 (0 and 1: the first).
fn start_index(from_step: u32, count: usize) -> Result<usize, MacroError> {
    match from_step {
        0 | 1 => Ok(0),
        number if (number as usize) <= count => Ok(number as usize - 1),
        _ => Err(MacroError::InvalidStep(
            "Not a step of this button.".to_string(),
        )),
    }
}

/// Keeps the `max_recent_runs` runs that ended last, and every run that has not
/// ended. A program closed after hours is the newest end, however old its start.
fn truncate_runs(runs: &mut Vec<MacroRun>, max_recent_runs: usize) {
    let ended = |run: &MacroRun| run.state != MacroRunState::Running as i32;
    while runs.iter().filter(|run| ended(run)).count() > max_recent_runs {
        // The list is newest start first: of two that ended together, the older goes.
        let Some((index, _)) = runs
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, run)| ended(run))
            .min_by_key(|(_, run)| run.finished_at_ms)
        else {
            break;
        };
        runs.remove(index);
    }
}

struct RunOutcome {
    state: MacroRunState,
    exit_code: Option<i32>,
    output_tail: String,
    error: String,
    fault: RunFault,
    needs: String,
}

impl RunOutcome {
    /// A person ended it.
    fn stopped(output_tail: String) -> Self {
        Self {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail,
            error: STOPPED.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        }
    }
}

async fn execute_run(
    inner: Arc<Inner>,
    definition: MacroDefinition,
    run_id: String,
    stop: Option<Arc<Notify>>,
) {
    let outcome = match definition.kind {
        MacroKind::Command => {
            // On Windows an older button of a script or a shortcut is opened as a double click
            // does; one with environment variables of its own is started as before.
            match open::old_file(&definition.command, &definition.args)
                .filter(|_| cfg!(windows) && definition.env.is_empty())
            {
                Some(file) => run_system(file).await,
                None => run_program(&definition, &inner, &run_id).await,
            }
        }
        MacroKind::Open => {
            let stop = stop.unwrap_or_default();
            run_open(&inner, &definition, &run_id, &stop).await
        }
        MacroKind::Hotkey => run_hotkey(&inner, &definition).await,
        MacroKind::Url => run_url(&inner, &definition).await,
        MacroKind::Script => {
            let stop = stop.unwrap_or_default();
            run_script(&inner, &definition, &run_id, &stop).await
        }
        MacroKind::Mic | MacroKind::Sound => run_mute(&inner, &definition).await,
        MacroKind::Lock | MacroKind::Sleep => run_power(&inner, &definition).await,
        // A level is turned, not run: `start` refuses it before a run begins.
        MacroKind::Level => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: LEVEL_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // An output is chosen, not run: `start` refuses it before a run begins.
        MacroKind::Few => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: FEW_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // A tile only shows: `start` refuses it before a run begins.
        MacroKind::Music | MacroKind::Limits => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: TILE_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        MacroKind::Timer => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: TIMER_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // A talk button is held: `start` refuses it before a run begins.
        MacroKind::Talk => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: TALK_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // An info tile only shows: `start` refuses it before a run begins.
        MacroKind::Info => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: INFO_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // An app button runs through its program's link (the router), never here.
        MacroKind::App => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: APP_NOT_RUN.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        // A button of several steps is started by `steps_run`, never here.
        MacroKind::Steps => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: STEPS_CHECKED.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
    };
    // What the press changed is read before the run is said to have ended, so
    // that both are told together.
    let reading = match shows(&definition) {
        Some(_) if inner.watched() => inner.read_states(Some(&definition.id)).await,
        _ => None,
    };
    finish_run(&inner, &run_id, outcome, reading);
    // A check of the button that was pressed is asked at once, not at its next time.
    if inner.watched() {
        inner.ask_checks(Some(&definition.id));
    }
    // Keys and scripts take a moment to change what they change.
    inner.states.poke.notify_one();
}

/// Locks the PC, or puts it to sleep. The backend blocks, so it runs on a
/// blocking thread. A refusal is reported with the power error's own plain words.
async fn run_power(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let action = match definition.kind {
        MacroKind::Lock => PowerAction::Lock,
        _ => PowerAction::Suspend,
    };
    let actions = Arc::clone(&inner.actions);
    let result = match tokio::task::spawn_blocking(move || actions.power(action)).await {
        Ok(result) => result,
        Err(_) => Err(PowerError::Failed),
    };
    match result {
        Ok(()) => RunOutcome {
            state: MacroRunState::Succeeded,
            exit_code: None,
            output_tail: String::new(),
            error: String::new(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        Err(error) => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: error.to_string(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
    }
}

/// Mutes or unmutes the device of a mic or sound button, or the recordings of
/// the one program that a mic button is for.
async fn run_mute(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let side = match definition.kind {
        MacroKind::Mic => Side::Mic,
        _ => Side::Sound,
    };
    let worked = match (inner.states.probes.get(), &definition.of) {
        (Some(probes), Some(of)) => {
            probes
                .toggle_program_mic((of.command.clone(), of.args.clone()))
                .await
        }
        (Some(probes), None) => probes.toggle_mute(side, definition.device.clone()).await,
        (None, _) => false,
    };
    RunOutcome {
        state: if worked {
            MacroRunState::Succeeded
        } else {
            MacroRunState::Failed
        },
        exit_code: None,
        output_tail: String::new(),
        error: if worked {
            String::new()
        } else {
            MUTE_FAILED.to_string()
        },
        fault: RunFault::Unspecified,
        needs: String::new(),
    }
}

/// The limit of a script: only one that is written in `macros.toml`.
fn script_limit(timeout_secs: u64) -> Option<Duration> {
    (timeout_secs != 0).then(|| Duration::from_secs(timeout_secs))
}

/// The limit of a program: a written one, other than the thirty seconds that
/// say nothing for a program.
fn program_limit(timeout_secs: u64) -> Option<Duration> {
    script_limit(timeout_secs).filter(|limit| limit.as_secs() != PROGRAM_UNSET_SECS)
}

/// The AppImage's variables that are in this app's environment only because it
/// runs from `appdir`: none unless `exe` lies inside it.
fn appimage_variables(exe: Option<&Path>, appdir: Option<&Path>) -> &'static [&'static str] {
    match (exe, appdir) {
        (Some(exe), Some(appdir)) if !appdir.as_os_str().is_empty() && exe.starts_with(appdir) => {
            &APPIMAGE_VARIABLES
        }
        _ => &[],
    }
}

/// The AppImage's variables this app must not pass on to a program it starts.
pub(crate) fn variables_not_passed_on() -> &'static [&'static str] {
    let exe = std::env::current_exe().ok();
    let appdir = std::env::var_os("APPDIR").map(PathBuf::from);
    appimage_variables(exe.as_deref(), appdir.as_deref())
}

/// The environment the PC had, with the button's own values on top. The programs of the
/// buttons and the player of a timer's sound get it alike.
pub(crate) fn set_environment(command: &mut Command, env: &BTreeMap<String, String>) {
    for name in variables_not_passed_on() {
        command.env_remove(name);
    }
    command.envs(env);
}

/// Whether the end of `command` says nothing about how it went: Windows'
/// `explorer`, which opens a folder, a file or a shortcut, ends with code 1
/// even when it did.
fn exit_says_nothing(command: &str, windows: bool) -> bool {
    let name = command.rsplit(['/', '\\']).next().unwrap_or_default();
    windows && (name.eq_ignore_ascii_case("explorer.exe") || name.eq_ignore_ascii_case("explorer"))
}

/// Windows' "needs an administrator" (error 740): Rust does not call it a permission error.
const ELEVATION_REQUIRED: i32 = 740;

/// Whether a start failed because the program asks for an administrator, which this PC refuses.
pub(crate) fn needs_administrator(code: Option<i32>, windows: bool) -> bool {
    windows && code == Some(ELEVATION_REQUIRED)
}

/// Why a program did not start: its folder, its file or program is gone, or this PC does not let it start.
pub(crate) fn fault_of_start(
    error: &std::io::Error,
    program: &str,
    cwd: Option<&Path>,
    windows: bool,
) -> RunFault {
    use std::io::ErrorKind;
    if cwd.is_some_and(|cwd| !cwd.is_dir()) {
        return RunFault::FolderGone;
    }
    if needs_administrator(error.raw_os_error(), windows) {
        return RunFault::NotAllowed;
    }
    match error.kind() {
        ErrorKind::NotFound if program.contains(['/', '\\']) => RunFault::FileGone,
        ErrorKind::NotFound => RunFault::NoProgram,
        ErrorKind::PermissionDenied => RunFault::NotAllowed,
        _ => RunFault::Unspecified,
    }
}

/// Whether an argument of the opener is a plain absolute path, the kind that is a file or a folder: not an
/// address, a settings page, a shell name or a switch with a path (`/select,...`).
pub(crate) fn plain_absolute_path(path: &str, windows: bool) -> bool {
    if path.contains(',') {
        return false;
    }
    let bytes = path.as_bytes();
    if windows {
        let drive = bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && matches!(bytes[2], b'\\' | b'/');
        return drive || path.starts_with(r"\\");
    }
    path.starts_with('/') && !path.contains("://")
}

/// Whether the opener is given a file or folder that is gone. Only `Ok(false)` says so: an error, such as a
/// share that does not answer, leaves the start to the opener as before.
pub(crate) async fn opener_target_gone(definition: &MacroDefinition) -> bool {
    if definition.command != crate::programs::OPENER {
        return false;
    }
    let Some(path) = definition.args.first() else {
        return false;
    };
    if !plain_absolute_path(path, cfg!(windows)) {
        return false;
    }
    is_gone(path).await
}

/// Only a sure "no": a share that does not answer is left to whatever opens it.
async fn is_gone(path: &str) -> bool {
    matches!(tokio::fs::try_exists(path).await, Ok(false))
}

/// The folder a file stands in, which is the working folder of what opens it.
fn folder_of(file: &str) -> &Path {
    let file = Path::new(file);
    file.parent().unwrap_or(file)
}

/// Opens the file of an "Open" button as a double click does, or runs it quietly.
async fn run_open(
    inner: &Inner,
    definition: &MacroDefinition,
    run_id: &str,
    stop: &Notify,
) -> RunOutcome {
    if !open::absolute_here(&definition.file, cfg!(windows)) || is_gone(&definition.file).await {
        return not_opened(RunFault::FileGone, "", FILE_GONE);
    }
    let file = PathBuf::from(&definition.file);
    let quiet = definition.quiet;
    let plan =
        tokio::task::spawn_blocking(move || open::plan(&file, quiet, cfg!(windows), &find_on_path))
            .await;
    match plan {
        Ok(Plan::Start { command, args }) => {
            let mut press = definition.clone();
            press.kind = MacroKind::Command;
            press.command = command;
            press.args = args;
            press.cwd = Some(folder_of(&definition.file).to_string_lossy().into_owned());
            run_program(&press, inner, run_id).await
        }
        Ok(Plan::System) => run_system(&definition.file).await,
        Ok(Plan::Quiet(argv)) => run_quiet(inner, definition, &argv, stop).await,
        Ok(Plan::No(refused)) => not_opened(refused.fault, refused.needs, refused.words),
        Err(_) => not_opened(RunFault::Unspecified, "", NOT_OPENED),
    }
}

fn not_opened(fault: RunFault, needs: &str, words: &str) -> RunOutcome {
    RunOutcome {
        state: MacroRunState::Failed,
        exit_code: None,
        output_tail: String::new(),
        error: words.to_string(),
        fault,
        needs: needs.to_string(),
    }
}

/// Gives a file to Windows, which opens it as a double click does; the run is over at once.
async fn run_system(file: &str) -> RunOutcome {
    if is_gone(file).await {
        return not_opened(RunFault::FileGone, "", FILE_GONE);
    }
    let (file, folder) = (file.to_string(), folder_of(file).to_path_buf());
    match tokio::task::spawn_blocking(move || open::system_open(&file, &folder)).await {
        Ok(Ok(())) => RunOutcome {
            state: MacroRunState::Succeeded,
            error: String::new(),
            ..not_opened(RunFault::Unspecified, "", "")
        },
        Ok(Err(fault)) => {
            let words = match fault {
                RunFault::FileGone => FILE_GONE,
                RunFault::FolderGone => "The folder is gone.",
                RunFault::NotAllowed => "This PC did not allow it.",
                RunFault::NoProgram => "No program on this PC opens this file.",
                _ => NOT_OPENED,
            };
            not_opened(fault, "", words)
        }
        Err(_) => not_opened(RunFault::Unspecified, "", NOT_OPENED),
    }
}

/// Runs the file of an "Open" button the way a script runs: no window, its limit, its last lines,
/// Stop.
async fn run_quiet(
    inner: &Inner,
    definition: &MacroDefinition,
    argv: &[String],
    stop: &Notify,
) -> RunOutcome {
    let Some((program, args)) = argv.split_first() else {
        return not_opened(RunFault::Unspecified, "", NOT_OPENED);
    };
    let folder = folder_of(&definition.file);
    let mut command = Command::new(program);
    command.args(args).current_dir(folder);
    set_environment(&mut command, &BTreeMap::new());
    let limit = script_limit(definition.timeout_secs);
    let finished = script_run::run(
        command,
        Path::new(&definition.file),
        limit,
        stop,
        inner.settings.output_tail_bytes,
    )
    .await;
    match finished {
        Ok(mut finished) => {
            // What runs a script names it in its errors, and a device is never told the path.
            let file = Path::new(&definition.file);
            if let Some(name) = file.file_name() {
                finished.output = finished
                    .output
                    .replace(&definition.file, &name.to_string_lossy());
            }
            script_outcome(finished, definition.timeout_secs)
        }
        Err(error) => {
            let fault = fault_of_start(&error, program, Some(folder), cfg!(windows));
            not_opened(fault, "", &format!("failed to start process: {error}"))
        }
    }
}

/// Opens a program and waits until it is closed. It is its own from the start:
/// nothing of this app's is tied to it, so quitting or updating the app leaves
/// it open. Its process's id is kept for the run, and the processes are read
/// at once.
async fn run_program(definition: &MacroDefinition, inner: &Inner, run_id: &str) -> RunOutcome {
    let ended_as = |state, exit_code, error: String| RunOutcome {
        state,
        exit_code,
        output_tail: String::new(),
        error,
        fault: RunFault::Unspecified,
        needs: String::new(),
    };
    // The opener of a file or folder: a file or shortcut that is gone is not opened at all.
    if opener_target_gone(definition).await {
        return RunOutcome {
            fault: RunFault::FileGone,
            ..ended_as(MacroRunState::Failed, None, FILE_GONE.to_string())
        };
    }
    let mut command = Command::new(&definition.command);
    command
        .args(&definition.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(cwd) = &definition.cwd {
        command.current_dir(cwd);
    }
    set_environment(&mut command, &definition.env);
    detach(&mut command);

    let opened = tokio::time::Instant::now();
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let fault = fault_of_start(
                &error,
                &definition.command,
                definition.cwd.as_deref().map(Path::new),
                cfg!(windows),
            );
            let error = format!("failed to start process: {error}");
            return RunOutcome {
                fault,
                ..ended_as(MacroRunState::Failed, None, error)
            };
        }
    };
    let pid = child.id();
    inner.keep_run_pid(run_id, pid);
    // Read the processes right after a press, not at the next second.
    inner.states.poke.notify_one();
    if definition.switch.is_some() {
        return press_done_within_a_second(child, pid, definition, opened).await;
    }
    let waited = match program_limit(definition.timeout_secs) {
        None => child.wait().await,
        Some(limit) => match tokio::time::timeout(limit, child.wait()).await {
            Ok(waited) => waited,
            Err(_) => {
                terminate_process_tree(&mut child, pid).await;
                let error = format!("timed out after {} seconds", limit.as_secs());
                return ended_as(MacroRunState::TimedOut, None, error);
            }
        },
    };
    match waited {
        Ok(status)
            if status.success()
                || opened.elapsed() >= OPENED_AFTER
                || exit_says_nothing(&definition.command, cfg!(windows)) =>
        {
            ended_as(MacroRunState::Succeeded, status.code(), String::new())
        }
        Ok(status) => {
            let error = match status.code() {
                Some(code) => format!("exited with code {code}"),
                None => "process terminated by signal".to_string(),
            };
            RunOutcome {
                fault: RunFault::EndedBadly,
                ..ended_as(MacroRunState::Failed, status.code(), error)
            }
        }
        Err(error) => {
            let error = format!("failed to wait for process: {error}");
            ended_as(MacroRunState::Failed, None, error)
        }
    }
}

/// How long the press of a switch that opens a program takes when the program
/// is still open: the press is done after this long, and the program stays open.
const SWITCH_PRESS_DONE: Duration = Duration::from_secs(1);

/// The press of a switch that opens a program is done once the program has
/// ended well, or with an error before [`SWITCH_PRESS_DONE`]; one that is still
/// open then is left open, with its written limit, and waited for in the
/// background so that no zombie stays.
async fn press_done_within_a_second(
    mut child: Child,
    pid: Option<u32>,
    definition: &MacroDefinition,
    opened: tokio::time::Instant,
) -> RunOutcome {
    let waited = tokio::time::timeout(SWITCH_PRESS_DONE, child.wait()).await;
    match waited {
        Ok(Ok(status))
            if status.success() || exit_says_nothing(&definition.command, cfg!(windows)) =>
        {
            RunOutcome {
                state: MacroRunState::Succeeded,
                exit_code: status.code(),
                output_tail: String::new(),
                error: String::new(),
                fault: RunFault::Unspecified,
                needs: String::new(),
            }
        }
        Ok(Ok(status)) => {
            let error = match status.code() {
                Some(code) => format!("exited with code {code}"),
                None => "process terminated by signal".to_string(),
            };
            RunOutcome {
                state: MacroRunState::Failed,
                exit_code: status.code(),
                output_tail: String::new(),
                error,
                fault: RunFault::EndedBadly,
                needs: String::new(),
            }
        }
        Ok(Err(error)) => RunOutcome {
            state: MacroRunState::Failed,
            exit_code: None,
            output_tail: String::new(),
            error: format!("failed to wait for process: {error}"),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        Err(_) => {
            let limit = program_limit(definition.timeout_secs)
                .map(|limit| limit.saturating_sub(opened.elapsed()));
            tokio::spawn(async move { wait_for_left_open(child, pid, limit).await });
            RunOutcome {
                state: MacroRunState::Succeeded,
                exit_code: None,
                output_tail: String::new(),
                error: String::new(),
                fault: RunFault::Unspecified,
                needs: String::new(),
            }
        }
    }
}

/// Waits for a program that a press left open: until it is closed, or until its
/// written limit has passed, when its tree is ended. Nobody is told.
async fn wait_for_left_open(mut child: Child, pid: Option<u32>, limit: Option<Duration>) {
    match limit {
        None => {
            let _ = child.wait().await;
        }
        Some(limit) => {
            if tokio::time::timeout(limit, child.wait()).await.is_err() {
                terminate_process_tree(&mut child, pid).await;
            }
        }
    }
}

/// The file that holds a script's text, and the command that runs it. Both
/// a script button and a check run their script this way.
pub(crate) fn script_process(
    interpreter: Interpreter,
    text: &str,
    run_id: &str,
) -> Result<(ScriptFile, Command), &'static str> {
    let path = script_path(&std::env::temp_dir(), run_id, interpreter, text);
    let argv = script_command(
        interpreter,
        cfg!(windows),
        &path.to_string_lossy(),
        &find_on_path,
    )
    .ok_or(INTERPRETER_NOT_FOUND)?;
    let script_file = ScriptFile::create(path, text).map_err(|_| SCRIPT_FILE_FAILED)?;
    let (program, args) = argv.split_first().ok_or(INTERPRETER_NOT_FOUND)?;
    let mut command = Command::new(program);
    command.args(args);
    set_environment(&mut command, &BTreeMap::new());
    Ok((script_file, command))
}

/// Whether the script of a check ends well (on), ends with an error (off), or
/// does not start, or does not end within its time (unknown). Its text and what
/// it prints are never kept or sent.
async fn check_says_on(interpreter: Interpreter, text: &str) -> Option<bool> {
    let run_id = uuid::Uuid::new_v4().to_string();
    let (script_file, command) = script_process(interpreter, text, &run_id).ok()?;
    let finished = script_run::run(
        command,
        script_file.path(),
        Some(CHECK_LIMIT),
        &Notify::new(),
        0,
    )
    .await
    .ok()?;
    drop(script_file);
    match finished.ended {
        Ended::ByItself(Ok(status)) => Some(status.success()),
        Ended::ByItself(Err(_)) | Ended::Stopped | Ended::TookTooLong => None,
    }
}

async fn run_script(
    inner: &Inner,
    definition: &MacroDefinition,
    run_id: &str,
    stop: &Notify,
) -> RunOutcome {
    let failed = |error: String| RunOutcome {
        state: MacroRunState::Failed,
        exit_code: None,
        output_tail: String::new(),
        error,
        fault: RunFault::Unspecified,
        needs: String::new(),
    };
    let Some(interpreter) = definition.interpreter else {
        return failed(INTERPRETER_NOT_FOUND.to_string());
    };
    let (script_file, command) = match script_process(interpreter, &definition.script, run_id) {
        Ok(process) => process,
        Err(error) => {
            let missing = error == INTERPRETER_NOT_FOUND;
            return RunOutcome {
                fault: if missing {
                    RunFault::NoInterpreter
                } else {
                    RunFault::Unspecified
                },
                needs: if missing {
                    interpreter.plain_name().to_string()
                } else {
                    String::new()
                },
                ..failed(error.to_string())
            };
        }
    };
    let limit = script_limit(definition.timeout_secs);
    let finished = script_run::run(
        command,
        script_file.path(),
        limit,
        stop,
        inner.settings.output_tail_bytes,
    )
    .await;
    drop(script_file);
    let finished = match finished {
        Ok(finished) => finished,
        Err(error) => {
            let missing = error.kind() == std::io::ErrorKind::NotFound;
            return RunOutcome {
                fault: if missing {
                    RunFault::NoInterpreter
                } else {
                    RunFault::Unspecified
                },
                needs: if missing {
                    interpreter.plain_name().to_string()
                } else {
                    String::new()
                },
                ..failed(format!("failed to start process: {error}"))
            };
        }
    };
    script_outcome(finished, definition.timeout_secs)
}

/// How a run without a window ended.
fn script_outcome(finished: script_run::Finished, timeout_secs: u64) -> RunOutcome {
    let output_tail = finished.output;
    let ended = |state, exit_code, error: String| RunOutcome {
        state,
        exit_code,
        output_tail: output_tail.clone(),
        error,
        fault: RunFault::Unspecified,
        needs: String::new(),
    };
    match finished.ended {
        Ended::Stopped => RunOutcome::stopped(output_tail),
        Ended::TookTooLong => ended(
            MacroRunState::TimedOut,
            None,
            format!("timed out after {timeout_secs} seconds"),
        ),
        Ended::ByItself(Err(error)) => ended(
            MacroRunState::Failed,
            None,
            format!("failed to wait for process: {error}"),
        ),
        Ended::ByItself(Ok(status)) => match status.code() {
            Some(0) => ended(MacroRunState::Succeeded, Some(0), String::new()),
            Some(code) => RunOutcome {
                fault: RunFault::EndedBadly,
                ..ended(
                    MacroRunState::Failed,
                    Some(code),
                    format!("exited with code {code}"),
                )
            },
            None => RunOutcome {
                fault: RunFault::EndedBadly,
                ..ended(
                    MacroRunState::Failed,
                    None,
                    "process terminated by signal".to_string(),
                )
            },
        },
    }
}

/// Presses the keys of a keys button: on this PC as they are, or in the program
/// the button goes to, which is brought forward first. A failure says why, in
/// words that a phone may be given too.
async fn run_hotkey(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let failed = |error: &str| RunOutcome {
        state: MacroRunState::Failed,
        exit_code: None,
        output_tail: String::new(),
        error: error.to_string(),
        fault: RunFault::Unspecified,
        needs: String::new(),
    };
    let Some((modifiers, key)) = chord_from_keys(&definition.keys) else {
        return failed(PRESS_FAILED);
    };
    let pressed = match &definition.to {
        None => inner
            .actions
            .press_chord(&modifiers, key)
            .map_err(|_| Failure::Press),
        Some(to) => press_in_program(
            inner.actions.as_ref(),
            inner.turns.clone(),
            to,
            &modifiers,
            key,
            None,
        )
        .await
        .map(|_| ()),
    };
    match pressed {
        Ok(()) => RunOutcome {
            state: MacroRunState::Succeeded,
            exit_code: None,
            output_tail: format!("Pressed {}", definition.keys.join("+")),
            error: String::new(),
            fault: RunFault::Unspecified,
            needs: String::new(),
        },
        Err(failure) => failed(failure.words()),
    }
}

/// Opens a page with the opener of a website button. True when the opener handed over with
/// success, or is still going on after the hand-over time (a browser that stays open).
pub async fn open_website(actions: &dyn MacroActions, url: &str) -> bool {
    let (program, args) = actions.open_url_command(url);
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    set_environment(&mut command, &BTreeMap::new());
    detach(&mut command);
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    match tokio::time::timeout(OPENER_HANDS_OVER, child.wait()).await {
        Ok(Ok(status)) => status.success(),
        Ok(Err(_)) => false,
        Err(_) => {
            tokio::spawn(async move { child.wait().await });
            true
        }
    }
}

/// Opens a website. The opener, and the browser it may become, is its own from
/// the start, like a program: no limit and no quitting ends it. Nobody knows
/// when a page is closed, so the run is over once the opener has done its part.
async fn run_url(inner: &Inner, definition: &MacroDefinition) -> RunOutcome {
    let failed = |exit_code| RunOutcome {
        state: MacroRunState::Failed,
        exit_code,
        output_tail: String::new(),
        error: OPEN_LINK_FAILED.to_string(),
        fault: RunFault::Unspecified,
        needs: String::new(),
    };
    let Some(host) = url_host(&definition.url) else {
        return failed(None);
    };
    let (program, args) = inner.actions.open_url_command(&definition.url);
    let mut command = Command::new(&program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    set_environment(&mut command, &BTreeMap::new());
    detach(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return RunOutcome {
                fault: fault_of_start(&error, &program, None, cfg!(windows)),
                ..failed(None)
            };
        }
    };
    let exit_code = match tokio::time::timeout(OPENER_HANDS_OVER, child.wait()).await {
        Ok(Ok(status)) if status.success() => Some(0),
        Ok(status) => {
            return RunOutcome {
                fault: RunFault::EndedBadly,
                ..failed(status.ok().and_then(|status| status.code()))
            };
        }
        Err(_) => {
            // Still there: it is left alone, and waited for so that no zombie stays.
            tokio::spawn(async move { child.wait().await });
            None
        }
    };
    RunOutcome {
        state: MacroRunState::Succeeded,
        exit_code,
        output_tail: format!("Opened {host}"),
        error: String::new(),
        fault: RunFault::Unspecified,
        needs: String::new(),
    }
}

fn finish_run(inner: &Inner, run_id: &str, outcome: RunOutcome, reading: Option<Reading>) {
    let RunOutcome {
        state,
        exit_code,
        output_tail,
        error,
        fault,
        needs,
    } = outcome;
    let finished_at_ms = now_ms();
    let stopped = state == MacroRunState::Failed && error == STOPPED;

    let mut runs = inner.lock_runs();
    inner.lock_live().remove(run_id);
    let macro_id = {
        let Some(run) = runs.iter_mut().find(|run| run.run_id == run_id) else {
            return;
        };
        run.state = state as i32;
        run.exit_code = exit_code;
        run.output_tail = output_tail;
        run.error = error;
        run.fault = fault as i32;
        run.needs = needs;
        run.stopped = stopped;
        run.finished_at_ms = finished_at_ms.max(run.started_at_ms);
        run.macro_id.clone()
    };

    let state_name = match state {
        _ if stopped => "STOPPED",
        MacroRunState::Succeeded => "SUCCEEDED",
        MacroRunState::Failed => "FAILED",
        MacroRunState::TimedOut => "TIMED_OUT",
        _ => "UNKNOWN",
    };
    match state {
        MacroRunState::Failed | MacroRunState::TimedOut if !stopped => {
            tracing::warn!(
                macro_id = %macro_id,
                run_id = %run_id,
                state = state_name,
                ?exit_code,
                "macro run finished"
            );
        }
        _ => {
            tracing::info!(
                macro_id = %macro_id,
                run_id = %run_id,
                state = state_name,
                ?exit_code,
                "macro run finished"
            );
        }
    }

    truncate_runs(&mut runs, inner.settings.max_recent_runs);
    if state == MacroRunState::Succeeded {
        inner.lock_keeper().pressed(&macro_id, finished_at_ms);
    }
    // One clock for both: a state that changed with this end is not older than it.
    inner.settle(&runs, reading.as_ref(), finished_at_ms);
    inner.publish(&runs);
}

pub(super) use crate::process_tree::detach;
use crate::process_tree::kill_tree;

async fn terminate_process_tree(child: &mut Child, pid: Option<u32>) {
    kill_tree(pid);
    if tokio::time::timeout(Duration::from_secs(1), child.wait())
        .await
        .is_err()
    {
        let _ = tokio::time::timeout(Duration::from_secs(1), child.kill()).await;
        let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(all(test, unix))]
#[path = "service_started_tests.rs"]
mod started_tests;

#[cfg(test)]
mod tests {
    #[test]
    fn windows_explorer_ends_with_an_error_even_when_it_opened_so_its_end_says_nothing() {
        for command in ["explorer.exe", "Explorer", r"C:\Windows\explorer.exe"] {
            assert!(super::exit_says_nothing(command, true), "{command}");
            assert!(!super::exit_says_nothing(command, false), "{command}");
        }
        for command in ["myexplorer.exe", "explorer.bat", "xdg-open", ""] {
            assert!(!super::exit_says_nothing(command, true), "{command}");
        }
    }

    use super::*;

    #[test]
    fn a_program_has_a_limit_only_when_one_was_written() {
        assert_eq!(program_limit(PROGRAM_UNSET_SECS), None);
        assert_eq!(program_limit(0), None);
        assert_eq!(script_limit(0), None);
        assert_eq!(script_limit(30), Some(Duration::from_secs(30)));
        assert_eq!(program_limit(31), Some(Duration::from_secs(31)));
        assert_eq!(program_limit(8), Some(Duration::from_secs(8)));
    }

    #[test]
    fn what_the_appimage_added_is_taken_from_a_program_it_opens() {
        let dir = Path::new("/tmp/.mount_Drawer123");
        let inside = dir.join("usr/bin/drawerdeck");
        assert_eq!(
            appimage_variables(Some(&inside), Some(dir)),
            ["APPDIR", "APPIMAGE", "ARGV0", "OWD"]
        );
        // Not run from an AppImage: the variables, if any, are the PC's own.
        let installed = Path::new("/usr/bin/drawerdeck");
        assert!(appimage_variables(Some(installed), Some(dir)).is_empty());
        assert!(appimage_variables(Some(installed), None).is_empty());
        assert!(appimage_variables(Some(installed), Some(Path::new(""))).is_empty());
        assert!(appimage_variables(None, Some(dir)).is_empty());
    }
}
