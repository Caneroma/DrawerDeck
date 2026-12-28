//! The network over the wire: the system stream carries the network's reading only while a device
//! watches it, and only a device with the system right gets it. The answer is a fake: nothing
//! opens a connection to the internet.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use common::{DeviceCreds, HostOptions, PrePairedDevice, authenticate_client, start_harness};
use deck_host::network::{AnswerProbe, FixedLink, NetworkService};
use deck_protocol::{
    Event, LinkKind, NetworkState, ProtocolError, Response, Scope, Stream, UnwatchRequest,
    WatchRequest, event, request,
};

/// A probe that counts its asks and answers 12 ms.
struct CountingProbe(Arc<AtomicUsize>);

#[async_trait]
impl AnswerProbe for CountingProbe {
    async fn answer_ms(&self) -> Option<f64> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Some(12.0)
    }
}

/// A network that asks every 50 ms, so that a test sees its asks without waiting ten seconds.
fn quick_network(asks: Arc<AtomicUsize>) -> NetworkService {
    NetworkService::start(
        Arc::new(CountingProbe(asks)),
        Arc::new(FixedLink(LinkKind::Wifi)),
        Duration::from_millis(50),
    )
}

fn watch_network() -> request::Body {
    request::Body::Watch(WatchRequest {
        stream: Stream::Network as i32,
    })
}

fn unwatch_network() -> request::Body {
    request::Body::Unwatch(UnwatchRequest {
        stream: Stream::Network as i32,
    })
}

/// The network reading of the next system snapshot that has one, within `limit`.
async fn next_network(
    client: &mut common::TestClient,
    limit: Duration,
) -> Option<deck_protocol::NetworkReading> {
    let deadline = tokio::time::Instant::now() + limit;
    while tokio::time::Instant::now() < deadline {
        let within = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(event) = client.event_within(within).await else {
            break;
        };
        if let Some(Event {
            body: Some(event::Body::Network(network)),
        }) = Some(event)
        {
            return Some(network);
        }
    }
    None
}

async fn connect_with(
    scopes: &[Scope],
    asks: Arc<AtomicUsize>,
) -> (common::Harness, common::TestClient) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Network Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
        }),
        network: Some(quick_network(asks)),
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired device")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &creds, &device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    (harness, client)
}

#[tokio::test]
async fn a_watching_device_with_the_system_right_gets_the_network() {
    let asks = Arc::new(AtomicUsize::new(0));
    let (_harness, mut client) = connect_with(&[Scope::SystemRead], Arc::clone(&asks)).await;
    let response: Response = client.send_request(1, watch_network()).await;
    assert!(response.ok, "the watch is answered: {response:?}");
    let network = next_network(&mut client, Duration::from_secs(2))
        .await
        .expect("a snapshot carries the network");
    assert_eq!(network.state(), NetworkState::Works);
    assert_eq!(network.answer_ms, Some(12.0));
    assert_eq!(network.link(), LinkKind::Wifi);
}

#[tokio::test]
async fn nothing_is_asked_while_no_device_watches_the_network() {
    let asks = Arc::new(AtomicUsize::new(0));
    let (_harness, _client) = connect_with(&[Scope::SystemRead], Arc::clone(&asks)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(asks.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_device_without_the_system_right_is_refused_and_nothing_is_asked() {
    let asks = Arc::new(AtomicUsize::new(0));
    let (_harness, mut client) = connect_with(&[Scope::MacrosRead], Arc::clone(&asks)).await;
    let response: Response = client.send_request(1, watch_network()).await;
    assert!(!response.ok, "the watch is refused: {response:?}");
    let ProtocolError { code, .. } = response.error.expect("an error");
    assert_eq!(code, "PERMISSION_DENIED");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(asks.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn unwatching_stops_the_asks() {
    let asks = Arc::new(AtomicUsize::new(0));
    let (_harness, mut client) = connect_with(&[Scope::SystemRead], Arc::clone(&asks)).await;
    client.send_request(1, watch_network()).await;
    assert!(
        next_network(&mut client, Duration::from_secs(2))
            .await
            .is_some()
    );
    let response: Response = client.send_request(2, unwatch_network()).await;
    assert!(response.ok);
    tokio::time::sleep(Duration::from_millis(150)).await;
    let stopped_at = asks.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(asks.load(Ordering::SeqCst), stopped_at);
}

#[tokio::test]
async fn watching_the_system_alone_asks_nothing_of_the_network() {
    let asks = Arc::new(AtomicUsize::new(0));
    let (_harness, mut client) = connect_with(&[Scope::SystemRead], Arc::clone(&asks)).await;
    let response: Response = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: Stream::System as i32,
            }),
        )
        .await;
    assert!(response.ok);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        asks.load(Ordering::SeqCst),
        0,
        "the system stream does not ask the network"
    );
}
