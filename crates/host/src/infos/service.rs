//! The info tiles' service: the values of the info tiles, kept for the devices that
//! watch the buttons. Nothing is read while nobody watches, and nothing at all when no
//! info tile exists: the disks are read every 30 seconds while a disk tile is watched,
//! the usage is held (its own rules for asking stay as they are) while a limit tile
//! is, and the values are made again each minute, when the usage or the disks change,
//! and when the list of tiles changes. Only a changed list is published.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use deck_protocol::{
    DiskUsage, InfoKind, InfoValue, MacroState, NetworkReading, ProviderUsage, SwitchState,
    UsageSnapshot, UsageState,
};
use sysinfo::Disks;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::open::{self, OpenTurns};
use super::project_values;
use super::script::{LIMIT, ScriptKey, ScriptRuns, Wanted};
use super::values::{self, CalendarState, CalendarView, GithubState, GithubView};
use crate::alerts::service::{AlertService, PREVIEW_WATCHER};
use crate::apps::{AppLink, AppLinks, AppName, AppSpec, AppTile, Does};
use crate::chats::{ChatService, ChatView, ChatWatch};
use crate::connections::calendar::civil;
use crate::connections::calendar::state::Status as CalendarStatus;
use crate::connections::github::state::Status as GithubStatus;
use crate::connections::{CALENDAR, GITHUB};
use crate::local_time::pc_offset;
use crate::macros::MacroService;
use crate::macros::info::{InfoSpec, Shows, parse_date};
use crate::macros::registry::MacroKind;
use crate::macros::tiles;
use crate::network::NetworkService;
use crate::system::read_disks;
use crate::usage::UsageService;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// The id a preview's tile has: no tile of the catalog has it.
const PREVIEW_ID: &str = "\u{0}preview";
/// The info tiles are looked at this often, so a changed registry shows within a second.
const TICK: Duration = Duration::from_secs(1);
/// The disks are read this often while a disk tile is watched.
const DISKS_EVERY: Duration = Duration::from_secs(30);
const DAY_SECS: i64 = 86_400;
const MINUTE_MS: u64 = 60_000;
const GB: u64 = 1_000_000_000;

/// One info tile as the service reads it: its id, what it shows, and how many tiles it
/// takes across (1 or 2).
#[derive(Debug, Clone, PartialEq)]
pub struct InfoTile {
    pub id: String,
    pub spec: InfoSpec,
    pub wide: u32,
}

/// The info tiles as they are stored now, so that a tile made, changed or deleted is seen at once.
pub trait InfoButtons: Send + Sync {
    fn infos(&self) -> Vec<InfoTile>;
    /// The app buttons (OBS, Docker, Steam) as they are stored now.
    fn apps(&self) -> Vec<AppTile> {
        Vec::new()
    }
}

impl InfoButtons for MacroService {
    fn apps(&self) -> Vec<AppTile> {
        self.definitions()
            .into_iter()
            .filter_map(|definition| {
                let spec = definition.app?;
                // A button not allowed yet is not read or watched at all.
                (definition.kind == MacroKind::App && definition.allowed).then_some(AppTile {
                    id: definition.id,
                    spec,
                })
            })
            .collect()
    }

    fn infos(&self) -> Vec<InfoTile> {
        self.definitions()
            .into_iter()
            .filter_map(|definition| {
                let wide = tiles::size_of(&definition).wide;
                match (definition.kind, definition.info) {
                    // A tile of a button not allowed yet is not read at all.
                    (MacroKind::Info, Some(spec)) if definition.allowed => Some(InfoTile {
                        id: definition.id,
                        spec,
                        wide,
                    }),
                    _ => None,
                }
            })
            .collect()
    }
}

/// A hold of a connection's tiles for this PC's preview: while it is held, the connection
/// is in use (see `connections::github::in_use`). Whatever the sources hold, it is dropped
/// with the preview.
pub type TilesGuard = Box<dyn std::any::Any + Send + Sync>;

/// A hold of the network's asks: dropping it lets them go.
pub type NetworkGuard = Box<dyn std::any::Any + Send + Sync>;

/// What the info tiles read: the disks, the usage and the clock. The PC's own, or
/// pretended ones in tests and with `--dev`.
pub trait InfoSources: Send + Sync {
    /// The disks as they are now. Blocking: the service calls it off the async threads.
    fn disks(&self) -> Vec<DiskUsage>;
    /// The usage snapshots as they change.
    fn usage(&self) -> watch::Receiver<UsageSnapshot>;
    /// Holds the usage service's demand: its polls run while the guard is held.
    fn usage_guard(&self) -> WatcherGuard;
    /// The PC's time, in milliseconds since 1970.
    fn now_ms(&self) -> u64;
    /// The PC's offset from UTC at that moment, in seconds.
    fn offset_secs(&self, utc_secs: i64) -> i32;
    /// The path of the system's disk: `/`, or the system drive on Windows.
    fn system_path(&self) -> String {
        system_path()
    }
    /// Holds a connection's tiles for this PC's preview. None: nothing can be held.
    fn tiles_guard(&self, _connection: &'static str) -> Option<TilesGuard> {
        None
    }
    /// The link of a program (OBS, Docker, Steam), when one is put in.
    fn app_link(&self, _app: AppName) -> Option<Arc<dyn AppLink>> {
        None
    }
    /// Whether a connection is on, for the app buttons of its program.
    fn connection_on(&self, _connection: &str) -> bool {
        false
    }
    /// What GitHub stands at, as the reading and the chosen projects are at now.
    fn github(&self) -> GithubView {
        GithubView {
            state: GithubState::NotLookedAt,
            reading: None,
            projects: Vec::new(),
            ..Default::default()
        }
    }
    /// The calendar's state and next meetings at `now_ms`.
    fn calendar(&self, _now_ms: u64) -> CalendarView {
        CalendarView {
            state: CalendarState::NotLookedAt,
            read_at_ms: None,
            meetings: Vec::new(),
        }
    }
    /// Holds a project's runs for a preview of the window: read while the hold is kept. None:
    /// nothing is held.
    fn hold_project(&self, _project: &str) -> Option<TilesGuard> {
        None
    }
    /// Reads the projects now, off the reader; the handle is awaited by a preview. None: nothing
    /// is read (GitHub is off, or nobody watches it).
    fn read_projects(&self, _projects: Vec<String>) -> Option<tokio::task::JoinHandle<()>> {
        None
    }
    /// The AI chats' service, for the chats tiles: watched while such a tile is watched. None:
    /// no chats are read.
    fn chat_service(&self) -> Option<ChatService> {
        None
    }
    /// The last words of the person's own scripts, oldest first, with their PC time.
    fn script_alerts(&self) -> Vec<(u64, String)> {
        Vec::new()
    }
    /// What the network reads now: none until it is read, or where there is no network to read.
    fn network(&self) -> Option<NetworkReading> {
        None
    }
    /// Holds the network's asks while the guard is held: an Internet tile shows what they read.
    fn network_guard(&self) -> Option<NetworkGuard> {
        None
    }
}

/// The path of the system's disk: `/`, or the drive of SystemDrive on Windows.
pub fn system_path() -> String {
    #[cfg(windows)]
    {
        let drive = std::env::var("SystemDrive")
            .ok()
            .map(|drive| drive.trim().trim_end_matches('\\').to_string())
            .filter(|drive| !drive.is_empty())
            .unwrap_or_else(|| "C:".to_string());
        format!("{drive}\\")
    }
    #[cfg(not(windows))]
    {
        "/".to_string()
    }
}

/// The PC's disks as they are now, for the window's list of disks on the info tile page:
/// each one's device name, its mount point and its size in bytes. A disk of no size is left
/// out. Blocking: it reads the disks, so it is called off the window's drawing.
pub fn disks_now() -> Vec<(String, String, u64)> {
    Disks::new_with_refreshed_list()
        .list()
        .iter()
        .filter_map(|disk| {
            let total = disk.total_space();
            (total > 0).then(|| {
                (
                    disk.name().to_string_lossy().into_owned(),
                    disk.mount_point().display().to_string(),
                    total,
                )
            })
        })
        .collect()
}

/// The disks `--dev` shows: the system's disk and a second one, both pretended.
pub fn pretend_disks() -> Vec<DiskUsage> {
    vec![
        DiskUsage {
            mount: system_path(),
            total_bytes: 512 * GB,
            used_bytes: 231 * GB,
        },
        DiskUsage {
            mount: "/data".to_string(),
            total_bytes: 2_000 * GB,
            used_bytes: 1_800 * GB,
        },
    ]
}

/// The PC's own sources: its disks, its usage service, GitHub and the calendar (when
/// given with `with_alerts`) and its clock.
pub struct NativeSources {
    usage: UsageService,
    disks: Mutex<Disks>,
    pretend: Option<Vec<DiskUsage>>,
    alerts: Option<AlertService>,
    network: Option<NetworkService>,
    apps: AppLinks,
}

impl NativeSources {
    pub fn new(usage: UsageService) -> Self {
        Self {
            usage,
            disks: Mutex::new(Disks::new_with_refreshed_list()),
            pretend: None,
            alerts: None,
            network: None,
            apps: AppLinks::default(),
        }
    }

    /// `--dev`: the disks are the pretended ones, the usage is the pretended one already given.
    pub fn pretend(usage: UsageService) -> Self {
        Self {
            pretend: Some(pretend_disks()),
            ..Self::new(usage)
        }
    }

    /// The connections of the alerts: GitHub's reading and the calendar's meetings come from them.
    pub fn with_alerts(mut self, alerts: AlertService) -> Self {
        self.alerts = Some(alerts);
        self
    }

    /// The links of the other programs: their app buttons show their values.
    pub fn with_apps(mut self, apps: AppLinks) -> Self {
        self.apps = apps;
        self
    }

    /// The network of this PC: the Internet tile shows its readings.
    pub fn with_network(mut self, network: NetworkService) -> Self {
        self.network = Some(network);
        self
    }
}

impl InfoSources for NativeSources {
    fn app_link(&self, app: AppName) -> Option<Arc<dyn AppLink>> {
        self.apps.get(app)
    }

    fn connection_on(&self, connection: &str) -> bool {
        self.alerts
            .as_ref()
            .is_some_and(|alerts| alerts.connections().get(connection).on)
    }

    fn disks(&self) -> Vec<DiskUsage> {
        if let Some(disks) = &self.pretend {
            return disks.clone();
        }
        read_disks(&mut lock(&self.disks))
    }

    fn usage(&self) -> watch::Receiver<UsageSnapshot> {
        self.usage.subscribe()
    }

    fn usage_guard(&self) -> WatcherGuard {
        self.usage.watcher_guard()
    }

    fn now_ms(&self) -> u64 {
        crate::usage::now_ms()
    }

    fn offset_secs(&self, utc_secs: i64) -> i32 {
        pc_offset(utc_secs)
    }

    fn network(&self) -> Option<NetworkReading> {
        self.network.as_ref()?.latest()
    }

    fn network_guard(&self) -> Option<NetworkGuard> {
        let guard: NetworkGuard = Box::new(self.network.as_ref()?.watch());
        Some(guard)
    }

    fn tiles_guard(&self, connection: &'static str) -> Option<TilesGuard> {
        let alerts = self.alerts.as_ref()?;
        Some(Box::new(alerts.watch_tiles(connection, PREVIEW_WATCHER)))
    }

    fn github(&self) -> GithubView {
        let Some(alerts) = &self.alerts else {
            return GithubView {
                state: GithubState::NotLookedAt,
                reading: None,
                projects: Vec::new(),
                ..Default::default()
            };
        };
        let github = alerts.github();
        let state = match github.status() {
            GithubStatus::Unknown => GithubState::NotLookedAt,
            GithubStatus::NoGh | GithubStatus::NotSignedIn | GithubStatus::SigningIn(_) => {
                GithubState::NotSignedIn
            }
            GithubStatus::SignedIn(_) => GithubState::SignedIn,
            GithubStatus::TooOften | GithubStatus::NoInternet | GithubStatus::Failed => {
                GithubState::Failed
            }
        };
        GithubView {
            state,
            reading: github.reading(),
            projects: alerts.connections().get(GITHUB).projects,
            runs: github.project_readings(),
            gone: github.gone_projects(),
        }
    }

    fn chat_service(&self) -> Option<ChatService> {
        self.alerts.as_ref().map(AlertService::chats)
    }

    fn hold_project(&self, project: &str) -> Option<TilesGuard> {
        let alerts = self.alerts.as_ref()?;
        Some(Box::new(alerts.github().hold_project(project)))
    }

    fn read_projects(&self, projects: Vec<String>) -> Option<tokio::task::JoinHandle<()>> {
        let alerts = self.alerts.as_ref()?;
        let connection = alerts.connections().get(GITHUB);
        if !crate::connections::github::in_use(alerts, GITHUB, &connection) {
            return None;
        }
        let github = alerts.github();
        Some(tokio::spawn(async move {
            github
                .look_projects(&projects, crate::alerts::service::unix_ms())
                .await;
        }))
    }

    fn script_alerts(&self) -> Vec<(u64, String)> {
        self.alerts
            .as_ref()
            .map(AlertService::recent_scripts)
            .unwrap_or_default()
    }

    fn calendar(&self, now_ms: u64) -> CalendarView {
        let Some(alerts) = &self.alerts else {
            return CalendarView {
                state: CalendarState::NotLookedAt,
                read_at_ms: None,
                meetings: Vec::new(),
            };
        };
        let reading = alerts.calendar().view(now_ms);
        // "Hide what it is about" switches the title off: the name is then "Meeting".
        let titles = alerts.connections().get(CALENDAR).choice("titles");
        let state = match reading.status {
            CalendarStatus::NoAddress => CalendarState::NotConnected,
            CalendarStatus::Waiting => CalendarState::NotLookedAt,
            CalendarStatus::Connected { .. } => CalendarState::Connected,
            CalendarStatus::WrongAddress
            | CalendarStatus::NoInternet
            | CalendarStatus::TooOften
            | CalendarStatus::Failed => CalendarState::Failed,
        };
        CalendarView {
            state,
            read_at_ms: reading.read_at_ms,
            meetings: reading
                .next
                .into_iter()
                .map(|meeting| {
                    let title = if titles {
                        meeting.title
                    } else {
                        "Meeting".to_string()
                    };
                    (meeting.start_ms, title)
                })
                .collect(),
        }
    }
}

/// The values of the info tiles, for as long as somebody watches them.
#[derive(Clone)]
pub struct InfoService {
    inner: Arc<Inner>,
}

struct Inner {
    sources: Arc<dyn InfoSources>,
    buttons: Arc<dyn InfoButtons>,
    /// The last page each device opened (`OpenInfo`), for the turns.
    turns: OpenTurns,
    /// The values as last made. Kept when nobody watches: a new watcher gets them at once.
    values: watch::Sender<Vec<MacroState>>,
    /// The number of watchers; the reader runs while it is above zero.
    watchers: WatcherCount,
    /// The number of the window's own watchers (`watch_here`); they hold GitHub's and the
    /// calendar's tiles for this PC while such a tile exists.
    window: WatcherCount,
    /// The script tiles' runs and their last lines.
    scripts: ScriptRuns,
    /// Whether the reader is running; checked and changed together with `watchers`.
    reader: Mutex<bool>,
    /// Wakes the reader when the last watcher goes.
    nudge: Notify,
}

/// One watcher of the info tiles: the values as the reader publishes them, for as long
/// as this is held. The last one going stops the reader.
pub struct InfoWatch {
    inner: Arc<Inner>,
    guard: Option<WatcherGuard>,
    /// Held by the window's own watch only.
    window: Option<WatcherGuard>,
    pub states: watch::Receiver<Vec<MacroState>>,
}

impl Drop for InfoWatch {
    fn drop(&mut self) {
        // The counts go down first, so that the reader sees that nobody is left.
        self.guard.take();
        self.window.take();
        self.inner.nudge.notify_one();
    }
}

/// The window's preview of the info tiles, from `InfoService::previewing`. Held while the
/// page is open. For a limit it holds the usage (so a first reading comes); for reviews
/// and builds GitHub's tiles, for a meeting the calendar's, held for this PC itself (see
/// `PREVIEW_WATCHER`). Nothing else is held, and nothing runs by itself: a script runs once
/// for each `value`, and the run ends when its `value` is dropped or the preview is.
pub struct InfoPreview {
    service: InfoService,
    usage: Mutex<Option<WatcherGuard>>,
    tiles: Mutex<Option<TilesGuard>>,
    /// The project a release or workflow preview reads, held while the preview is open.
    project: Mutex<Option<TilesGuard>>,
    /// Notified when the preview ends: a script run that is going ends.
    stop: Notify,
}

impl InfoPreview {
    /// The value a tile with `spec` shows now, for the preview before the tile is added. None
    /// while it is not read yet. Nothing is stored or watched; a script runs once with the
    /// usual rules, and no value it makes reaches a device.
    pub async fn value(&self, spec: &InfoSpec, wide: u32) -> Option<InfoValue> {
        let inner = &self.service.inner;
        // What the kind asked last needs, and nothing else.
        let usage = (spec.shows == Shows::Limit).then(|| inner.sources.usage_guard());
        *lock(&self.usage) = usage;
        let connection = connection_of(&spec.shows);
        let tiles = connection.and_then(|id| inner.sources.tiles_guard(id));
        *lock(&self.tiles) = tiles;
        // A release or workflow of a project is read at once, and its project kept read while the
        // preview is open, even though no tile of it exists yet.
        let project = match spec.shows {
            Shows::Release | Shows::Workflow => spec.project.clone(),
            _ => None,
        };
        *lock(&self.project) = project
            .as_deref()
            .and_then(|project| inner.sources.hold_project(project));
        if let Some(read) = project.and_then(|project| inner.sources.read_projects(vec![project])) {
            let _ = read.await;
        }

        let now = inner.sources.now_ms();
        let offset = inner.sources.offset_secs((now / 1000) as i64);
        let system = inner.sources.system_path();
        let disks = if spec.shows == Shows::Disk {
            let sources = Arc::clone(&inner.sources);
            tokio::task::spawn_blocking(move || sources.disks())
                .await
                .ok()
                .map(|disks| (now, disks))
        } else {
            None
        };
        let usage = inner.sources.usage().borrow().clone();
        let scripts: HashMap<String, InfoValue> = match ScriptKey::of(spec) {
            Some(key) if spec.shows == Shows::Script => inner
                .scripts
                .once(&key, spec.warn_over, now, offset, &self.stop)
                .await
                .map(|value| HashMap::from([(PREVIEW_ID.to_string(), value)]))
                .unwrap_or_default(),
            _ => HashMap::new(),
        };
        let github = matches!(
            spec.shows,
            Shows::Reviews
                | Shows::Build
                | Shows::Pulls
                | Shows::Release
                | Shows::Workflow
                | Shows::Inbox
        )
        .then(|| inner.sources.github());
        let calendar = matches!(spec.shows, Shows::Meeting | Shows::Today)
            .then(|| inner.sources.calendar(now));
        // A chats tile reads the chats once: the first list the reader publishes, up to a wait.
        let chats_service = match spec.shows {
            Shows::Chats | Shows::NewestChat => inner.sources.chat_service(),
            _ => None,
        };
        let chats_off = chats_service
            .as_ref()
            .map(ChatService::off_programs)
            .unwrap_or_default();
        let chats = match chats_service {
            Some(service) => crate::show_on_pc::shown_chats(&service).await,
            None => Vec::new(),
        };
        let alerts = inner.sources.script_alerts();
        let network = (spec.shows == Shows::Internet)
            .then(|| inner.sources.network())
            .flatten();
        let readings = Readings {
            disks: disks.as_ref(),
            usage: &usage,
            scripts: &scripts,
            github: github.as_ref(),
            calendar: calendar.as_ref(),
            chats: &chats,
            chats_off: &chats_off,
            alerts: &alerts,
            network: network.as_ref(),
        };
        let tile = InfoTile {
            id: PREVIEW_ID.to_string(),
            spec: spec.clone(),
            wide,
        };
        states_of(&[tile], &readings, now, offset, &system)
            .pop()
            .and_then(|state| state.info)
    }
}

impl Drop for InfoPreview {
    fn drop(&mut self) {
        // A script run that is going ends now.
        self.stop.notify_one();
    }
}

impl InfoService {
    pub fn new(sources: Arc<dyn InfoSources>, buttons: Arc<dyn InfoButtons>) -> Self {
        let (values, _) = watch::channel(Vec::new());
        let clock = Arc::clone(&sources);
        Self {
            inner: Arc::new(Inner {
                sources,
                buttons,
                turns: OpenTurns::default(),
                values,
                watchers: new_watcher_count(),
                scripts: ScriptRuns::new(Box::new(move || clock.now_ms()), LIMIT),
                window: new_watcher_count(),
                reader: Mutex::new(false),
                nudge: Notify::new(),
            }),
        }
    }

    /// The window's preview of the info tiles: held while the window's page is open. It holds
    /// what a tile of the kind asked last needs to get a reading (see `InfoPreview`).
    pub fn previewing(&self) -> InfoPreview {
        InfoPreview {
            service: self.clone(),
            usage: Mutex::new(None),
            tiles: Mutex::new(None),
            project: Mutex::new(None),
            stop: Notify::new(),
        }
    }

    /// The page a tile opens on the PC now (`OpenInfo`), from what GitHub read; none when it has
    /// no page.
    pub fn page_of(&self, spec: &InfoSpec) -> Option<String> {
        open::address(spec, &self.inner.sources.github())
    }

    /// Takes the device's turn to open a page now: false when it opened one less than two
    /// seconds ago, and then nothing opens.
    pub fn open_turn(&self, device: &str) -> bool {
        self.inner.turns.take(device, std::time::Instant::now())
    }

    /// The values of the info tiles as the reader last published them, and whether a device
    /// watches them now. Nothing is asked: this only reads what is kept, so the window's deck
    /// shows the last values, dimmed while nobody asks.
    pub fn last_values(&self) -> (Vec<MacroState>, bool) {
        let asked = *self.inner.watchers.borrow() > 0;
        (self.inner.values.borrow().clone(), asked)
    }

    /// Watches the info tiles. The reader runs while any watch is held.
    pub fn watch(&self) -> InfoWatch {
        self.start_watch(false)
    }

    /// Watches the info tiles for this PC's window (Your Decks). As `watch`, and while a tile of
    /// GitHub's or the calendar's kind exists the reader holds their tiles for this PC, as a
    /// preview does; a device's watch holds nothing of the kind.
    pub fn watch_here(&self) -> InfoWatch {
        self.start_watch(true)
    }

    fn start_watch(&self, for_window: bool) -> InfoWatch {
        let guard = WatcherGuard::acquire(&self.inner.watchers);
        let window = for_window.then(|| WatcherGuard::acquire(&self.inner.window));
        {
            let mut running = lock(&self.inner.reader);
            if !*running {
                *running = true;
                tokio::spawn(run_reader(Arc::clone(&self.inner)));
            }
        }
        InfoWatch {
            inner: Arc::clone(&self.inner),
            guard: Some(guard),
            window,
            states: self.inner.values.subscribe(),
        }
    }
}

/// What the reader holds between two looks.
#[derive(Default)]
struct Held {
    tiles: Vec<InfoTile>,
    /// The disks as last read, with the PC's time of the reading.
    disks: Option<(u64, Vec<DiskUsage>)>,
    disks_read: Option<Instant>,
    /// Held while a limit tile is shown.
    usage_guard: Option<WatcherGuard>,
    /// The version of the script values last made.
    script_version: u64,
    /// The minute the values were last made.
    made_minute: Option<u64>,
    /// What GitHub and the calendar read at the last look: asked only while a tile of their
    /// kind exists.
    views: Views,
    /// The chats watched while a chats tile exists, and the chats they showed at the last look.
    chats: Option<ChatWatch>,
    chat_views: Vec<ChatView>,
    /// The programs switched off on the PC at the last look: their tiles say "Off on the PC".
    chats_off: Vec<&'static str>,
    /// The last words of the own scripts at the last look.
    script_alerts: Vec<(u64, String)>,
    /// Held while an Internet tile is shown.
    network_guard: Option<NetworkGuard>,
    /// What the network read at the last look.
    network: Option<NetworkReading>,
    /// The links of the app buttons, held while somebody watches, their program's connection is on
    /// and a button of the program exists. Dropping one lets its link go.
    apps: Vec<AppHold>,
    /// The app buttons' states as last made.
    app_states: Vec<MacroState>,
    /// GitHub's and the calendar's tiles held for this PC while the window watches and a tile of
    /// their kind exists.
    github_hold: Option<TilesGuard>,
    calendar_hold: Option<TilesGuard>,
}

/// One program's link held for the app buttons. Dropping it stops the link's watch and the
/// forwarder that tells the reader when the link's value changed.
struct AppHold {
    app: AppName,
    _guard: WatcherGuard,
    forward: tokio::task::JoinHandle<()>,
}

impl Drop for AppHold {
    fn drop(&mut self) {
        self.forward.abort();
    }
}

/// Holds a program's link: its watch, and a wake-up of the reader at each change.
fn hold_app(inner: &Arc<Inner>, app: AppName, link: &Arc<dyn AppLink>) -> AppHold {
    let guard = link.watch();
    let mut changes = link.changed();
    let inner = Arc::clone(inner);
    let forward = tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            inner.nudge.notify_one();
        }
    });
    AppHold {
        app,
        _guard: guard,
        forward,
    }
}

/// Whether a program answers: its value is shown plainly, neither dimmed nor offering to open it.
fn answers(info: &InfoValue) -> bool {
    info.kind == InfoKind::Ok as i32 && !info.dimmed && !info.opens
}

/// A tile whose program is switched off on the PC: "Off on the PC", dimmed, and nothing of its value.
fn off_on_pc() -> InfoValue {
    InfoValue {
        value: "Off on the PC".to_string(),
        kind: InfoKind::Old as i32,
        dimmed: true,
        ..Default::default()
    }
}

/// The state of an app button now. Off: "Off on the PC", dimmed, and the link is not asked.
fn app_state(tile: &AppTile, link: Option<&Arc<dyn AppLink>>, on: bool) -> MacroState {
    let (info, chosen, value, answering) = match (on, link) {
        (true, Some(link)) => {
            let spec: &AppSpec = &tile.spec;
            let chosen = link
                .chosen(spec)
                .and_then(|name| spec.targets.iter().position(|target| *target == name))
                .map(|index| index as u32 + 1);
            let info = link.value(spec);
            let answering = answers(&info);
            (Some(info), chosen, link.level(spec), answering)
        }
        (true, None) => (None, None, None, false),
        (false, _) => (Some(off_on_pc()), None, None, false),
    };
    // A level, or a scenes button whose program answers, is On for the page; the rest stay Unknown.
    let lit = value.is_some()
        || (matches!(
            tile.spec.does,
            Does::Scenes | Does::MicDevice | Does::SoundDevice
        ) && answering);
    MacroState {
        macro_id: tile.id.clone(),
        state: if lit {
            SwitchState::On
        } else {
            SwitchState::Unknown
        } as i32,
        since_ms: 0,
        closed_at_ms: 0,
        opening: false,
        value,
        chosen,
        gone: Vec::new(),
        closed_by_link: false,
        info,
    }
}

/// The connection whose tiles a kind of tile reads: GitHub's, the calendar's, or none.
fn connection_of(shows: &Shows) -> Option<&'static str> {
    match shows {
        Shows::Reviews
        | Shows::Build
        | Shows::Pulls
        | Shows::Release
        | Shows::Workflow
        | Shows::Inbox => Some(GITHUB),
        Shows::Meeting | Shows::Today => Some(CALENDAR),
        _ => None,
    }
}

/// What GitHub and the calendar read, each one only when a tile of its kind wants it.
type Views = (Option<GithubView>, Option<CalendarView>);

/// What the tiles read at one look, besides the tiles themselves.
struct Readings<'a> {
    disks: Option<&'a (u64, Vec<DiskUsage>)>,
    usage: &'a UsageSnapshot,
    scripts: &'a HashMap<String, InfoValue>,
    github: Option<&'a GithubView>,
    calendar: Option<&'a CalendarView>,
    chats: &'a [ChatView],
    chats_off: &'a [&'static str],
    alerts: &'a [(u64, String)],
    network: Option<&'a NetworkReading>,
}

/// The reader: runs while somebody watches, and stops when nobody does.
async fn run_reader(inner: Arc<Inner>) {
    let mut usage = inner.sources.usage();
    let mut held = Held::default();
    loop {
        {
            let mut running = lock(&inner.reader);
            if *inner.watchers.borrow() == 0 {
                *running = false;
                // A script that runs is ended: nobody watches its tile now.
                inner.scripts.stop_all();
                // Dropping `held` lets go of the usage demand.
                return;
            }
        }
        look(&inner, &mut held, &mut usage).await;
        tokio::select! {
            () = tokio::time::sleep(TICK) => {}
            () = inner.nudge.notified() => {}
            () = inner.scripts.changed().notified() => {}
        }
    }
}

/// One look: the tiles now, the disks when they are due, the usage demand, and the
/// values when anything changed or a minute has passed.
async fn look(inner: &Arc<Inner>, held: &mut Held, usage: &mut watch::Receiver<UsageSnapshot>) {
    let tiles = inner.buttons.infos();
    // A new release or workflow tile's project is read at once, not at the next round.
    let project_of = |tile: &InfoTile| match tile.spec.shows {
        Shows::Release | Shows::Workflow => tile.spec.project.clone(),
        _ => None,
    };
    let known: Vec<String> = held.tiles.iter().filter_map(project_of).collect();
    let fresh: Vec<String> = tiles
        .iter()
        .filter_map(project_of)
        .filter(|project| !known.contains(project))
        .collect();
    if !fresh.is_empty() {
        // The read runs on its own; the reader does not wait for it.
        drop(inner.sources.read_projects(fresh));
    }
    let mut changed = tiles != held.tiles;
    held.tiles = tiles;

    // The window's watch holds GitHub's or the calendar's tiles for this PC while a tile of their
    // kind exists; a device's watch never does.
    let window = *inner.window.borrow() > 0;
    let tile_of = |connection: &'static str| {
        held.tiles
            .iter()
            .any(|tile| connection_of(&tile.spec.shows) == Some(connection))
    };
    let github_here = window && tile_of(GITHUB);
    let calendar_here = window && tile_of(CALENDAR);
    held.github_hold = if github_here {
        held.github_hold
            .take()
            .or_else(|| inner.sources.tiles_guard(GITHUB))
    } else {
        None
    };
    held.calendar_hold = if calendar_here {
        held.calendar_hold
            .take()
            .or_else(|| inner.sources.tiles_guard(CALENDAR))
    } else {
        None
    };

    let wants_disks = held.tiles.iter().any(|tile| tile.spec.shows == Shows::Disk);
    if wants_disks {
        if held.disks_read.is_none_or(|at| at.elapsed() >= DISKS_EVERY) {
            held.disks_read = Some(Instant::now());
            let sources = Arc::clone(&inner.sources);
            let at = sources.now_ms();
            if let Ok(disks) = tokio::task::spawn_blocking(move || sources.disks()).await {
                held.disks = Some((at, disks));
                changed = true;
            }
        }
    } else {
        held.disks = None;
        held.disks_read = None;
    }

    let wants_limits = held
        .tiles
        .iter()
        .any(|tile| tile.spec.shows == Shows::Limit);
    if !wants_limits {
        held.usage_guard = None;
    } else if held.usage_guard.is_none() {
        held.usage_guard = Some(inner.sources.usage_guard());
    }
    if usage.has_changed().unwrap_or(false) {
        changed = true;
    }
    let snapshot = usage.borrow_and_update().clone();

    let wanted: Vec<Wanted> = held
        .tiles
        .iter()
        .filter(|tile| tile.spec.shows == Shows::Script)
        .filter_map(|tile| {
            Some(Wanted {
                id: tile.id.clone(),
                key: ScriptKey::of(&tile.spec)?,
                warn_over: tile.spec.warn_over,
            })
        })
        .collect();
    inner.scripts.sync(&wanted, Instant::now());
    let script_version = inner.scripts.version();
    if script_version != held.script_version {
        held.script_version = script_version;
        changed = true;
    }

    let now = inner.sources.now_ms();
    // What GitHub and the calendar read is looked at each time a tile of their kind exists:
    // a change counts at once.
    let wants_github = held.tiles.iter().any(|tile| {
        matches!(
            tile.spec.shows,
            Shows::Reviews
                | Shows::Build
                | Shows::Pulls
                | Shows::Release
                | Shows::Workflow
                | Shows::Inbox
        )
    });
    let wants_calendar = held
        .tiles
        .iter()
        .any(|tile| matches!(tile.spec.shows, Shows::Meeting | Shows::Today));
    let views: Views = (
        wants_github.then(|| inner.sources.github()),
        wants_calendar.then(|| inner.sources.calendar(now)),
    );
    if held.views != views {
        held.views = views;
        changed = true;
    }
    // The chats are watched while a chats tile exists; a change of what they show counts.
    let wants_chats = held
        .tiles
        .iter()
        .any(|tile| matches!(tile.spec.shows, Shows::Chats | Shows::NewestChat));
    if !wants_chats {
        held.chats = None;
    } else if held.chats.is_none() {
        held.chats = inner.sources.chat_service().map(|service| service.watch());
    }
    let chat_views: Vec<ChatView> = held
        .chats
        .as_ref()
        .map(|watch| watch.views.borrow().clone())
        .unwrap_or_default();
    if chat_views != held.chat_views {
        held.chat_views = chat_views;
        changed = true;
    }
    let chats_off = match (wants_chats, inner.sources.chat_service()) {
        (true, Some(service)) => service.off_programs(),
        _ => Vec::new(),
    };
    if chats_off != held.chats_off {
        held.chats_off = chats_off;
        changed = true;
    }
    let script_alerts = inner.sources.script_alerts();
    if script_alerts != held.script_alerts {
        held.script_alerts = script_alerts;
        changed = true;
    }
    let wants_network = held
        .tiles
        .iter()
        .any(|tile| tile.spec.shows == Shows::Internet);
    if !wants_network {
        held.network_guard = None;
        held.network = None;
    } else {
        if held.network_guard.is_none() {
            held.network_guard = inner.sources.network_guard();
        }
        let network = inner.sources.network();
        if held.network != network {
            held.network = network;
            changed = true;
        }
    }
    // The app buttons: a program's link is held while its connection is on and a button of it
    // exists; its connection off shows "Off on the PC" and the link is not asked.
    let app_tiles = inner.buttons.apps();
    let mut on: std::collections::BTreeMap<AppName, bool> = std::collections::BTreeMap::new();
    for tile in &app_tiles {
        on.entry(tile.spec.app)
            .or_insert_with(|| inner.sources.connection_on(tile.spec.app.connection()));
    }
    held.apps
        .retain(|hold| on.get(&hold.app).copied().unwrap_or(false));
    for (app, is_on) in &on {
        if *is_on && !held.apps.iter().any(|hold| hold.app == *app) {
            held.apps.extend(
                inner
                    .sources
                    .app_link(*app)
                    .map(|link| hold_app(inner, *app, &link)),
            );
        }
    }
    let app_states: Vec<MacroState> = app_tiles
        .iter()
        .map(|tile| {
            let is_on = on.get(&tile.spec.app).copied().unwrap_or(false);
            let link = if is_on {
                inner.sources.app_link(tile.spec.app)
            } else {
                None
            };
            app_state(tile, link.as_ref(), is_on)
        })
        .collect();
    if app_states != held.app_states {
        held.app_states = app_states;
        changed = true;
    }
    let minute = now / MINUTE_MS;
    if !changed && held.made_minute == Some(minute) {
        return;
    }
    held.made_minute = Some(minute);
    let offset = inner.sources.offset_secs((now / 1000) as i64);
    let system = inner.sources.system_path();
    let scripts = inner.scripts.values(offset);
    let readings = Readings {
        disks: held.disks.as_ref(),
        usage: &snapshot,
        scripts: &scripts,
        github: held.views.0.as_ref(),
        calendar: held.views.1.as_ref(),
        chats: &held.chat_views,
        chats_off: &held.chats_off,
        alerts: &held.script_alerts,
        network: held.network.as_ref(),
    };
    let mut states = states_of(&held.tiles, &readings, now, offset, &system);
    states.extend(held.app_states.iter().cloned());
    // A list that differs only in the time of its readings is not published again.
    inner.values.send_if_modified(|current| {
        if same_shown(current, &states) {
            false
        } else {
            *current = states;
            true
        }
    });
}

/// The states of the info tiles as they are at `now`. A tile whose reading is not
/// known yet has no value in its state, and shows nothing.
fn states_of(
    tiles: &[InfoTile],
    readings: &Readings,
    now: u64,
    offset: i32,
    system: &str,
) -> Vec<MacroState> {
    let local_days = (now as i64 / 1000 + i64::from(offset)).div_euclid(DAY_SECS);
    let today = civil::civil_from_days(local_days);
    tiles
        .iter()
        .map(|tile| {
            let info = match tile.spec.shows {
                Shows::Disk => readings.disks.map(|(at, disks)| {
                    let path = tile.spec.path.as_deref().unwrap_or(system);
                    values::disk(disks, path, tile.spec.warn_over, *at)
                }),
                Shows::Limit => tile.spec.period.and_then(|period| {
                    let provider = readings.usage.providers.iter().find(|provider| {
                        Some(provider.id.as_str()) == tile.spec.provider.as_deref()
                    });
                    // Nobody has been answered yet: there is no value to show.
                    if provider.is_some_and(never_read) {
                        return None;
                    }
                    Some(values::limit(
                        provider,
                        period,
                        tile.wide,
                        tile.spec.warn_over,
                        now,
                        offset,
                    ))
                }),
                Shows::Days => tile
                    .spec
                    .date
                    .as_deref()
                    .and_then(parse_date)
                    .map(|target| values::days(target, today, now)),
                Shows::City => tile
                    .spec
                    .zone
                    .as_deref()
                    .map(|zone| values::city(zone, now)),
                Shows::Script => readings.scripts.get(&tile.id).cloned(),
                Shows::Reviews => readings.github.and_then(|github| {
                    project_values::reviews_with_rows(github, now, offset, tile.wide)
                }),
                Shows::Build => readings
                    .github
                    .and_then(|github| values::build(github, now, offset)),
                Shows::Meeting => readings
                    .calendar
                    .and_then(|calendar| values::meeting(calendar, now, offset)),
                Shows::Today => readings
                    .calendar
                    .and_then(|calendar| values::today(calendar, now, offset, tile.wide)),
                Shows::Chats => tile
                    .spec
                    .provider
                    .as_deref()
                    .and_then(values::program_of_provider)
                    .map(|program| {
                        if readings.chats_off.contains(&program) {
                            off_on_pc()
                        } else {
                            values::chats(readings.chats, program, now, tile.wide)
                        }
                    }),
                Shows::NewestChat => tile
                    .spec
                    .provider
                    .as_deref()
                    .and_then(values::program_of_provider)
                    .map(|program| {
                        if readings.chats_off.contains(&program) {
                            off_on_pc()
                        } else {
                            values::newest_chat(readings.chats, program, now)
                        }
                    }),
                Shows::Alert => Some(values::alert(readings.alerts, now)),
                // No tile of these kinds has a value yet: they show "No value yet".
                Shows::Pulls => readings
                    .github
                    .and_then(|github| project_values::pulls(github, now, offset, tile.wide)),
                Shows::Inbox => readings
                    .github
                    .and_then(|github| project_values::inbox(github, now, offset, tile.wide)),
                Shows::Release => tile.spec.project.as_deref().and_then(|project| {
                    readings
                        .github
                        .and_then(|github| project_values::release(github, project, now, offset))
                }),
                Shows::Workflow => tile.spec.project.as_deref().and_then(|project| {
                    readings.github.and_then(|github| {
                        project_values::workflow(
                            github,
                            project,
                            tile.spec.workflow.as_deref(),
                            now,
                            offset,
                        )
                    })
                }),
                Shows::Internet => readings
                    .network
                    .and_then(|network| values::internet(network, now, offset, tile.wide)),
            };
            // A value says whether the PC can open the tile's page (`OpenInfo`).
            let empty = GithubView::default();
            let page = open::address(&tile.spec, readings.github.unwrap_or(&empty)).is_some();
            MacroState {
                macro_id: tile.id.clone(),
                state: SwitchState::Unknown as i32,
                since_ms: 0,
                closed_at_ms: 0,
                opening: false,
                value: None,
                chosen: None,
                gone: Vec::new(),
                closed_by_link: false,
                info: info.map(|value| InfoValue {
                    opens: page,
                    ..value
                }),
            }
        })
        .collect()
}

/// A provider the usage service has not answered for yet: stale, with no time and no groups.
fn never_read(provider: &ProviderUsage) -> bool {
    provider.state == UsageState::Stale as i32
        && provider.updated_at_ms == 0
        && provider.groups.is_empty()
}

/// Whether two lists of states show the same, whatever the times of their readings.
fn same_shown(current: &[MacroState], next: &[MacroState]) -> bool {
    current.len() == next.len()
        && current
            .iter()
            .zip(next)
            .all(|(a, b)| without_time(a) == without_time(b))
}

fn without_time(state: &MacroState) -> MacroState {
    let mut state = state.clone();
    if let Some(info) = state.info.as_mut() {
        info.at_ms = 0;
    }
    state
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
