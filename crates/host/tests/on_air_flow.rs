//! On air over the wire: a device that may read the system watches the programs that use the mic or
//! a camera, and only a device with MACROS_RUN may mute the mic (as the mic button does). The reader
//! and the mic are fakes: nothing of this PC is listened to, watched or changed.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use common::{
    DeviceCreds, HostOptions, PrePairedDevice, TestClient, authenticate_client, start_harness,
};
use deck_host::macros::StateProbes;
use deck_host::media::mute::Side;
use deck_host::on_air::{OnAirReader, OnAirService, Reading};
use deck_protocol::{
    Event, MuteMicRequest, OnAir, ProtocolError, Response, Scope, Stream, WatchRequest, event,
    request,
};

/// A reader that counts its reads and always sees the same: Discord on the mic, Chrome on a camera.
struct Discord {
    reads: AtomicUsize,
}

#[async_trait]
impl OnAirReader for Discord {
    async fn read(&self) -> Reading {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Reading {
            mic: Some(vec!["Discord".to_string()]),
            camera: Some(vec!["Chrome".to_string()]),
            mic_muted: Some(false),
        }
    }
}

/// The PC's mic: muted or not, as the test sets it, and how often it was toggled.
struct Mic {
    muted: AtomicBool,
    toggles: AtomicUsize,
}

#[async_trait]
impl StateProbes for Mic {
    async fn muted(&self, side: Side, _device: Option<String>) -> Option<bool> {
        match side {
            Side::Mic => Some(self.muted.load(Ordering::SeqCst)),
            Side::Sound => None,
        }
    }

    async fn toggle_mute(&self, side: Side, _device: Option<String>) -> bool {
        if side != Side::Mic {
            return false;
        }
        self.toggles.fetch_add(1, Ordering::SeqCst);
        let muted = self.muted.load(Ordering::SeqCst);
        self.muted.store(!muted, Ordering::SeqCst);
        true
    }

    async fn open_since(&self, _programs: Vec<(String, Vec<String>)>) -> Option<Vec<Option<u64>>> {
        None
    }
}

struct Rig {
    harness: common::Harness,
    creds: DeviceCreds,
    device_id: String,
    reader: Arc<Discord>,
    mic: Arc<Mic>,
}

async fn start(scopes: &[Scope], with_mic: bool) -> Rig {
    let creds = DeviceCreds::generate();
    let reader = Arc::new(Discord {
        reads: AtomicUsize::new(0),
    });
    let mic = Arc::new(Mic {
        muted: AtomicBool::new(false),
        toggles: AtomicUsize::new(0),
    });
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "On Air Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
        }),
        on_air: Some(OnAirService::new(reader.clone())),
        probes: with_mic.then(|| mic.clone() as Arc<dyn StateProbes>),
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
        reader,
        mic,
    }
}

async fn connect(rig: &Rig) -> TestClient {
    let mut client = rig.harness.connect().await;
    let auth = authenticate_client(&mut client, &rig.creds, &rig.device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

fn watch_on_air() -> request::Body {
    request::Body::Watch(WatchRequest {
        stream: Stream::OnAir as i32,
    })
}

fn mute(muted: bool) -> request::Body {
    request::Body::MuteMic(MuteMicRequest { muted })
}

fn error_code(response: &Response) -> String {
    let ProtocolError { code, .. } = response.error.clone().expect("an error");
    code
}

/// The next On air state within `limit` that `wanted` accepts.
async fn until(
    client: &mut TestClient,
    limit: Duration,
    wanted: impl Fn(&OnAir) -> bool,
) -> Option<OnAir> {
    let deadline = tokio::time::Instant::now() + limit;
    while tokio::time::Instant::now() < deadline {
        let within = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(Event {
            body: Some(event::Body::OnAir(state)),
        }) = client.event_within(within).await
        else {
            continue;
        };
        if wanted(&state) {
            return Some(state);
        }
    }
    None
}

#[tokio::test]
async fn a_device_without_the_system_right_cannot_watch_on_air() {
    let rig = start(&[Scope::MacrosRun], false).await;
    let mut client = connect(&rig).await;
    let response = client.send_request(1, watch_on_air()).await;
    assert!(!response.ok);
    assert_eq!(error_code(&response), "PERMISSION_DENIED");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        rig.reader.reads.load(Ordering::SeqCst),
        0,
        "nothing is read"
    );
}

#[tokio::test]
async fn a_watching_device_sees_the_programs_that_use_the_mic_and_a_camera() {
    let rig = start(&[Scope::SystemRead], false).await;
    let mut client = connect(&rig).await;
    assert!(client.send_request(1, watch_on_air()).await.ok);
    let state = until(&mut client, Duration::from_secs(3), |state| {
        !state.mic.is_empty()
    })
    .await
    .expect("the mic user is sent");
    assert_eq!(state.mic[0].program, "Discord");
    assert!(state.mic[0].since_ms > 0);
    assert_eq!(state.camera[0].program, "Chrome");
    assert!(!state.mic_muted);
}

#[tokio::test]
async fn a_device_without_the_macros_right_cannot_mute_the_mic() {
    let rig = start(&[Scope::SystemRead], true).await;
    let mut client = connect(&rig).await;
    let response = client
        .send_request(1, request::Body::MuteMic(MuteMicRequest { muted: true }))
        .await;
    assert!(!response.ok);
    assert_eq!(error_code(&response), "PERMISSION_DENIED");
    assert_eq!(rig.mic.toggles.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn muting_the_mic_is_the_mic_buttons_way_and_asks_only_once() {
    let rig = start(&[Scope::SystemRead, Scope::MacrosRun], true).await;
    let mut client = connect(&rig).await;
    let response = client.send_request(1, mute(true)).await;
    assert!(response.ok, "the mute is answered: {response:?}");
    assert!(rig.mic.muted.load(Ordering::SeqCst));
    assert_eq!(rig.mic.toggles.load(Ordering::SeqCst), 1);
    let again = client.send_request(2, mute(true)).await;
    assert!(again.ok);
    assert_eq!(
        rig.mic.toggles.load(Ordering::SeqCst),
        1,
        "already muted: nothing toggled"
    );
    assert!(client.send_request(3, mute(false)).await.ok);
    assert!(!rig.mic.muted.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_pc_without_a_mic_to_change_refuses_the_mute() {
    let rig = start(&[Scope::SystemRead, Scope::MacrosRun], false).await;
    let mut client = connect(&rig).await;
    let response = client.send_request(1, mute(true)).await;
    assert!(!response.ok);
    assert_eq!(error_code(&response), "INTERNAL");
}
