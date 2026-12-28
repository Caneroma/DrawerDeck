//! The info service: the values of the info tiles, read only while a device watches,
//! with pretended disks and usage and a paused clock.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_protocol::{
    DiskUsage, InfoValue, ProviderUsage, UsageGroup, UsageSnapshot, UsageState, UsageWindow,
    WindowKind,
};
use tokio::sync::watch;

use super::InfoWatch;
use super::TilesGuard;
use super::values::{CalendarState, CalendarView, GithubState, GithubView};
use super::{InfoButtons, InfoService, InfoSources, InfoTile, NetworkGuard};
use crate::connections::github::parse::{Checks, Graph, Pr};
use crate::macros::info::{InfoSpec, Period, Shows};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
use deck_protocol::{LinkKind, NetworkReading, NetworkState};

const GB: u64 = 1_000_000_000;
/// 2026-12-27 12:00:30 UTC.
const NOON_MS: u64 = 1_798_372_830_000;
/// 2026-12-27 23:59:30 UTC: half a minute before the PC's midnight.
const BEFORE_MIDNIGHT_MS: u64 = 1_798_415_970_000;

struct FakeSources {
    start: tokio::time::Instant,
    base_ms: u64,
    disks: Mutex<Vec<DiskUsage>>,
    disk_reads: AtomicUsize,
    usage: watch::Sender<UsageSnapshot>,
    holders: WatcherCount,
    /// What GitHub and the calendar read now.
    views: Mutex<(GithubView, CalendarView)>,
    /// How often GitHub and the calendar were asked.
    asks: AtomicUsize,
    /// How many holds of a connection's tiles are held.
    tile_holds: Arc<AtomicUsize>,
    /// The projects asked to be read, in the order they were asked.
    read_asks: Mutex<Vec<Vec<String>>>,
    /// The chats the tiles read, when the fake has any.
    chats: Mutex<Option<crate::chats::ChatService>>,
    /// What the network reads now.
    network: Mutex<Option<NetworkReading>>,
    /// How many holds of the network's asks are held.
    network_holds: WatcherCount,
}

impl FakeSources {
    fn new(base_ms: u64, disks: Vec<DiskUsage>) -> Self {
        let (usage, _) = watch::channel(UsageSnapshot::default());
        Self {
            start: tokio::time::Instant::now(),
            base_ms,
            disks: Mutex::new(disks),
            disk_reads: AtomicUsize::new(0),
            usage,
            holders: new_watcher_count(),
            asks: AtomicUsize::new(0),
            tile_holds: Arc::new(AtomicUsize::new(0)),
            read_asks: Mutex::new(Vec::new()),
            chats: Mutex::new(None),
            network: Mutex::new(None),
            network_holds: new_watcher_count(),
            views: Mutex::new((
                GithubView {
                    state: GithubState::NotLookedAt,
                    reading: None,
                    projects: Vec::new(),
                    ..Default::default()
                },
                CalendarView {
                    state: CalendarState::NotLookedAt,
                    read_at_ms: None,
                    meetings: Vec::new(),
                },
            )),
        }
    }

    fn tiles_held(&self) -> usize {
        self.tile_holds.load(Ordering::SeqCst)
    }

    fn set_views(&self, github: GithubView, calendar: CalendarView) {
        *self.views.lock().unwrap() = (github, calendar);
    }

    fn disk_reads(&self) -> usize {
        self.disk_reads.load(Ordering::SeqCst)
    }

    fn holders(&self) -> usize {
        *self.holders.borrow()
    }

    fn set_network(&self, reading: Option<NetworkReading>) {
        *self.network.lock().unwrap() = reading;
    }

    fn network_holds(&self) -> usize {
        *self.network_holds.borrow()
    }
}

impl InfoSources for FakeSources {
    fn disks(&self) -> Vec<DiskUsage> {
        self.disk_reads.fetch_add(1, Ordering::SeqCst);
        self.disks.lock().unwrap().clone()
    }

    fn usage(&self) -> watch::Receiver<UsageSnapshot> {
        self.usage.subscribe()
    }

    fn usage_guard(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.holders)
    }

    fn now_ms(&self) -> u64 {
        self.base_ms + self.start.elapsed().as_millis() as u64
    }

    fn offset_secs(&self, _utc_secs: i64) -> i32 {
        0
    }

    fn chat_service(&self) -> Option<crate::chats::ChatService> {
        self.chats.lock().unwrap().clone()
    }

    fn read_projects(&self, projects: Vec<String>) -> Option<tokio::task::JoinHandle<()>> {
        self.read_asks.lock().unwrap().push(projects);
        None
    }

    fn tiles_guard(&self, _connection: &'static str) -> Option<TilesGuard> {
        Some(Box::new(TilesHeld::new(&self.tile_holds)))
    }

    fn github(&self) -> GithubView {
        self.asks.fetch_add(1, Ordering::SeqCst);
        self.views.lock().unwrap().0.clone()
    }

    fn calendar(&self, _now_ms: u64) -> CalendarView {
        self.asks.fetch_add(1, Ordering::SeqCst);
        self.views.lock().unwrap().1.clone()
    }

    fn system_path(&self) -> String {
        "/".to_string()
    }

    fn network(&self) -> Option<NetworkReading> {
        *self.network.lock().unwrap()
    }

    fn network_guard(&self) -> Option<NetworkGuard> {
        Some(Box::new(WatcherGuard::acquire(&self.network_holds)))
    }
}

struct FakeButtons(Mutex<Vec<InfoTile>>);

impl InfoButtons for FakeButtons {
    fn infos(&self) -> Vec<InfoTile> {
        self.0.lock().unwrap().clone()
    }
}

fn spec(shows: Shows) -> InfoSpec {
    InfoSpec {
        shows,
        path: None,
        provider: None,
        period: None,
        date: None,
        zone: None,
        warn_over: None,
        interpreter: None,
        script: None,
        every: None,
        project: None,
        workflow: None,
    }
}

fn tile(id: &str, spec: InfoSpec) -> InfoTile {
    InfoTile {
        id: id.into(),
        spec,
        wide: 1,
    }
}

fn disk_tile(id: &str, path: Option<&str>) -> InfoTile {
    let mut spec = spec(Shows::Disk);
    spec.path = path.map(str::to_string);
    tile(id, spec)
}

fn limit_tile(id: &str) -> InfoTile {
    let mut spec = spec(Shows::Limit);
    spec.provider = Some("claude".into());
    spec.period = Some(Period::FiveHours);
    tile(id, spec)
}

fn days_tile(id: &str, date: &str) -> InfoTile {
    let mut spec = spec(Shows::Days);
    spec.date = Some(date.into());
    tile(id, spec)
}

fn city_tile(id: &str, zone: &str) -> InfoTile {
    let mut spec = spec(Shows::City);
    spec.zone = Some(zone.into());
    tile(id, spec)
}

fn disk_of(mount: &str, total_gb: u64, used_gb: u64) -> DiskUsage {
    DiskUsage {
        mount: mount.into(),
        total_bytes: total_gb * GB,
        used_bytes: used_gb * GB,
    }
}

fn claude_at(percent: f64) -> UsageSnapshot {
    UsageSnapshot {
        fetched_at_ms: NOON_MS,
        providers: vec![ProviderUsage {
            id: "claude".into(),
            state: UsageState::Ok as i32,
            updated_at_ms: NOON_MS,
            groups: vec![UsageGroup {
                id: "plan".into(),
                label: String::new(),
                windows: vec![UsageWindow {
                    kind: WindowKind::FiveHour as i32,
                    used_percent: percent,
                    ..Default::default()
                }],
            }],
            ..Default::default()
        }],
    }
}

fn setup(
    base_ms: u64,
    tiles: Vec<InfoTile>,
    disks: Vec<DiskUsage>,
) -> (InfoService, Arc<FakeSources>, Arc<FakeButtons>) {
    let sources = Arc::new(FakeSources::new(base_ms, disks));
    let buttons = Arc::new(FakeButtons(Mutex::new(tiles)));
    let service = InfoService::new(sources.clone(), buttons.clone());
    (service, sources, buttons)
}

/// Lets the tasks run until they wait for the clock.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(10)).await;
}

fn value_of(
    states: &watch::Receiver<Vec<deck_protocol::MacroState>>,
    id: &str,
) -> Option<InfoValue> {
    states
        .borrow()
        .iter()
        .find(|state| state.macro_id == id)
        .and_then(|state| state.info.clone())
}

#[tokio::test(start_paused = true)]
async fn nothing_is_read_or_asked_while_no_info_tile_exists() {
    let (service, sources, _buttons) = setup(NOON_MS, Vec::new(), vec![disk_of("/", 100, 10)]);
    let watch = service.watch();
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert_eq!(sources.disk_reads(), 0);
    assert_eq!(sources.holders(), 0);
    assert!(watch.states.borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn disks_are_read_only_while_watched_and_every_thirty_seconds() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", None)],
        vec![disk_of("/", 100, 10)],
    );
    let watch = service.watch();
    settle().await;
    assert_eq!(sources.disk_reads(), 1);
    tokio::time::sleep(Duration::from_millis(29_500)).await;
    assert_eq!(sources.disk_reads(), 1);
    tokio::time::sleep(Duration::from_millis(1_000)).await;
    assert_eq!(sources.disk_reads(), 2);
    drop(watch);
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert_eq!(sources.disk_reads(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_disk_tile_shows_the_disk_of_its_path() {
    let (service, _sources, _buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", Some("/data"))],
        vec![disk_of("/data", 1000, 500)],
    );
    let watch = service.watch();
    settle().await;
    let shown = value_of(&watch.states, "disk").expect("the disk is read");
    assert_eq!(shown.value, "50%");
    assert_eq!(shown.line, "500 GB free");
}

#[tokio::test(start_paused = true)]
async fn a_changed_registry_shows_within_a_second() {
    let (service, _sources, buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", Some("/data"))],
        vec![disk_of("/data", 1000, 500)],
    );
    let watch = service.watch();
    settle().await;
    assert!(value_of(&watch.states, "disk").is_some());
    *buttons.0.lock().unwrap() = vec![disk_tile("disk", Some("/"))];
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let shown = value_of(&watch.states, "disk").expect("the tile is still there");
    assert_eq!(shown.value, "");
    assert_eq!(shown.line, "Not found");
    assert_eq!(shown.kind, deck_protocol::InfoKind::NoAnswer as i32);

    *buttons.0.lock().unwrap() = Vec::new();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(watch.states.borrow().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_limit_tile_holds_the_usage_demand_only_while_it_exists_and_is_watched() {
    let (service, sources, buttons) = setup(NOON_MS, vec![limit_tile("left")], Vec::new());
    let watch = service.watch();
    settle().await;
    assert_eq!(sources.holders(), 1);

    *buttons.0.lock().unwrap() = Vec::new();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(sources.holders(), 0);

    *buttons.0.lock().unwrap() = vec![limit_tile("left")];
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(sources.holders(), 1);

    drop(watch);
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(sources.holders(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_limit_tile_shows_the_percent_as_the_usage_changes() {
    let (service, sources, _buttons) = setup(NOON_MS, vec![limit_tile("left")], Vec::new());
    let watch = service.watch();
    settle().await;
    sources.usage.send_replace(claude_at(43.0));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let shown = value_of(&watch.states, "left").expect("the limit is read");
    assert_eq!(shown.value, "43%");
    assert_eq!(shown.line, "5 hours");
}

#[tokio::test(start_paused = true)]
async fn a_new_watcher_gets_the_last_values_at_once() {
    let (service, _sources, _buttons) = setup(
        NOON_MS,
        vec![city_tile("paris", "Europe/Paris")],
        Vec::new(),
    );
    let first = service.watch();
    settle().await;
    assert_eq!(
        value_of(&first.states, "paris").expect("the city").zone,
        "Europe/Paris"
    );
    drop(first);
    tokio::time::sleep(Duration::from_secs(5)).await;

    let second = service.watch();
    let kept = value_of(&second.states, "paris");
    assert_eq!(
        kept.expect("the last value is there at once").zone,
        "Europe/Paris"
    );
}

/// The last values are read without asking: they stay after the watch ends, and nobody asks
/// for them while no device watches.
#[tokio::test(start_paused = true)]
async fn last_values_are_read_without_asking_and_stay_after_the_watch() {
    let (service, _sources, _buttons) = setup(
        NOON_MS,
        vec![city_tile("paris", "Europe/Paris")],
        Vec::new(),
    );
    let (none, asked) = service.last_values();
    assert!(none.is_empty() && !asked, "nothing is read before a watch");
    let watch = service.watch();
    settle().await;
    let (during, asked) = service.last_values();
    assert!(asked, "a device watches");
    let zone = during
        .iter()
        .find(|state| state.macro_id == "paris")
        .and_then(|state| state.info.as_ref())
        .map(|value| value.zone.clone());
    assert_eq!(zone.as_deref(), Some("Europe/Paris"));
    drop(watch);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (kept, asked) = service.last_values();
    assert!(!asked, "nobody watches now");
    assert!(
        kept.iter()
            .any(|state| state.macro_id == "paris" && state.info.is_some()),
        "the last value stays"
    );
}

#[tokio::test(start_paused = true)]
async fn only_a_changed_list_is_published() {
    let (service, _sources, _buttons) = setup(
        NOON_MS,
        vec![
            city_tile("paris", "Europe/Paris"),
            days_tile("xmas", "2027-01-01"),
        ],
        Vec::new(),
    );
    let mut watch = service.watch();
    settle().await;
    watch.states.borrow_and_update();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!watch.states.has_changed().unwrap());
}

#[tokio::test(start_paused = true)]
async fn days_is_made_anew_at_the_pc_midnight() {
    let (service, _sources, _buttons) = setup(
        BEFORE_MIDNIGHT_MS,
        vec![days_tile("tomorrow", "2026-12-28")],
        Vec::new(),
    );
    let watch = service.watch();
    settle().await;
    assert_eq!(
        value_of(&watch.states, "tomorrow").expect("days").value,
        "1 day"
    );
    tokio::time::sleep(Duration::from_secs(61)).await;
    assert_eq!(
        value_of(&watch.states, "tomorrow").expect("days").value,
        "Today"
    );
}

#[tokio::test(start_paused = true)]
async fn a_limit_not_read_yet_has_no_value_until_the_first_answer() {
    let (service, sources, _buttons) = setup(NOON_MS, vec![limit_tile("left")], Vec::new());
    let watch = service.watch();
    settle().await;
    // The usage service's first state, before anybody has been asked: stale, never read.
    sources.usage.send_replace(UsageSnapshot {
        fetched_at_ms: NOON_MS,
        providers: vec![ProviderUsage {
            id: "claude".into(),
            state: UsageState::Stale as i32,
            updated_at_ms: 0,
            ..Default::default()
        }],
    });
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let state = watch
        .states
        .borrow()
        .iter()
        .find(|state| state.macro_id == "left")
        .cloned()
        .expect("the tile has a state");
    assert_eq!(state.info, None, "nothing is known yet: no value is shown");

    sources.usage.send_replace(claude_at(43.0));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(
        value_of(&watch.states, "left").expect("the answer").value,
        "43%"
    );
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_list_is_not_published_again_when_only_the_times_move() {
    let (service, _sources, _buttons) = setup(
        NOON_MS,
        vec![
            disk_tile("disk", None),
            days_tile("xmas", "2027-01-01"),
            city_tile("paris", "Europe/Paris"),
        ],
        vec![disk_of("/", 1000, 500)],
    );
    let mut watch = service.watch();
    settle().await;
    watch.states.borrow_and_update();
    // Five minutes: the disk is read ten times with the same numbers, and the minute passes.
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_secs(10)).await;
    }
    assert!(
        !watch.states.has_changed().unwrap(),
        "the same readings were published again"
    );
}

#[tokio::test(start_paused = true)]
async fn a_limit_read_again_with_the_same_numbers_is_not_published() {
    let (service, sources, _buttons) = setup(NOON_MS, vec![limit_tile("left")], Vec::new());
    let mut watch = service.watch();
    settle().await;
    sources.usage.send_replace(claude_at(43.0));
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    watch.states.borrow_and_update();

    let mut read_again = claude_at(43.0);
    read_again.providers[0].updated_at_ms = NOON_MS + 60_000;
    sources.usage.send_replace(read_again);
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(
        !watch.states.has_changed().unwrap(),
        "the same numbers were published again"
    );
}

fn pr(repo: &str, number: u64, checks: Checks) -> Pr {
    Pr {
        repo: repo.to_string(),
        number,
        title: "A change".to_string(),
        checks,
    }
}

fn github_view(state: GithubState) -> GithubView {
    GithubView {
        state,
        reading: Some((
            Graph {
                reviews: vec![
                    pr("acme/notes", 1, Checks::None),
                    pr("acme/web", 2, Checks::None),
                ],
                mine: vec![pr("acme/notes", 3, Checks::Failed)],
                ..Default::default()
            },
            NOON_MS,
        )),
        projects: Vec::new(),
        ..Default::default()
    }
}

fn calendar_view() -> CalendarView {
    CalendarView {
        state: CalendarState::Connected,
        read_at_ms: Some(NOON_MS),
        meetings: vec![(NOON_MS + 90 * 60 * 1000, "Team call".to_string())],
    }
}

fn shown(watch: &InfoWatch, id: &str) -> Option<deck_protocol::InfoValue> {
    watch
        .states
        .borrow()
        .iter()
        .find(|state| state.macro_id == id)
        .and_then(|state| state.info.clone())
}

fn github_and_calendar_tiles() -> Vec<InfoTile> {
    vec![
        tile("reviews", spec(Shows::Reviews)),
        tile("build", spec(Shows::Build)),
        tile("meeting", spec(Shows::Meeting)),
    ]
}

#[tokio::test(start_paused = true)]
async fn the_github_and_calendar_tiles_show_what_the_connections_read() {
    let (service, sources, _buttons) = setup(NOON_MS, github_and_calendar_tiles(), Vec::new());
    sources.set_views(github_view(GithubState::SignedIn), calendar_view());
    let watch = service.watch();
    settle().await;
    assert_eq!(shown(&watch, "reviews").unwrap().value, "2");
    let build = shown(&watch, "build").unwrap();
    assert_eq!(
        (build.value.as_str(), build.line.as_str(), build.warn),
        ("Failed", "notes", true)
    );
    let meeting = shown(&watch, "meeting").unwrap();
    assert_eq!(
        (meeting.value.as_str(), meeting.line.as_str()),
        ("13:30", "Team call")
    );
}

#[tokio::test(start_paused = true)]
async fn a_change_of_what_the_connections_read_shows_at_the_next_look() {
    let (service, sources, _buttons) = setup(NOON_MS, github_and_calendar_tiles(), Vec::new());
    sources.set_views(github_view(GithubState::SignedIn), calendar_view());
    let watch = service.watch();
    settle().await;
    assert_eq!(shown(&watch, "reviews").unwrap().value, "2");

    sources.set_views(github_view(GithubState::NotSignedIn), calendar_view());
    tokio::time::sleep(Duration::from_secs(2)).await;
    let reviews = shown(&watch, "reviews").unwrap();
    assert_eq!(
        (reviews.value.as_str(), reviews.line.as_str()),
        ("", "Not signed in")
    );
}

/// Counts a hold of a connection's tiles, as the alert service's watch does.
struct TilesHeld(Arc<AtomicUsize>);

impl TilesHeld {
    fn new(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(count))
    }
}

impl Drop for TilesHeld {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[tokio::test]
async fn a_preview_shows_a_value_and_stores_and_watches_nothing() {
    let (service, sources, _buttons) = setup(NOON_MS, Vec::new(), vec![disk_of("/", 100, 10)]);
    let preview = service.previewing();
    let shown = preview.value(&spec(Shows::Disk), 1).await.expect("a value");
    assert_eq!(
        (shown.value.as_str(), shown.line.as_str()),
        ("10%", "90 GB free")
    );
    assert_eq!(sources.disk_reads(), 1, "one reading for the preview");
    assert_eq!(sources.holders(), 0, "no usage demand is held for a disk");
    assert!(
        service.inner.values.borrow().is_empty(),
        "nothing is stored"
    );
}

#[tokio::test]
async fn a_preview_holds_the_usage_only_for_a_limit_and_the_tiles_only_for_github_and_the_calendar()
{
    let (service, sources, _buttons) = setup(NOON_MS, Vec::new(), Vec::new());
    let preview = service.previewing();
    let _ = preview.value(&spec(Shows::Limit), 1).await;
    assert_eq!(
        sources.holders(),
        1,
        "a limit holds the usage while asked last"
    );
    let _ = preview.value(&spec(Shows::Disk), 1).await;
    assert_eq!(sources.holders(), 0, "another kind lets it go");

    let _ = preview.value(&spec(Shows::Reviews), 1).await;
    assert_eq!(
        sources.tiles_held(),
        1,
        "reviews hold GitHub's tiles for this PC"
    );
    let _ = preview.value(&spec(Shows::Meeting), 1).await;
    assert_eq!(
        sources.tiles_held(),
        1,
        "meeting holds the calendar's, in place of GitHub's"
    );
    let _ = preview.value(&spec(Shows::Days), 1).await;
    assert_eq!(sources.tiles_held(), 0);

    let _ = preview.value(&spec(Shows::Limit), 1).await;
    assert_eq!(sources.holders(), 1);
    drop(preview);
    assert_eq!(
        sources.holders(),
        0,
        "dropping the preview lets everything go"
    );
}

#[tokio::test]
async fn a_preview_of_github_has_no_value_until_it_is_read() {
    let (service, sources, _buttons) = setup(NOON_MS, Vec::new(), Vec::new());
    let preview = service.previewing();
    assert!(
        preview.value(&spec(Shows::Reviews), 1).await.is_none(),
        "not read yet: no value"
    );
    sources.set_views(github_view(GithubState::SignedIn), calendar_view());
    assert_eq!(
        preview
            .value(&spec(Shows::Reviews), 1)
            .await
            .expect("read")
            .value,
        "2"
    );
}

#[tokio::test]
async fn a_preview_of_a_script_runs_it_once_per_call_and_stores_nothing() {
    let (service, _sources, _buttons) = setup(NOON_MS, Vec::new(), Vec::new());
    let mut script = spec(Shows::Script);
    script.interpreter = Some(crate::macros::script::Interpreter::Sh);
    script.script = Some("echo 3 new mails".to_string());
    script.warn_over = Some(2);
    let preview = service.previewing();
    let shown = preview.value(&script, 1).await.expect("a value");
    assert_eq!(shown.value, "3 new mails");
    assert!(shown.warn);
    assert!(
        service.inner.scripts.values(0).is_empty(),
        "nothing is stored"
    );
    assert_eq!(service.inner.scripts.version(), 0, "no change is recorded");
}

#[tokio::test]
async fn dropping_the_value_of_a_running_preview_ends_its_script() {
    let (service, _sources, _buttons) = setup(NOON_MS, Vec::new(), Vec::new());
    let mut script = spec(Shows::Script);
    script.interpreter = Some(crate::macros::script::Interpreter::Sh);
    script.script = Some("sleep 30".to_string());
    let preview = service.previewing();
    let asked = tokio::time::timeout(Duration::from_millis(300), preview.value(&script, 1)).await;
    assert!(
        asked.is_err(),
        "the script is still running when the window stops waiting"
    );
    for _ in 0..200 {
        if service.inner.scripts.permits_free() == crate::infos::script::AT_ONCE {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the run's permit came back");
}

#[tokio::test(start_paused = true)]
async fn github_and_the_calendar_are_asked_only_while_a_tile_of_their_kind_exists() {
    let (service, sources, buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", None)],
        vec![disk_of("/", 100, 10)],
    );
    let watch = service.watch();
    settle().await;
    tokio::time::sleep(Duration::from_secs(20)).await;
    assert_eq!(
        sources.asks.load(Ordering::SeqCst),
        0,
        "no tile of their kind: nothing asked"
    );
    buttons
        .0
        .lock()
        .unwrap()
        .push(tile("reviews", spec(Shows::Reviews)));
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        sources.asks.load(Ordering::SeqCst) >= 1,
        "a reviews tile asks GitHub"
    );
    drop(watch);
}

#[tokio::test(start_paused = true)]
async fn a_new_release_tile_asks_for_its_project_at_once_and_only_once() {
    let mut release = spec(Shows::Release);
    release.project = Some("acme/site".to_string());
    let (service, sources, _buttons) = setup(NOON_MS, vec![tile("release", release)], Vec::new());
    let _watch = service.watch();
    settle().await;
    let asks = sources.read_asks.lock().unwrap().clone();
    assert_eq!(asks, vec![vec!["acme/site".to_string()]]);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        sources.read_asks.lock().unwrap().len(),
        1,
        "the tile is known now"
    );
}

#[tokio::test(start_paused = true)]
async fn the_chats_are_watched_from_the_first_chats_tile_until_the_last_watcher_goes() {
    let (service, sources, buttons) = setup(NOON_MS, Vec::new(), Vec::new());
    let chats = crate::chats::ChatService::new(Vec::new());
    *sources.chats.lock().unwrap() = Some(chats.clone());
    let _watch = service.watch();
    // The reader looks once a second: a changed list of tiles shows within two seconds.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(chats.watchers(), 0, "no chats tile: no chat is read");

    let mut newest = spec(Shows::NewestChat);
    newest.provider = Some("claude".to_string());
    buttons
        .0
        .lock()
        .unwrap()
        .push(tile("newest", newest.clone()));
    // The reader looks once a second: a changed list of tiles shows within two seconds.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(chats.watchers(), 1, "the first chats tile starts the watch");

    newest.provider = Some("opencode".to_string());
    buttons.0.lock().unwrap().push(tile("second", newest));
    // The reader looks once a second: a changed list of tiles shows within two seconds.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(chats.watchers(), 1, "a second tile needs no second watch");

    buttons.0.lock().unwrap().clear();
    // The reader looks once a second: a changed list of tiles shows within two seconds.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        chats.watchers(),
        0,
        "the last chats tile going ends the watch"
    );
}

fn internet_tile(id: &str) -> InfoTile {
    tile(
        id,
        InfoSpec {
            shows: Shows::Internet,
            ..spec(Shows::Internet)
        },
    )
}

fn reading(state: NetworkState, answer: Option<f64>) -> NetworkReading {
    NetworkReading {
        link: LinkKind::Wifi as i32,
        state: state as i32,
        answer_ms: answer,
        offline_since_ms: 0,
    }
}

#[tokio::test(start_paused = true)]
async fn the_internet_tile_shows_the_network_and_holds_its_asks_only_while_watched() {
    let (service, sources, _buttons) = setup(NOON_MS, vec![internet_tile("net")], Vec::new());
    sources.set_network(Some(reading(NetworkState::Works, Some(12.0))));
    let watch = service.watch();
    settle().await;
    let shown = value_of(&watch.states, "net").expect("the network is shown");
    assert_eq!(shown.value, "Works");
    assert_eq!(shown.line, "12 ms");
    assert_eq!(sources.network_holds(), 1);
    drop(watch);
    settle().await;
    assert_eq!(
        sources.network_holds(),
        0,
        "nobody watches: the asks let go"
    );
}

#[tokio::test(start_paused = true)]
async fn without_an_internet_tile_the_network_is_not_asked() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", None)],
        vec![disk_of("/", 100, 10)],
    );
    sources.set_network(Some(reading(NetworkState::Works, Some(12.0))));
    let _watch = service.watch();
    settle().await;
    assert_eq!(sources.network_holds(), 0);
}

#[tokio::test(start_paused = true)]
async fn the_window_watch_holds_the_github_tiles_while_such_a_tile_exists() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![tile("reviews", spec(Shows::Reviews))],
        Vec::new(),
    );
    let _here = service.watch_here();
    settle().await;
    assert_eq!(
        sources.tiles_held(),
        1,
        "the window's watch holds GitHub's tiles"
    );
}

#[tokio::test(start_paused = true)]
async fn the_window_watch_holds_the_calendar_tiles_while_a_meeting_tile_exists() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![tile("meeting", spec(Shows::Meeting))],
        Vec::new(),
    );
    let _here = service.watch_here();
    settle().await;
    assert_eq!(
        sources.tiles_held(),
        1,
        "the window's watch holds the calendar's tiles"
    );
}

#[tokio::test(start_paused = true)]
async fn a_device_watch_does_not_hold_the_tiles_of_this_pc() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![tile("reviews", spec(Shows::Reviews))],
        Vec::new(),
    );
    let _device = service.watch();
    settle().await;
    assert_eq!(
        sources.tiles_held(),
        0,
        "a device has its own right to the tiles"
    );
}

#[tokio::test(start_paused = true)]
async fn the_window_watch_holds_no_tiles_without_such_a_tile() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![disk_tile("disk", None)],
        vec![disk_of("/", 100, 10)],
    );
    let _here = service.watch_here();
    settle().await;
    assert_eq!(sources.tiles_held(), 0);
}

#[tokio::test(start_paused = true)]
async fn the_window_hold_lets_go_when_the_last_such_tile_goes() {
    let (service, sources, buttons) = setup(
        NOON_MS,
        vec![tile("reviews", spec(Shows::Reviews))],
        Vec::new(),
    );
    let _here = service.watch_here();
    let _device = service.watch();
    settle().await;
    assert_eq!(sources.tiles_held(), 1);
    buttons.0.lock().unwrap().clear();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(sources.tiles_held(), 0, "no GitHub tile is left");
}

#[tokio::test(start_paused = true)]
async fn the_window_hold_lets_go_when_the_window_watch_ends() {
    let (service, sources, _buttons) = setup(
        NOON_MS,
        vec![tile("reviews", spec(Shows::Reviews))],
        Vec::new(),
    );
    let here = service.watch_here();
    let _device = service.watch();
    settle().await;
    assert_eq!(sources.tiles_held(), 1);
    drop(here);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(sources.tiles_held(), 0, "the window has stopped watching");
}
