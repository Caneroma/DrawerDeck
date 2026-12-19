mod common;

use std::time::Duration;
#[cfg(unix)]
use std::time::SystemTime;

#[cfg(unix)]
use common::pair_client;
use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, all_scopes,
    authenticate_client, envelope as make_envelope, scope_numbers, start_harness,
};
use deck_host::input::InputCall;
#[cfg(unix)]
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    Event, ProtocolError, Request, Response, Scope, Stream, SystemSnapshot, UnwatchRequest,
    UsageSnapshot, WatchRequest, envelope, event, input_event, request, response,
};
#[cfg(unix)]
use deck_protocol::{MacroList, MacroRun, MacroRunState};

fn expect_ack(response: Response) {
    assert!(response.ok, "expected Ack, got error {:?}", response.error);
    assert!(response.error.is_none());
    assert!(
        matches!(response.result, Some(response::Result::Ack(_))),
        "expected Ack result, got {:?}",
        response.result
    );
}

fn expect_error(response: Response, code: &str) -> ProtocolError {
    assert!(!response.ok, "expected error response ok=false");
    assert!(
        response.result.is_none(),
        "error response must not carry a result"
    );
    let error = response.error.expect("error response has ProtocolError");
    assert_eq!(error.code, code);
    assert!(!error.message.is_empty());
    error
}

fn usage_event(event: Event) -> UsageSnapshot {
    match event.body {
        Some(event::Body::Usage(usage)) => usage,
        other => panic!("expected usage event, got {other:?}"),
    }
}

fn system_event(event: Event) -> SystemSnapshot {
    match event.body {
        Some(event::Body::System(system)) => system,
        other => panic!("expected system event, got {other:?}"),
    }
}

#[cfg(unix)]
fn macro_list_event(event: Event) -> MacroList {
    match event.body {
        Some(event::Body::MacroList(list)) => list,
        other => panic!("expected macro list event, got {other:?}"),
    }
}

#[cfg(unix)]
fn run_id_from(response: Response) -> String {
    assert!(
        response.ok,
        "expected RunMacro ack, got {:?}",
        response.error
    );
    match response.result {
        Some(response::Result::RunAck(ack)) => {
            assert!(!ack.run_id.is_empty());
            ack.run_id
        }
        other => panic!("expected RunMacro ack, got {other:?}"),
    }
}

async fn watch(client: &mut TestClient, id: u64, stream: Stream) {
    let response = client
        .send_request(
            id,
            request::Body::Watch(WatchRequest {
                stream: stream as i32,
            }),
        )
        .await;
    expect_ack(response);
}

async fn unwatch(client: &mut TestClient, id: u64, stream: Stream) {
    let response = client
        .send_request(
            id,
            request::Body::Unwatch(UnwatchRequest {
                stream: stream as i32,
            }),
        )
        .await;
    expect_ack(response);
    client.clear_pending_events();
}

async fn harness_with_device(scopes: &[Scope]) -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Test Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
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
    (harness, creds, device_id)
}

async fn connect_authenticated(
    harness: &Harness,
    creds: &DeviceCreds,
    device_id: &str,
) -> TestClient {
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

#[cfg(unix)]
async fn wait_for_macro_finish(
    client: &mut TestClient,
    run_id: &str,
) -> (Vec<MacroRunState>, MacroRun) {
    let mut states = Vec::new();
    loop {
        let list = macro_list_event(client.recv_event().await);
        if let Some(run) = list.runs.iter().find(|run| run.run_id == run_id) {
            let state = MacroRunState::try_from(run.state).expect("valid run state");
            if states.last() != Some(&state) {
                states.push(state);
            }
            if state != MacroRunState::Running {
                return (states, run.clone());
            }
        }
    }
}

#[tokio::test]
async fn watch_and_events_flow() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    watch(&mut client, 1, Stream::Usage).await;
    let initial = usage_event(client.recv_event().await);
    assert_eq!(initial.providers.len(), 3);
    let mut ids: Vec<&str> = initial.providers.iter().map(|p| p.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, vec!["antigravity", "claude", "opencode"]);
    assert!(initial.fetched_at_ms > 0);

    let updated = usage_event(client.recv_event().await);
    assert!(
        updated.fetched_at_ms > initial.fetched_at_ms,
        "expected a newer snapshot on poll change"
    );
    assert_eq!(updated.providers.len(), 3);
}

#[tokio::test]
async fn refresh_updates_watched_usage() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    watch(&mut client, 1, Stream::Usage).await;
    let before = usage_event(client.recv_event().await);

    let response = client
        .send_request(
            2,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "opencode".to_string(),
            }),
        )
        .await;
    expect_ack(response);

    let mut saw_newer = false;
    for _ in 0..8 {
        let snapshot = usage_event(client.recv_event().await);
        if snapshot.fetched_at_ms > before.fetched_at_ms {
            assert!(snapshot.providers.iter().any(|p| p.id == "opencode"));
            assert_eq!(snapshot.providers.len(), 3);
            saw_newer = true;
            break;
        }
    }
    assert!(saw_newer, "expected a newer usage snapshot after refresh");
}

#[tokio::test]
async fn usage_watcher_count_is_exact_across_watch_unwatch_and_disconnect() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    assert_eq!(harness.usage.watcher_count(), 0);

    let mut client = connect_authenticated(&harness, &creds, &device_id).await;
    watch(&mut client, 1, Stream::Usage).await;
    assert_eq!(harness.usage.watcher_count(), 1);

    // Watching again replaces the forwarder and must not add a second count.
    watch(&mut client, 2, Stream::Usage).await;
    assert_eq!(harness.usage.watcher_count(), 1);

    unwatch(&mut client, 3, Stream::Usage).await;
    assert_eq!(harness.usage.watcher_count(), 0);

    watch(&mut client, 4, Stream::Usage).await;
    assert_eq!(harness.usage.watcher_count(), 1);

    let mut second = connect_authenticated(&harness, &creds, &device_id).await;
    watch(&mut second, 1, Stream::Usage).await;
    assert_eq!(harness.usage.watcher_count(), 2);

    drop(client);
    wait_for_watcher_count(&harness, 1).await;
    drop(second);
    wait_for_watcher_count(&harness, 0).await;
}

async fn wait_for_watcher_count(harness: &Harness, expected: usize) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while harness.usage.watcher_count() != expected {
        assert!(
            tokio::time::Instant::now() < deadline,
            "watcher count stuck at {} (expected {expected})",
            harness.usage.watcher_count()
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test]
async fn refresh_errors_map_to_safe_protocol_errors() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    let response = client
        .send_request(
            1,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "opencode".to_string(),
            }),
        )
        .await;
    expect_ack(response);

    let response = client
        .send_request(
            2,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "opencode".to_string(),
            }),
        )
        .await;
    let error = expect_error(response, "RATE_LIMITED");
    assert!(error.retryable);
    let wait = error
        .message
        .strip_prefix("Refresh rate limited; try again in ")
        .and_then(|rest| rest.strip_suffix("s."))
        .and_then(|secs| secs.parse::<u64>().ok());
    assert!(
        wait.is_some_and(|secs| secs >= 1),
        "unexpected RATE_LIMITED message {:?}",
        error.message
    );

    let response = client
        .send_request(
            3,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "does_not_exist".to_string(),
            }),
        )
        .await;
    let error = expect_error(response, "NOT_FOUND");
    assert!(!error.retryable);
    assert!(!error.message.contains("does_not_exist"));
}

struct FailingUsageAdapter;

#[async_trait::async_trait]
impl deck_host::usage::UsageAdapter for FailingUsageAdapter {
    fn provider_id(&self) -> &'static str {
        "broken"
    }

    fn display_name(&self) -> &'static str {
        "Broken Provider"
    }

    fn poll_interval(&self) -> Duration {
        Duration::from_secs(60)
    }

    async fn fetch(
        &self,
    ) -> Result<deck_host::usage::ProviderReading, deck_host::usage::UsageFetchError> {
        Err(deck_host::usage::UsageFetchError::Transient(
            "sensitive-provider-error".to_string(),
        ))
    }
}

#[tokio::test]
async fn refresh_fetch_failure_maps_to_retryable_internal_without_leaking_error() {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        adapters: Some(vec![Box::new(FailingUsageAdapter)]),
        pre_paired: Some(PrePairedDevice {
            name: "Refresh Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: all_scopes(),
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
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;
    let response = client
        .send_request(
            1,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "broken".to_string(),
            }),
        )
        .await;
    let error = expect_error(response, "INTERNAL");
    assert!(error.retryable);
    assert_eq!(error.message, "Provider refresh failed");
    assert!(!error.message.contains("sensitive-provider-error"));
}

#[tokio::test]
async fn watch_replaces_and_unwatch_stops_streams() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    watch(&mut client, 1, Stream::Usage).await;
    let first = usage_event(client.recv_event().await);
    assert_eq!(first.providers.len(), 3);

    // Watching the same stream again replaces the forwarder rather than
    // duplicating it: each published snapshot should arrive once.
    watch(&mut client, 2, Stream::Usage).await;
    client.clear_pending_events();
    let mut usage_timestamps = Vec::new();
    for _ in 0..6 {
        usage_timestamps.push(usage_event(client.recv_event().await).fetched_at_ms);
    }
    let tail = &usage_timestamps[usage_timestamps.len() - 4..];
    assert!(
        tail.windows(2).all(|pair| pair[0] < pair[1]),
        "duplicate or out-of-order usage events after duplicate Watch: {usage_timestamps:?}"
    );

    unwatch(&mut client, 3, Stream::Usage).await;
    client.expect_no_event(Duration::from_millis(150)).await;

    // Unwatch on a non-watched stream is a harmless Ack.
    unwatch(&mut client, 4, Stream::Usage).await;

    // SYSTEM forwards current value and updates, and stops when unwatched.
    watch(&mut client, 5, Stream::System).await;
    client.clear_pending_events();
    let initial_system = system_event(client.recv_event().await);
    assert_eq!(initial_system.hostname, "deck-dev");
    let updated_system = system_event(client.recv_event().await);
    assert!(updated_system.timestamp_ms >= initial_system.timestamp_ms);

    unwatch(&mut client, 6, Stream::System).await;
    client.expect_no_event(Duration::from_millis(120)).await;

    // Watching SYSTEM again resumes pushes with a fresh initial value.
    watch(&mut client, 7, Stream::System).await;
    client.clear_pending_events();
    let resumed_initial = system_event(client.recv_event().await);
    let resumed_update = system_event(client.recv_event().await);
    assert!(resumed_update.timestamp_ms >= resumed_initial.timestamp_ms);
}

#[tokio::test]
async fn streams_are_latest_value_and_ordered() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    watch(&mut client, 1, Stream::Usage).await;
    let initial_usage = usage_event(client.recv_event().await);
    let mut usage_times = vec![initial_usage.fetched_at_ms];
    let mut system_times = Vec::new();

    watch(&mut client, 2, Stream::System).await;

    while usage_times.len() < 5 || system_times.len() < 4 {
        match client.recv_event().await.body {
            Some(event::Body::Usage(snapshot)) => {
                assert_eq!(snapshot.providers.len(), 3);
                usage_times.push(snapshot.fetched_at_ms);
            }
            Some(event::Body::System(snapshot)) => {
                system_times.push(snapshot.timestamp_ms);
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    assert!(
        usage_times.windows(2).all(|pair| pair[0] < pair[1]),
        "usage snapshots out of order: {usage_times:?}"
    );
    assert!(
        system_times.windows(2).all(|pair| pair[0] <= pair[1]),
        "system timestamps decreased: {system_times:?}"
    );
}

#[tokio::test]
async fn enforces_scopes() {
    let scopes = vec![Scope::UsageRead];
    let (harness, creds, device_id) = harness_with_device(&scopes).await;
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &creds, &device_id).await;
    assert!(auth.ok);
    assert_eq!(auth.granted_scopes, scope_numbers(&scopes));

    watch(&mut client, 1, Stream::Usage).await;
    let _ = usage_event(client.recv_event().await);
    unwatch(&mut client, 2, Stream::Usage).await;

    let response = client
        .send_request(
            3,
            request::Body::Watch(WatchRequest {
                stream: Stream::System as i32,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");
    let response = client
        .send_request(
            4,
            request::Body::Watch(WatchRequest {
                stream: Stream::Macros as i32,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");
    let response = client
        .send_request(
            5,
            request::Body::Unwatch(UnwatchRequest {
                stream: Stream::System as i32,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");

    // RefreshUsage needs USAGE_READ, which this device has.
    let response = client
        .send_request(
            6,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: "opencode".to_string(),
            }),
        )
        .await;
    expect_ack(response);

    // RunMacro requires MACROS_RUN.
    let response = client
        .send_request(
            7,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "anything".to_string(),
                confirm_acknowledged: true,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");

    // InputEvent without INPUT_CONTROL is dropped silently: no response, no
    // sink call.
    client
        .send_input(input_event::Body::PointerMove(deck_protocol::PointerMove {
            dx: 5,
            dy: 6,
        }))
        .await;
    client
        .send_input(input_event::Body::TextInput(deck_protocol::TextInput {
            text: "secret text".to_string(),
        }))
        .await;
    client.expect_no_event(Duration::from_millis(100)).await;
    assert!(harness.input_sink.calls().is_empty());

    // Ping only needs an authenticated device with any scope.
    let pong = client
        .send_request(
            8,
            request::Body::Ping(deck_protocol::PingRequest { client_time_ms: 42 }),
        )
        .await;
    assert!(pong.ok);
    assert!(matches!(
        pong.result,
        Some(response::Result::Pong(deck_protocol::Pong {
            client_time_ms: 42,
            ..
        }))
    ));

    // A device without USAGE_READ is denied usage watches and refreshes.
    let (system_harness, system_creds, system_device_id) =
        harness_with_device(&[Scope::SystemRead]).await;
    let mut system_client =
        connect_authenticated(&system_harness, &system_creds, &system_device_id).await;
    let response = system_client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: Stream::Usage as i32,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");
    let response = system_client
        .send_request(
            2,
            request::Body::RefreshUsage(deck_protocol::RefreshUsageRequest {
                provider_id: String::new(),
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");
    let response = system_client
        .send_request(
            3,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "anything".to_string(),
                confirm_acknowledged: false,
            }),
        )
        .await;
    expect_error(response, "PERMISSION_DENIED");

    watch(&mut system_client, 4, Stream::System).await;
    let _ = system_event(system_client.recv_event().await);
    unwatch(&mut system_client, 5, Stream::System).await;
}

#[tokio::test]
async fn invalid_requests_map_to_invalid_argument() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    for (id, stream) in [(1, 0), (2, 99), (3, -1)] {
        let response = client
            .send_request(id, request::Body::Watch(WatchRequest { stream }))
            .await;
        expect_error(response, "INVALID_ARGUMENT");
    }
    for (id, stream) in [(10, 0), (11, 99)] {
        let response = client
            .send_request(id, request::Body::Unwatch(UnwatchRequest { stream }))
            .await;
        expect_error(response, "INVALID_ARGUMENT");
    }

    client
        .send_envelope(&make_envelope(envelope::Body::Request(Request {
            id: 20,
            body: None,
        })))
        .await;
    let response = client.recv_response(20).await;
    expect_error(response, "INVALID_ARGUMENT");

    // An unexpected envelope body after authentication closes the connection.
    client
        .send_envelope(&make_envelope(envelope::Body::PairPending(
            deck_protocol::PairPending {},
        )))
        .await;
    client.expect_closed().await;
}

#[tokio::test]
async fn ping_and_input_flow() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    let response = client
        .send_request(
            1,
            request::Body::Ping(deck_protocol::PingRequest {
                client_time_ms: 123_456_789,
            }),
        )
        .await;
    assert!(response.ok);
    match response.result {
        Some(response::Result::Pong(pong)) => {
            assert_eq!(pong.client_time_ms, 123_456_789);
            assert!(pong.server_time_ms > 0);
        }
        other => panic!("expected Pong, got {other:?}"),
    }

    client
        .send_input(input_event::Body::PointerMove(deck_protocol::PointerMove {
            dx: -12,
            dy: 34,
        }))
        .await;
    client
        .send_input(input_event::Body::PointerButton(
            deck_protocol::PointerButton {
                button: deck_protocol::MouseButton::Left as i32,
                pressed: true,
            },
        ))
        .await;
    client
        .send_input(input_event::Body::PointerButton(
            deck_protocol::PointerButton {
                button: deck_protocol::MouseButton::Right as i32,
                pressed: false,
            },
        ))
        .await;
    client
        .send_input(input_event::Body::PointerScroll(
            deck_protocol::PointerScroll { dx: 2, dy: -3 },
        ))
        .await;
    client
        .send_input(input_event::Body::KeyChord(deck_protocol::KeyChord {
            modifiers: vec![
                deck_protocol::Modifier::Ctrl as i32,
                deck_protocol::Modifier::Shift as i32,
            ],
            key: "a".to_string(),
        }))
        .await;
    client
        .send_input(input_event::Body::TextInput(deck_protocol::TextInput {
            text: "héllo, 世界".to_string(),
        }))
        .await;

    // A following Ping is processed after the inline input frames.
    let pong = client
        .send_request(
            2,
            request::Body::Ping(deck_protocol::PingRequest { client_time_ms: 7 }),
        )
        .await;
    assert!(pong.ok);

    assert_eq!(
        harness.input_sink.calls(),
        vec![
            InputCall::PointerMove(-12, 34),
            InputCall::PointerButton(1, true),
            InputCall::PointerButton(2, false),
            InputCall::PointerScroll(2, -3),
            InputCall::KeyChord(vec![1, 3], "a".to_string()),
            InputCall::Text("héllo, 世界".to_string()),
        ]
    );

    // Invalid events are dropped silently and do not reach the sink or
    // generate responses.
    client
        .send_input(input_event::Body::KeyChord(deck_protocol::KeyChord {
            modifiers: Vec::new(),
            key: "F1".to_string(),
        }))
        .await;
    client
        .send_input(input_event::Body::TextInput(deck_protocol::TextInput {
            text: String::new(),
        }))
        .await;
    client
        .send_input(input_event::Body::TextInput(deck_protocol::TextInput {
            text: "x".repeat(4097),
        }))
        .await;
    let pong = client
        .send_request(
            3,
            request::Body::Ping(deck_protocol::PingRequest { client_time_ms: 8 }),
        )
        .await;
    assert!(pong.ok);
    assert_eq!(harness.input_sink.calls().len(), 6);
}

#[tokio::test]
async fn malformed_and_oversized_frames_close_connection() {
    let (harness, creds, device_id) = harness_with_device(&all_scopes()).await;

    let mut malformed = connect_authenticated(&harness, &creds, &device_id).await;
    malformed.send_raw_binary(vec![0xff, 0xff, 0xff]).await;
    malformed.expect_closed().await;

    let mut oversized = connect_authenticated(&harness, &creds, &device_id).await;
    oversized.send_raw_binary(vec![0u8; 128 * 1024 + 1]).await;
    oversized.expect_closed().await;

    let mut text = connect_authenticated(&harness, &creds, &device_id).await;
    text.send_raw_text("not a protobuf envelope").await;
    text.expect_closed().await;

    let mut wrong_version = connect_authenticated(&harness, &creds, &device_id).await;
    let mut request = make_envelope(envelope::Body::Request(Request {
        id: 1,
        body: Some(request::Body::Ping(deck_protocol::PingRequest {
            client_time_ms: 1,
        })),
    }));
    request.protocol_version = 2;
    wrong_version.send_envelope(&request).await;
    wrong_version.expect_closed().await;
}

#[cfg(unix)]
const MACRO_TOML: &str = r##"
[[macros]]
id = "echo_macro"
label = "Echo Macro"
description = "Echo output"
group = "Tests"
icon = ">_"
color = "#5EEAD4"
confirm = false
command = "sh"
args = ["-c", "echo macro-ok"]
timeout_secs = 10

[[macros]]
id = "confirm_echo"
label = "Confirm Echo"
description = "Needs confirmation"
group = "Tests"
icon = ">_"
color = "#60A5FA"
confirm = true
command = "sh"
args = ["-c", "sleep 0.2; echo confirmed"]
timeout_secs = 10
"##;

#[cfg(unix)]
#[tokio::test]
async fn run_macro_flow() {
    let registry = MacroRegistry::from_toml(MACRO_TOML).expect("valid macros");
    let creds = DeviceCreds::generate();
    let scopes = vec![Scope::MacrosRead, Scope::MacrosRun];
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        pre_paired: Some(PrePairedDevice {
            name: "Macro Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.clone(),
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
    let mut client = connect_authenticated(&harness, &creds, &device_id).await;

    watch(&mut client, 1, Stream::Macros).await;
    let catalog = macro_list_event(client.recv_event().await);
    assert_eq!(catalog.macros.len(), 2);
    assert!(catalog.runs.is_empty());
    let confirm = catalog
        .macros
        .iter()
        .find(|m| m.id == "confirm_echo")
        .expect("confirm macro metadata");
    assert_eq!(confirm.label, "Confirm Echo");
    assert!(confirm.confirm);
    assert_eq!(confirm.color, "#60A5FA");
    let echo = catalog
        .macros
        .iter()
        .find(|m| m.id == "echo_macro")
        .expect("echo macro metadata");
    assert!(!echo.confirm);

    let response = client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "confirm_echo".to_string(),
                confirm_acknowledged: false,
            }),
        )
        .await;
    let error = expect_error(response, "CONFIRM_REQUIRED");
    assert!(!error.retryable);
    assert_eq!(error.message, "Macro requires confirmation");

    let response = client
        .send_request(
            3,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "confirm_echo".to_string(),
                confirm_acknowledged: true,
            }),
        )
        .await;
    let run_id = run_id_from(response);

    let (states, run) = wait_for_macro_finish(&mut client, &run_id).await;
    assert_eq!(
        states,
        vec![MacroRunState::Running, MacroRunState::Succeeded],
        "expected RUNNING then SUCCEEDED events"
    );
    assert_eq!(run.run_id, run_id);
    assert_eq!(run.macro_id, "confirm_echo");
    assert_eq!(run.macro_label, "Confirm Echo");
    assert_eq!(run.state, MacroRunState::Succeeded as i32);
    assert_eq!(run.exit_code, Some(0));
    assert!(run.finished_at_ms >= run.started_at_ms);
    assert!(run.output_tail.contains("confirmed"));
    assert!(run.error.is_empty());

    let response = client
        .send_request(
            4,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "missing".to_string(),
                confirm_acknowledged: true,
            }),
        )
        .await;
    let error = expect_error(response, "NOT_FOUND");
    assert!(!error.retryable);
    assert_eq!(error.message, "Macro not found");
    assert!(!error.message.contains("missing"));
}

#[cfg(unix)]
#[tokio::test]
async fn multi_device_fanout() {
    const FANOUT_TOML: &str = r##"
[[macros]]
id = "fanout"
label = "Fanout"
description = "Fanout test macro"
group = "Tests"
icon = ">_"
color = "#4ADE80"
confirm = false
command = "sh"
args = ["-c", "sleep 0.2; echo fanout-ok"]
timeout_secs = 10
"##;
    let registry = MacroRegistry::from_toml(FANOUT_TOML).expect("valid fanout macro");
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        ..HostOptions::default()
    })
    .await;
    let scopes = vec![Scope::MacrosRead, Scope::MacrosRun];
    let mut clients = Vec::new();
    for name in ["Phone A", "Phone B"] {
        let creds = DeviceCreds::generate();
        let token = harness.pairing.rotate_token(SystemTime::now()).token;
        let mut pairing_client = harness.connect().await;
        let decision = pair_client(&mut pairing_client, &creds, &token, name, &scopes).await;
        assert!(decision.accepted, "pairing failed: {}", decision.reason);
        pairing_client.expect_closed().await;
        let mut client = harness.connect().await;
        let auth = authenticate_client(&mut client, &creds, &decision.device_id).await;
        assert!(auth.ok, "auth failed: {}", auth.reason);
        clients.push(client);
    }
    let mut first = clients.remove(0);
    let mut second = clients.remove(0);

    watch(&mut first, 100, Stream::Macros).await;
    let first_catalog = macro_list_event(first.recv_event().await);
    assert_eq!(first_catalog.macros.len(), 1);
    watch(&mut second, 200, Stream::Macros).await;
    let second_catalog = macro_list_event(second.recv_event().await);
    assert_eq!(second_catalog.macros.len(), 1);

    let response = first
        .send_request(
            1,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "fanout".to_string(),
                confirm_acknowledged: false,
            }),
        )
        .await;
    let run_id = run_id_from(response);

    let (states_first, run_first) = wait_for_macro_finish(&mut first, &run_id).await;
    let (states_second, run_second) = wait_for_macro_finish(&mut second, &run_id).await;
    let expected = vec![MacroRunState::Running, MacroRunState::Succeeded];
    assert_eq!(states_first, expected);
    assert_eq!(states_second, expected);
    assert_eq!(run_first.run_id, run_second.run_id);
    assert_eq!(run_first.state, MacroRunState::Succeeded as i32);
    assert_eq!(run_second.state, MacroRunState::Succeeded as i32);
    assert!(run_first.output_tail.contains("fanout-ok"));
    assert!(run_second.output_tail.contains("fanout-ok"));
}
