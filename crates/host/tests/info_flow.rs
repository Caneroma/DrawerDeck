//! Info tiles over the wire: what each device sees of a tile's value, what a device without
//! the right does not see, and nothing read while nobody watches the buttons. The disks
//! and the usage are pretended.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::infos::service::InfoSources;
use deck_host::macros::MacroRegistry;
use deck_host::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
use deck_protocol::{
    DiskUsage, InfoKind, MacroList, ProtocolError, ProviderUsage, Response, Scope,
    Stream as WatchStream, UsageGroup, UsageSnapshot, UsageState, UsageWindow, WatchRequest,
    WindowKind, event, request,
};
use tokio::sync::watch;

const GB: u64 = 1_000_000_000;

const MACROS: &str = r#"
[[macros]]
id = "room"
label = "Room"
kind = "info"

[macros.info]
shows = "disk"
path = "/data"

[[macros]]
id = "left"
label = "Left"
kind = "info"

[macros.info]
shows = "limit"
provider = "claude"
period = "five_hours"

[[macros]]
id = "days"
label = "Days"
kind = "info"

[macros.info]
shows = "days"
date = "2028-02-29"

[[macros]]
id = "paris"
label = "Paris"
kind = "info"

[macros.info]
shows = "city"
zone = "Europe/Paris"

[[macros]]
id = "echo"
label = "Echo"
command = "echo"
args = ["hello"]
"#;

/// Pretended disks and usage, and a count of what was asked of them.
struct Pretend {
    disk_reads: AtomicUsize,
    usage: watch::Sender<UsageSnapshot>,
    holders: WatcherCount,
}

impl Pretend {
    fn new() -> Arc<Self> {
        let now = now_ms();
        let claude = ProviderUsage {
            id: "claude".into(),
            state: UsageState::Ok as i32,
            updated_at_ms: now,
            groups: vec![UsageGroup {
                id: "plan".into(),
                label: String::new(),
                windows: vec![UsageWindow {
                    kind: WindowKind::FiveHour as i32,
                    used_percent: 43.0,
                    ..Default::default()
                }],
            }],
            ..Default::default()
        };
        let (usage, _) = watch::channel(UsageSnapshot {
            fetched_at_ms: now,
            providers: vec![claude],
        });
        Arc::new(Self {
            disk_reads: AtomicUsize::new(0),
            usage,
            holders: new_watcher_count(),
        })
    }

    fn disk_reads(&self) -> usize {
        self.disk_reads.load(Ordering::SeqCst)
    }

    fn holders(&self) -> usize {
        *self.holders.borrow()
    }
}

impl InfoSources for Pretend {
    fn disks(&self) -> Vec<DiskUsage> {
        self.disk_reads.fetch_add(1, Ordering::SeqCst);
        vec![DiskUsage {
            mount: "/data".into(),
            total_bytes: 1000 * GB,
            used_bytes: 940 * GB,
        }]
    }

    fn usage(&self) -> watch::Receiver<UsageSnapshot> {
        self.usage.subscribe()
    }

    fn usage_guard(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.holders)
    }

    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn offset_secs(&self, _utc_secs: i64) -> i32 {
        0
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

/// Two paired devices: the first has the macros right only; the second has the system and
/// usage rights too, and may run buttons.
async fn start(sources: Arc<Pretend>) -> (Harness, DeviceCreds, String, DeviceCreds, String) {
    let watcher = DeviceCreds::generate();
    let full = DeviceCreds::generate();
    let registry = MacroRegistry::from_toml(MACROS).expect("valid macros");
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        pre_paired: Some(PrePairedDevice {
            name: "Watcher Phone".to_string(),
            public_key_der: watcher.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }),
        also_paired: vec![PrePairedDevice {
            name: "Full Phone".to_string(),
            public_key_der: full.public_key_der.clone(),
            scopes: vec![
                Scope::MacrosRead,
                Scope::MacrosRun,
                Scope::SystemRead,
                Scope::UsageRead,
            ],
        }],
        infos: Some(sources),
        ..HostOptions::default()
    })
    .await;
    let watcher_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired device")
        .device_id
        .clone();
    let full_id = harness.also_paired[0].device_id.clone();
    (harness, watcher, watcher_id, full, full_id)
}

async fn connect(harness: &Harness, creds: &DeviceCreds, device_id: &str) -> TestClient {
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

async fn watch_buttons(client: &mut TestClient) {
    let response = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(response.ok, "{response:?}");
}

/// The first list that has the values of all the info tiles.
async fn list_with_values(client: &mut TestClient) -> MacroList {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(event::Body::MacroList(list)) = client.recv_event().await.body {
                let has = |id: &str| {
                    list.states
                        .iter()
                        .any(|state| state.macro_id == id && state.info.is_some())
                };
                if has("room") && has("left") && has("days") && has("paris") {
                    return list;
                }
            }
        }
    })
    .await
    .expect("the info values arrive")
}

fn value_of(list: &MacroList, id: &str) -> deck_protocol::InfoValue {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .and_then(|state| state.info.clone())
        .expect(id)
}

fn error_code(response: &Response) -> String {
    assert!(!response.ok, "expected an error: {response:?}");
    response
        .error
        .as_ref()
        .map(|e: &ProtocolError| e.code.clone())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_device_without_the_system_or_usage_right_never_gets_their_values() {
    let sources = Pretend::new();
    let (harness, watcher, watcher_id, full, full_id) = start(sources.clone()).await;

    let mut watcher_client = connect(&harness, &watcher, &watcher_id).await;
    watch_buttons(&mut watcher_client).await;
    let list = list_with_values(&mut watcher_client).await;
    let room = value_of(&list, "room");
    assert_eq!(room.kind, InfoKind::Old as i32);
    assert_eq!(room.line, "Off on this device");
    assert_eq!(room.value, "");
    let left = value_of(&list, "left");
    assert_eq!(left.line, "Off on this device");
    assert_eq!(value_of(&list, "days").kind, InfoKind::Ok as i32);
    assert_eq!(value_of(&list, "paris").zone, "Europe/Paris");
    let sent = format!("{list:?}");
    for secret in ["94%", "Almost full", "/data", "43%", "5 hours", "claude"] {
        assert!(
            !sent.contains(secret),
            "{secret} reached the device: {sent}"
        );
    }

    let mut full_client = connect(&harness, &full, &full_id).await;
    watch_buttons(&mut full_client).await;
    let list = list_with_values(&mut full_client).await;
    assert_eq!(value_of(&list, "room").value, "94%");
    assert_eq!(value_of(&list, "room").line, "Almost full");
    assert_eq!(value_of(&list, "left").value, "43%");

    let run = full_client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "room".into(),
                ..Default::default()
            }),
        )
        .await;
    assert_eq!(error_code(&run), "INVALID_ARGUMENT");
}

#[tokio::test]
async fn nothing_is_read_before_a_device_watches_and_nothing_after_the_last_leaves() {
    let sources = Pretend::new();
    let (harness, _watcher, _watcher_id, full, full_id) = start(sources.clone()).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(sources.disk_reads(), 0);
    assert_eq!(sources.holders(), 0);

    let mut client = connect(&harness, &full, &full_id).await;
    watch_buttons(&mut client).await;
    list_with_values(&mut client).await;
    assert!(sources.disk_reads() >= 1);
    assert_eq!(sources.holders(), 1);

    drop(client);
    tokio::time::timeout(Duration::from_secs(10), async {
        while sources.holders() != 0 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the usage demand is let go when the last device leaves");
}

/// Invented GitHub answers: one project, two reviews, one failing build of mine.
#[cfg(unix)]
const LEDGER_GRAPH: &str = r#"{"data":{
  "reviews":{"nodes":[{"number":3,"title":"Ledger page","repository":{"nameWithOwner":"acme/ledger"}},{"number":4,"title":"Ledger totals","repository":{"nameWithOwner":"acme/ledger"}}]},
  "mine":{"nodes":[{"number":9,"title":"Broken build","repository":{"nameWithOwner":"acme/ledger"},
    "commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"FAILURE"}}}]}}]}}}"#;

/// A fake `gh` answering from the files of `dir`, as the GitHub tests have it.
#[cfg(unix)]
fn fake_gh(dir: &std::path::Path) -> std::path::PathBuf {
    let d = dir.display();
    let script = format!(
        "#!/bin/sh\n\
         case \"$*\" in\n\
           \"auth status --json hosts\") cat \"{d}/status.json\" ;;\n\
           \"api graphql\"*) cat \"{d}/graph.json\" ;;\n\
           \"api notifications\"*) cat \"{d}/notifications.json\" ;;\n\
           *) echo 'unexpected call' >&2; exit 2 ;;\n\
         esac\n"
    );
    let path = dir.join("gh");
    common::write_program(&path, &script);
    path
}

/// The tiles of the end-to-end test: GitHub's two, and three scripts: one that prints a
/// line, one that fails and one that hangs. The first one appends a line to `runs` at each run.
#[cfg(unix)]
fn scripted_macros(runs: &std::path::Path) -> String {
    let runs = runs.display();
    format!(
        r#"
[[macros]]
id = "reviews"
label = "Reviews"
kind = "info"

[macros.info]
shows = "reviews"

[[macros]]
id = "build"
label = "Build"
kind = "info"

[macros.info]
shows = "build"

[[macros]]
id = "mail"
label = "Mail"
kind = "info"

[macros.info]
shows = "script"
interpreter = "sh"
script = "echo run >> '{runs}'\necho '3 new mails'"
every = 10
warn_over = 2

[[macros]]
id = "broken"
label = "Broken"
kind = "info"

[macros.info]
shows = "script"
interpreter = "sh"
script = "exit 1"

[[macros]]
id = "hang"
label = "Hang"
kind = "info"

[macros.info]
shows = "script"
interpreter = "sh"
script = "sleep 30"
"#
    )
}

/// Waits for a list that `wanted` accepts.
#[cfg(unix)]
async fn until_list(
    client: &mut TestClient,
    what: &str,
    wanted: impl Fn(&MacroList) -> bool,
) -> MacroList {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(15);
    let mut last = None;
    loop {
        let event = client.event_within(Duration::from_millis(100)).await;
        if let Some(event::Body::MacroList(list)) = event.and_then(|event| event.body) {
            if wanted(&list) {
                return list;
            }
            last = Some(list);
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what}: the wanted list did not arrive; last: {last:?}"
        );
    }
}

#[cfg(unix)]
fn has_info(list: &MacroList, id: &str) -> bool {
    list.states
        .iter()
        .any(|state| state.macro_id == id && state.info.is_some())
}

#[cfg(unix)]
#[tokio::test]
async fn github_tiles_reach_only_a_device_of_the_list_and_scripts_run_only_while_watched() {
    use deck_host::connections::GITHUB;

    let dir = tempfile::tempdir().expect("temp dir");
    let runs = dir.path().join("runs");
    let gh = fake_gh(dir.path());
    std::fs::write(dir.path().join("status.json"), r#"{"hosts":{"github.com":[{"active":true,"host":"github.com","login":"example-user","state":"success"}]}}"#).expect("status");
    std::fs::write(dir.path().join("graph.json"), LEDGER_GRAPH).expect("graph");
    std::fs::write(dir.path().join("notifications.json"), "[]").expect("notifications");

    let watcher = DeviceCreds::generate();
    let listed = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(&scripted_macros(&runs)).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Watcher Phone".to_string(),
            public_key_der: watcher.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }),
        also_paired: vec![PrePairedDevice {
            name: "Listed Phone".to_string(),
            public_key_der: listed.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }],
        github: Some(gh),
        ..HostOptions::default()
    })
    .await;
    let watcher_id = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let listed_id = harness.also_paired[0].device_id.clone();
    assert!(!runs.exists(), "nothing runs before a device watches");
    let mut other = connect(&harness, &watcher, &watcher_id).await;
    watch_buttons(&mut other).await;
    let mut in_list = connect(&harness, &listed, &listed_id).await;
    watch_buttons(&mut in_list).await;
    harness
        .alerts
        .set_connection(GITHUB, true, std::slice::from_ref(&listed_id))
        .expect("GitHub on");

    let all_there = |list: &MacroList| {
        ["reviews", "build", "mail", "broken", "hang"]
            .iter()
            .all(|id| has_info(list, id))
    };
    let shown = until_list(&mut in_list, "first values", |list| {
        all_there(list) && value_of(list, "reviews").kind == InfoKind::Ok as i32
    })
    .await;
    assert_eq!(value_of(&shown, "reviews").value, "2");
    let build = value_of(&shown, "build");
    assert_eq!(
        (build.value.as_str(), build.line.as_str(), build.warn),
        ("Failed", "ledger", true)
    );
    let mail = value_of(&shown, "mail");
    assert_eq!(
        (mail.value.as_str(), mail.kind),
        ("3 new mails", InfoKind::Ok as i32)
    );
    assert!(mail.warn, "3 is over 2");
    assert_eq!(value_of(&shown, "broken").kind, InfoKind::NoAnswer as i32);

    let outside = until_list(&mut other, "outside the list", all_there).await;
    let reviews = value_of(&outside, "reviews");
    assert_eq!(
        (reviews.value.as_str(), reviews.line.as_str()),
        ("", "Off on this device")
    );
    assert!(
        !format!("{outside:?}").contains("ledger"),
        "the project's name never reaches the device outside the list"
    );
    assert!(
        !format!("{outside:?}").contains("Broken build"),
        "a matter's title never reaches it"
    );

    // A switch in the window counts at once: off, then on again.
    harness
        .alerts
        .set_connection(GITHUB, false, std::slice::from_ref(&listed_id))
        .expect("GitHub off");
    until_list(&mut in_list, "switched off", |list| {
        value_of(list, "reviews").line == "Off on this device"
    })
    .await;
    harness
        .alerts
        .set_connection(GITHUB, true, std::slice::from_ref(&listed_id))
        .expect("GitHub on again");
    until_list(&mut in_list, "switched on", |list| {
        value_of(list, "reviews").value == "2"
    })
    .await;

    // The hanging script is ended at its ten seconds: no value, and "Last try" in its line.
    // Its state came with the watcher's list above, the one that had every value.
    let hang = value_of(&outside, "hang");
    assert_eq!(hang.kind, InfoKind::NoAnswer as i32);
    assert!(hang.line.starts_with("Last try "), "{}", hang.line);

    // The script ran while watched, and nothing runs once the last device has left.
    drop(other);
    drop(in_list);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let before = std::fs::read_to_string(&runs)
        .expect("the script ran")
        .lines()
        .count();
    assert!(before >= 1, "the script ran while watched");
    tokio::time::sleep(Duration::from_secs(11)).await;
    let after = std::fs::read_to_string(&runs)
        .expect("the runs")
        .lines()
        .count();
    assert_eq!(before, after, "no run after the last device left");
}

/// A device outside the lists learns that GitHub's and the calendar's tiles are off, even
/// while nothing was read at all.
#[cfg(unix)]
#[tokio::test]
async fn a_device_outside_the_lists_is_off_for_github_and_the_calendar_before_any_reading() {
    const TILES: &str = r#"
[[macros]]
id = "reviews"
label = "Reviews"
kind = "info"

[macros.info]
shows = "reviews"

[[macros]]
id = "meeting"
label = "Meeting"
kind = "info"

[macros.info]
shows = "meeting"
"#;
    let watcher = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(TILES).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Watcher Phone".to_string(),
            public_key_der: watcher.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }),
        ..HostOptions::default()
    })
    .await;
    let watcher_id = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = connect(&harness, &watcher, &watcher_id).await;
    watch_buttons(&mut client).await;
    let list = until_list(&mut client, "off before a reading", |list| {
        has_info(list, "reviews") && has_info(list, "meeting")
    })
    .await;
    for id in ["reviews", "meeting"] {
        let value = value_of(&list, id);
        assert_eq!(value.line, "Off on this device", "{id}");
        assert_eq!(value.value, "", "{id}");
    }
}

const INTERNET: &str = r#"
[[macros]]
id = "net"
label = "Internet"
kind = "info"

[macros.info]
shows = "internet"
"#;

#[tokio::test]
async fn the_internet_tile_gets_the_network_of_the_server() {
    let watcher = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(INTERNET).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Watcher Phone".to_string(),
            public_key_der: watcher.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::SystemRead],
        }),
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired device")
        .device_id
        .clone();
    let mut client = connect(&harness, &watcher, &device_id).await;
    watch_buttons(&mut client).await;
    let value = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let Some(event::Body::MacroList(list)) = client.recv_event().await.body else {
                continue;
            };
            let info = list
                .states
                .iter()
                .find(|state| state.macro_id == "net")
                .and_then(|state| state.info.clone());
            if let Some(info) = info.filter(|info| !info.value.is_empty()) {
                return info;
            }
        }
    })
    .await
    .expect("the Internet tile gets a value");
    assert_eq!(value.value, "Works");
}
