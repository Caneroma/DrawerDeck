//! A connection's info tiles when its list changes: a device taken off GitHub's list loses
//! the value of a GitHub tile at once, also when the catalogue changes in the same moment.
//! The clock is paused, so that the next build cannot come from the one-second recheck.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use deck_protocol::{
    DiskUsage, Envelope, Event, InfoKind, InfoValue, MacroList, UsageSnapshot, envelope, event,
};
use prost::Message as _;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::Message;

use super::{Lists, forward_macros};
use crate::alerts::service::AlertService;
use crate::chats::ChatService;
use crate::connections::GITHUB;
use crate::connections::github::parse::Graph;
use crate::connections::store::ConnectionsStore;
use crate::infos::InfoRights;
use crate::infos::service::{InfoService, InfoSources};
use crate::infos::values::{CalendarView, GithubState, GithubView};
use crate::levels::outputs::Outputs;
use crate::levels::{LevelButtons, LevelService, LevelTools, Stream};
use crate::macros::level::LevelSpec;
use crate::macros::{MacroRegistry, MacroService, MacroSettings};
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};
use deck_protocol::Modifier;

const CATALOG: &str = r#"
[[macros]]
id = "prs"
label = "PRs"
kind = "info"

[macros.info]
shows = "reviews"
"#;

const DEVICE: &str = "Phone";

/// Nothing to read: the levels and their tools are not needed here.
struct NoTools;

#[async_trait]
impl LevelTools for NoTools {
    async fn pc(&self) -> Option<f64> {
        None
    }
    async fn set_pc(&self, _value: f64) -> bool {
        false
    }
    async fn mic(&self) -> Option<f64> {
        None
    }
    async fn set_mic(&self, _value: f64) -> bool {
        false
    }
    async fn light(&self) -> Option<f64> {
        None
    }
    async fn set_light(&self, _value: f64) -> bool {
        false
    }
    async fn streams(&self, _command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        None
    }
    async fn set_stream(&self, _id: u64, _value: f64) -> bool {
        false
    }
    async fn press(&self, _modifiers: &[Modifier], _key: &str) -> bool {
        false
    }
    fn keys_available(&self) -> bool {
        false
    }
    async fn outputs(&self) -> Option<Outputs> {
        None
    }
}

struct NoButtons;

impl LevelButtons for NoButtons {
    fn all(&self) -> Vec<(String, LevelSpec)> {
        Vec::new()
    }
    fn spec(&self, _macro_id: &str) -> Option<LevelSpec> {
        None
    }
}

/// GitHub reads one review, pretended; no disks, and the usage is never asked for.
struct Sources {
    usage: watch::Sender<UsageSnapshot>,
    holders: WatcherCount,
}

impl InfoSources for Sources {
    fn disks(&self) -> Vec<DiskUsage> {
        Vec::new()
    }
    fn usage(&self) -> watch::Receiver<UsageSnapshot> {
        self.usage.subscribe()
    }
    fn usage_guard(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.holders)
    }
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or_default()
    }
    fn offset_secs(&self, _utc_secs: i64) -> i32 {
        0
    }
    fn github(&self) -> GithubView {
        GithubView {
            state: GithubState::SignedIn,
            reading: Some((Graph::default(), self.now_ms())),
            projects: Vec::new(),
        }
    }
    fn calendar(&self, _now_ms: u64) -> CalendarView {
        CalendarView {
            state: crate::infos::values::CalendarState::NotLookedAt,
            read_at_ms: None,
            meetings: Vec::new(),
        }
    }
}

fn decode(message: Message) -> Option<MacroList> {
    let Message::Binary(bytes) = message else {
        return None;
    };
    let envelope = Envelope::decode(bytes.as_ref()).ok()?;
    match envelope.body? {
        envelope::Body::Event(Event {
            body: Some(event::Body::MacroList(list)),
        }) => Some(list),
        _ => None,
    }
}

async fn next_list(out: &mut mpsc::Receiver<Message>) -> MacroList {
    loop {
        let message = out.recv().await.expect("the forwarder is running");
        if let Some(list) = decode(message) {
            return list;
        }
    }
}

fn prs_value(list: &MacroList) -> Option<InfoValue> {
    list.states
        .iter()
        .find(|state| state.macro_id == "prs")
        .and_then(|state| state.info.clone())
}

#[tokio::test(start_paused = true)]
async fn a_device_taken_off_the_list_gets_no_value_even_when_the_catalogue_changes_at_once() {
    let macros = MacroService::new(
        MacroRegistry::from_toml(CATALOG).expect("valid macros"),
        MacroSettings::default(),
    );
    let alerts = AlertService::start(
        macros.clone(),
        ChatService::pretend(),
        ConnectionsStore::load(None),
    );
    let device = DEVICE.to_string();
    alerts
        .set_connection(GITHUB, true, std::slice::from_ref(&device))
        .expect("switched on");
    let (usage, _) = watch::channel(UsageSnapshot::default());
    let infos = InfoService::new(
        Arc::new(Sources {
            usage,
            holders: new_watcher_count(),
        }),
        Arc::new(macros.clone()),
    );
    let levels = LevelService::new(Arc::new(NoTools), Arc::new(NoButtons));
    let base = InfoRights {
        system: false,
        usage: false,
        github: false,
        calendar: false,
    };
    let lists = Lists::new(alerts.clone(), device.clone(), base);
    let (catalog_tx, catalog_rx) = watch::channel(macros.catalog());
    let (out_tx, mut out) = mpsc::channel(64);
    let (_cancel_tx, cancel_rx) = oneshot::channel();
    tokio::spawn(forward_macros(
        catalog_rx, cancel_rx, out_tx, levels, infos, lists,
    ));

    // The device is in GitHub's list: the value comes.
    let shown = loop {
        let list = next_list(&mut out).await;
        if prs_value(&list).is_some_and(|value| value.kind == InfoKind::Ok as i32) {
            break list;
        }
    };
    assert!(!prs_value(&shown).expect("a value").value.is_empty());

    // The switch and a new catalogue in the same moment: the value must not come.
    alerts
        .set_connection_device(GITHUB, &device, false, std::slice::from_ref(&device))
        .expect("taken off");
    let mut next = macros.catalog();
    next.macros[0].label = "Reviews".to_string();
    catalog_tx.send(next).expect("the forwarder listens");

    let after = next_list(&mut out).await;
    let value = prs_value(&after).expect("the tile is still in the list");
    assert_eq!(value.kind, InfoKind::Old as i32, "{value:?}");
    assert!(value.value.is_empty(), "{value:?}");
    assert_eq!(value.line, "Off on this device");
}
