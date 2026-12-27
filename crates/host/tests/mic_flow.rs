//! The mic level over the wire: a device that may read the buttons watches the level,
//! and the PC's mic is open only while it watches, a mic button is on and the mic is not
//! muted. A device without the right is refused and the mic is never opened for it.
//! The mic is a fake that counts its opens and closes: nothing of this PC is read.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::macros::{MacroRegistry, StateProbes};
use deck_host::media::mute::Side;
use deck_host::mic::{MicSource, Recording};
use deck_protocol::{Event, MicLevel, Response, Scope, Stream, WatchRequest, event, request};
use tokio::sync::{Mutex as AsyncMutex, mpsc};

const MACROS: &str = "[[macros]]\nid = \"mic\"\nlabel = \"Mic\"\nkind = \"mic\"\n";

/// A mic that counts its opens and closes; its levels are fed by the test.
struct FakeMic {
    opens: AtomicUsize,
    closes: AtomicUsize,
    levels: AsyncMutex<mpsc::UnboundedReceiver<Option<f64>>>,
}

struct FakeSource(Arc<FakeMic>);

#[async_trait]
impl MicSource for FakeSource {
    async fn open(&self) -> Option<Box<dyn Recording>> {
        self.0.opens.fetch_add(1, Ordering::SeqCst);
        Some(Box::new(FakeRecording(Arc::clone(&self.0))))
    }
}

struct FakeRecording(Arc<FakeMic>);

#[async_trait]
impl Recording for FakeRecording {
    async fn next_level(&mut self) -> Option<f64> {
        self.0.levels.lock().await.recv().await.flatten()
    }

    async fn end(self: Box<Self>) {
        self.0.closes.fetch_add(1, Ordering::SeqCst);
    }
}

/// The PC's mute of the mic, set by the test.
struct Mute(AtomicBool);

#[async_trait]
impl StateProbes for Mute {
    async fn muted(&self, side: Side, _device: Option<String>) -> Option<bool> {
        match side {
            Side::Mic => Some(self.0.load(Ordering::SeqCst)),
            Side::Sound => None,
        }
    }

    async fn toggle_mute(&self, _side: Side, _device: Option<String>) -> bool {
        false
    }

    async fn open_since(&self, _programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        None
    }
}

struct Rig {
    harness: Harness,
    creds: DeviceCreds,
    device_id: String,
    mic: Arc<FakeMic>,
    feed: mpsc::UnboundedSender<Option<f64>>,
    mute: Arc<Mute>,
}

async fn start(scopes: &[Scope]) -> Rig {
    let creds = DeviceCreds::generate();
    let (feed, levels) = mpsc::unbounded_channel();
    let mic = Arc::new(FakeMic {
        opens: AtomicUsize::new(0),
        closes: AtomicUsize::new(0),
        levels: AsyncMutex::new(levels),
    });
    let mute = Arc::new(Mute(AtomicBool::new(false)));
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(MACROS).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Mic Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
        }),
        mic: Some((
            Arc::new(FakeSource(Arc::clone(&mic))),
            Arc::clone(&mute) as Arc<dyn StateProbes>,
        )),
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired device")
        .device_id
        .clone();
    Rig {
        harness,
        creds,
        device_id,
        mic,
        feed,
        mute,
    }
}

async fn connect(rig: &Rig) -> TestClient {
    let mut client = rig.harness.connect().await;
    let auth = authenticate_client(&mut client, &rig.creds, &rig.device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

fn watch_mic() -> request::Body {
    request::Body::Watch(WatchRequest {
        stream: Stream::MicLevel as i32,
    })
}

fn level_of(event: &Event) -> Option<Option<f64>> {
    match &event.body {
        Some(event::Body::MicLevel(MicLevel { level })) => Some(*level),
        _ => None,
    }
}

/// The next level the device gets within `limit` that `wanted` accepts.
async fn until_level(
    client: &mut TestClient,
    limit: Duration,
    wanted: impl Fn(Option<f64>) -> bool,
) -> Option<Option<f64>> {
    let deadline = tokio::time::Instant::now() + limit;
    while tokio::time::Instant::now() < deadline {
        let within = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(event) = client.event_within(within).await else {
            break;
        };
        if let Some(level) = level_of(&event)
            && wanted(level)
        {
            return Some(level);
        }
    }
    None
}

#[tokio::test]
async fn a_device_that_watches_gets_the_levels_and_the_mic_is_open_only_while_it_watches() {
    let rig = start(&[Scope::MacrosRead]).await;
    let mut client = connect(&rig).await;
    let response: Response = client.send_request(1, watch_mic()).await;
    assert!(response.ok, "the watch is answered: {response:?}");
    let first = until_level(&mut client, Duration::from_secs(2), |_| true).await;
    assert_eq!(first, Some(None), "nothing is heard yet: unset at once");
    assert_eq!(rig.mic.opens.load(Ordering::SeqCst), 1);
    rig.feed.send(Some(0.42)).unwrap();
    let heard = until_level(&mut client, Duration::from_secs(2), |level| level.is_some()).await;
    assert_eq!(heard, Some(Some(0.42)));
    client
        .send_request(
            2,
            request::Body::Unwatch(deck_protocol::UnwatchRequest {
                stream: Stream::MicLevel as i32,
            }),
        )
        .await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(
        rig.mic.closes.load(Ordering::SeqCst),
        1,
        "unwatched: closed"
    );
}

#[tokio::test]
async fn a_muted_mic_is_closed_and_its_level_unset() {
    let rig = start(&[Scope::MacrosRead]).await;
    let mut client = connect(&rig).await;
    client.send_request(1, watch_mic()).await;
    rig.feed.send(Some(0.5)).unwrap();
    until_level(&mut client, Duration::from_secs(2), |level| level.is_some()).await;
    rig.mute.0.store(true, Ordering::SeqCst);
    let unset = until_level(&mut client, Duration::from_secs(3), |level| level.is_none()).await;
    assert_eq!(unset, Some(None));
    assert_eq!(rig.mic.closes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_device_without_macros_read_is_refused_and_the_mic_is_not_opened() {
    let rig = start(&[Scope::UsageRead]).await;
    let mut client = connect(&rig).await;
    let response = client.send_request(1, watch_mic()).await;
    assert!(!response.ok, "refused without the right");
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(rig.mic.opens.load(Ordering::SeqCst), 0);
}
