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
    DiskUsage, InfoValue, MacroState, ProviderUsage, SwitchState, UsageSnapshot, UsageState,
};
use sysinfo::Disks;
use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::script::{LIMIT, ScriptKey, ScriptRuns, Wanted};
use super::values::{self, CalendarState, CalendarView, GithubState, GithubView};
use crate::alerts::service::{AlertService, PREVIEW_WATCHER};
use crate::connections::calendar::state::Status as CalendarStatus;
use crate::connections::calendar::{civil, read::pc_offset};
use crate::connections::github::state::Status as GithubStatus;
use crate::connections::{CALENDAR, GITHUB};
use crate::macros::MacroService;
use crate::macros::info::{InfoSpec, Shows, parse_date};
use crate::macros::registry::MacroKind;
use crate::macros::tiles;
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
}

impl InfoButtons for MacroService {
    fn infos(&self) -> Vec<InfoTile> {
        self.definitions()
            .into_iter()
            .filter_map(|definition| {
                let wide = tiles::size_of(&definition).wide;
                match (definition.kind, definition.info) {
                    (MacroKind::Info, Some(spec)) => Some(InfoTile {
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
    /// What GitHub stands at, as the reading and the chosen projects are at now.
    fn github(&self) -> GithubView {
        GithubView {
            state: GithubState::NotLookedAt,
            reading: None,
            projects: Vec::new(),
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
}

impl NativeSources {
    pub fn new(usage: UsageService) -> Self {
        Self {
            usage,
            disks: Mutex::new(Disks::new_with_refreshed_list()),
            pretend: None,
            alerts: None,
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
}

impl InfoSources for NativeSources {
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
        }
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
    /// The values as last made. Kept when nobody watches: a new watcher gets them at once.
    values: watch::Sender<Vec<MacroState>>,
    /// The number of watchers; the reader runs while it is above zero.
    watchers: WatcherCount,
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
    pub states: watch::Receiver<Vec<MacroState>>,
}

impl Drop for InfoWatch {
    fn drop(&mut self) {
        // The count goes down first, so that the reader sees that nobody is left.
        self.guard.take();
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
        let connection = match spec.shows {
            Shows::Reviews | Shows::Build => Some(GITHUB),
            Shows::Meeting => Some(CALENDAR),
            _ => None,
        };
        let tiles = connection.and_then(|id| inner.sources.tiles_guard(id));
        *lock(&self.tiles) = tiles;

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
        let github =
            matches!(spec.shows, Shows::Reviews | Shows::Build).then(|| inner.sources.github());
        let calendar = (spec.shows == Shows::Meeting).then(|| inner.sources.calendar(now));
        let readings = Readings {
            disks: disks.as_ref(),
            usage: &usage,
            scripts: &scripts,
            github: github.as_ref(),
            calendar: calendar.as_ref(),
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
                values,
                watchers: new_watcher_count(),
                scripts: ScriptRuns::new(Box::new(move || clock.now_ms()), LIMIT),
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
            stop: Notify::new(),
        }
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
        let guard = WatcherGuard::acquire(&self.inner.watchers);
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
    let mut changed = tiles != held.tiles;
    held.tiles = tiles;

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
    let wants_github = held
        .tiles
        .iter()
        .any(|tile| matches!(tile.spec.shows, Shows::Reviews | Shows::Build));
    let wants_calendar = held
        .tiles
        .iter()
        .any(|tile| tile.spec.shows == Shows::Meeting);
    let views: Views = (
        wants_github.then(|| inner.sources.github()),
        wants_calendar.then(|| inner.sources.calendar(now)),
    );
    if held.views != views {
        held.views = views;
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
    };
    let states = states_of(&held.tiles, &readings, now, offset, &system);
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
                Shows::Reviews => readings
                    .github
                    .and_then(|github| values::reviews(github, now, offset)),
                Shows::Build => readings
                    .github
                    .and_then(|github| values::build(github, now, offset)),
                Shows::Meeting => readings
                    .calendar
                    .and_then(|calendar| values::meeting(calendar, now, offset)),
            };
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
                info,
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
