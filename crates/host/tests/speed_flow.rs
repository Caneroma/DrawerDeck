//! The speed test over the wire: a device that watches STREAM_SPEED_TEST gets its state, and only a
//! device that watches it and has MACROS_RUN may start or stop a test. Two devices that start at once
//! run one test. The link is a fake that moves its bytes at once, or never: no test opens a connection.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use common::{
    DeviceCreds, HostOptions, PrePairedDevice, TestClient, authenticate_client, start_harness,
};
use deck_host::network::FixedAnswer;
use deck_host::speed::{Direction, Limits, Link, NotKnown, SpeedConfig, SpeedService};
use deck_protocol::{
    Event, ProtocolError, Response, Scope, SpeedPhase, SpeedTest, StartSpeedTestRequest,
    StopSpeedTestRequest, Stream, UnwatchRequest, WatchRequest, event, request,
};

/// A link that moves the whole limit at once, so that a test ends at once.
struct AtOnce;

#[async_trait]
impl Link for AtOnce {
    async fn transfer(&self, direction: Direction, limits: Limits, moved: Arc<AtomicU64>) {
        let limit = match direction {
            Direction::Down => limits.down_bytes,
            Direction::Up => limits.up_bytes,
        };
        moved.store(limit, Ordering::SeqCst);
    }
}

/// A link that waits two seconds, then moves the whole limit: two devices have time to start.
struct Slow;

#[async_trait]
impl Link for Slow {
    async fn transfer(&self, direction: Direction, limits: Limits, moved: Arc<AtomicU64>) {
        tokio::time::sleep(Duration::from_secs(2)).await;
        AtOnce.transfer(direction, limits, moved).await;
    }
}

/// A link that never moves anything: a test on it runs until it is stopped.
struct Silent;

#[async_trait]
impl Link for Silent {
    async fn transfer(&self, _direction: Direction, _limits: Limits, _moved: Arc<AtomicU64>) {
        std::future::pending::<()>().await;
    }
}

fn service(link: Arc<dyn Link>) -> SpeedService {
    SpeedService::new(SpeedConfig {
        link,
        answer: Arc::new(FixedAnswer(Some(12.0))),
        metered: Arc::new(NotKnown),
        results: None,
        limits: Limits {
            time: Duration::from_secs(5),
            warm_up: Duration::ZERO,
            down_bytes: 1_000_000,
            up_bytes: 1_000_000,
        },
    })
}

async fn connect(scopes: &[Scope], speed: SpeedService) -> (common::Harness, TestClient, String) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Speed Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
        }),
        speed: Some(speed),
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
    (harness, client, device_id)
}

fn watch_speed() -> request::Body {
    request::Body::Watch(WatchRequest {
        stream: Stream::SpeedTest as i32,
    })
}

fn start() -> request::Body {
    request::Body::StartSpeedTest(StartSpeedTestRequest {})
}

fn stop() -> request::Body {
    request::Body::StopSpeedTest(StopSpeedTestRequest {})
}

fn error_code(response: &Response) -> String {
    let ProtocolError { code, .. } = response.error.clone().expect("an error");
    code
}

/// The next speed test state within `limit` that `wanted` accepts.
async fn until(
    client: &mut TestClient,
    limit: Duration,
    wanted: impl Fn(&SpeedTest) -> bool,
) -> Option<SpeedTest> {
    let deadline = tokio::time::Instant::now() + limit;
    while tokio::time::Instant::now() < deadline {
        let within = deadline.saturating_duration_since(tokio::time::Instant::now());
        let Some(Event {
            body: Some(event::Body::SpeedTest(test)),
        }) = client.event_within(within).await
        else {
            continue;
        };
        if wanted(&test) {
            return Some(test);
        }
    }
    None
}

#[tokio::test]
async fn a_device_without_the_system_right_cannot_watch_the_speed_test() {
    let (_harness, mut client, _id) = connect(&[Scope::MacrosRun], service(Arc::new(AtOnce))).await;
    let response = client.send_request(1, watch_speed()).await;
    assert!(!response.ok);
    assert_eq!(error_code(&response), "PERMISSION_DENIED");
}

#[tokio::test]
async fn a_test_is_started_only_by_a_device_that_watches_it() {
    let (_harness, mut client, _id) = connect(
        &[Scope::SystemRead, Scope::MacrosRun],
        service(Arc::new(AtOnce)),
    )
    .await;
    let response = client.send_request(1, start()).await;
    assert!(!response.ok, "not watched: refused");
    assert_eq!(error_code(&response), "INVALID_ARGUMENT");
    assert!(client.send_request(2, watch_speed()).await.ok);
    let response = client.send_request(3, start()).await;
    assert!(response.ok, "watched: started");
}

#[tokio::test]
async fn starting_needs_the_macros_right_and_a_device_without_it_is_refused() {
    let (_harness, mut client, _id) =
        connect(&[Scope::SystemRead], service(Arc::new(AtOnce))).await;
    assert!(client.send_request(1, watch_speed()).await.ok);
    let response = client.send_request(2, start()).await;
    assert!(!response.ok);
    assert_eq!(error_code(&response), "PERMISSION_DENIED");
}

#[tokio::test]
async fn a_watching_device_gets_the_result_and_the_last_results() {
    let (_harness, mut client, _id) = connect(
        &[Scope::SystemRead, Scope::MacrosRun],
        service(Arc::new(AtOnce)),
    )
    .await;
    assert!(client.send_request(1, watch_speed()).await.ok);
    assert!(client.send_request(2, start()).await.ok);
    let done = until(&mut client, Duration::from_secs(10), |test| {
        test.phase() == SpeedPhase::Done
    })
    .await
    .expect("the test is done");
    assert_eq!(done.last.len(), 1);
    assert!(done.down_mbit > 0.0 && done.up_mbit > 0.0);
    assert!(!done.words.is_empty());
}

#[tokio::test]
async fn two_devices_that_start_at_once_run_one_test() {
    let speed = service(Arc::new(Slow));
    let creds_a = DeviceCreds::generate();
    let creds_b = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone A".to_string(),
            public_key_der: creds_a.public_key_der.clone(),
            scopes: vec![Scope::SystemRead, Scope::MacrosRun],
        }),
        also_paired: vec![PrePairedDevice {
            name: "Phone B".to_string(),
            public_key_der: creds_b.public_key_der.clone(),
            scopes: vec![Scope::SystemRead, Scope::MacrosRun],
        }],
        speed: Some(speed.clone()),
        ..HostOptions::default()
    })
    .await;
    let id_a = harness.pre_paired.as_ref().unwrap().device_id.clone();
    let id_b = harness.also_paired[0].device_id.clone();
    let mut a = harness.connect().await;
    assert!(authenticate_client(&mut a, &creds_a, &id_a).await.ok);
    let mut b = harness.connect().await;
    assert!(authenticate_client(&mut b, &creds_b, &id_b).await.ok);
    assert!(a.send_request(1, watch_speed()).await.ok);
    assert!(b.send_request(1, watch_speed()).await.ok);
    assert!(a.send_request(2, start()).await.ok);
    assert!(
        b.send_request(2, start()).await.ok,
        "joins the test that runs"
    );
    until(&mut a, Duration::from_secs(10), |test| {
        test.phase() == SpeedPhase::Done
    })
    .await
    .expect("done");
    assert_eq!(speed.latest().last.len(), 1, "one test, one result");
}

#[tokio::test]
async fn stop_ends_the_test_at_once_and_is_seen_by_the_device() {
    let (_harness, mut client, _id) = connect(
        &[Scope::SystemRead, Scope::MacrosRun],
        service(Arc::new(Silent)),
    )
    .await;
    assert!(client.send_request(1, watch_speed()).await.ok);
    assert!(client.send_request(2, start()).await.ok);
    until(&mut client, Duration::from_secs(5), |test| {
        test.phase() == SpeedPhase::Down
    })
    .await
    .expect("the test is running");
    assert!(client.send_request(3, stop()).await.ok);
    let idle = until(&mut client, Duration::from_secs(2), |test| {
        test.phase() == SpeedPhase::Idle
    })
    .await;
    assert!(idle.is_some(), "stopped at once");
}

#[tokio::test]
async fn unwatching_the_speed_test_is_the_end_of_watching_it() {
    let (_harness, mut client, _id) = connect(
        &[Scope::SystemRead, Scope::MacrosRun],
        service(Arc::new(Silent)),
    )
    .await;
    assert!(client.send_request(1, watch_speed()).await.ok);
    assert!(client.send_request(2, start()).await.ok);
    let unwatch = request::Body::Unwatch(UnwatchRequest {
        stream: Stream::SpeedTest as i32,
    });
    assert!(client.send_request(3, unwatch).await.ok);
    let response = client.send_request(4, start()).await;
    assert!(!response.ok, "no longer watched: refused");
}
