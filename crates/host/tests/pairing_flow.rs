mod common;

use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use common::{
    AlwaysApprove, DenyAll, DeviceCreds, HostOptions, PrePairedDevice, ScriptedApprover,
    TestClient, all_scopes, authenticate_client, envelope, pair_client, random_nonce,
    scope_numbers, start_harness,
};
use deck_host::pairing::{APPROVAL_TIMEOUT, ApprovalRequest, PairingApprover};
use deck_protocol::{AuthResult, ClientAuth, PairDecision, Request, envelope, request};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use uuid::Uuid;

fn expect_pair_decision(envelope: deck_protocol::Envelope) -> PairDecision {
    match envelope.body {
        Some(envelope::Body::PairDecision(decision)) => decision,
        other => panic!("expected PairDecision, got {other:?}"),
    }
}

fn expect_auth_result(envelope: deck_protocol::Envelope) -> AuthResult {
    match envelope.body {
        Some(envelope::Body::AuthResult(result)) => result,
        other => panic!("expected AuthResult, got {other:?}"),
    }
}

#[tokio::test]
async fn full_pair_and_reconnect_authenticates() {
    let harness = start_harness(HostOptions {
        approver: Arc::new(AlwaysApprove),
        ..HostOptions::default()
    })
    .await;

    let creds = DeviceCreds::generate();
    let scopes = all_scopes();
    let token = harness.pairing_token();
    let mut pairing_client = harness.connect().await;

    assert_eq!(pairing_client.hello.protocol_version, 1);
    assert_eq!(pairing_client.hello.host_id, harness.identity.host_id);
    assert_eq!(pairing_client.hello.host_name, "Test Deck Host");
    assert_eq!(pairing_client.hello.server_nonce.len(), 32);
    assert!(pairing_client.hello.server_time_ms > 0);

    let decision = pair_client(&mut pairing_client, &creds, &token, "Pixel Phone", &scopes).await;
    assert!(decision.accepted, "reason: {}", decision.reason);
    assert!(decision.reason.is_empty());
    assert_eq!(decision.granted_scopes, scope_numbers(&scopes));
    let parsed = Uuid::parse_str(&decision.device_id).expect("device id is UUID");
    assert_eq!(parsed.get_version_num(), 4);
    pairing_client.expect_closed().await;

    let stored = harness.devices();
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].device_id, decision.device_id);
    assert_eq!(stored[0].name, "Pixel Phone");
    assert_eq!(stored[0].public_key_der, creds.public_key_der);
    assert_eq!(stored[0].scope_numbers, scope_numbers(&scopes));
    assert!(stored[0].paired_at_ms > 0);

    let mut client = harness.connect().await;
    assert_ne!(
        client.hello.server_nonce, pairing_client.hello.server_nonce,
        "each connection gets a fresh server nonce"
    );
    let auth = authenticate_client(&mut client, &creds, &decision.device_id).await;
    assert!(auth.ok, "reason: {}", auth.reason);
    assert_eq!(auth.granted_scopes, scope_numbers(&scopes));
    assert!(auth.server_time_ms > 0);
    assert!(auth.reason.is_empty());

    let pong = client
        .send_request(
            7,
            request::Body::Ping(deck_protocol::PingRequest {
                client_time_ms: 1234,
            }),
        )
        .await;
    assert!(pong.ok);
    match pong.result {
        Some(deck_protocol::response::Result::Pong(pong)) => {
            assert_eq!(pong.client_time_ms, 1234);
            assert!(pong.server_time_ms > 0);
        }
        other => panic!("expected Pong, got {other:?}"),
    }
}

#[tokio::test]
async fn wrong_reused_and_expired_pairing_tokens_are_rejected_and_closed() {
    let harness = start_harness(HostOptions::default()).await;
    let creds = DeviceCreds::generate();

    // Wrong token: signature is valid for the supplied token, but it is not active.
    let mut client = harness.connect().await;
    let wrong_token = "00".repeat(32);
    assert_ne!(wrong_token, harness.pairing_token());
    let server_nonce = client.server_nonce();
    let request = creds.pair_request(&wrong_token, "Wrong Token", &server_nonce, &all_scopes());
    client
        .send_envelope(&envelope(envelope::Body::PairRequest(request)))
        .await;
    let decision = expect_pair_decision(client.recv_envelope().await);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, "Pairing code invalid or expired");
    assert!(decision.device_id.is_empty());
    assert!(decision.granted_scopes.is_empty());
    client.expect_closed().await;
    assert!(harness.devices().is_empty());

    // Reusing the consumed token on a fresh connection is rejected generically.
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    let accepted = pair_client(&mut first, &creds, &token, "Phone", &all_scopes()).await;
    assert!(accepted.accepted);
    first.expect_closed().await;
    assert_eq!(harness.devices().len(), 1);

    let mut replay = harness.connect().await;
    let server_nonce = replay.server_nonce();
    let replay_request = creds.pair_request(&token, "Replay", &server_nonce, &all_scopes());
    replay
        .send_envelope(&envelope(envelope::Body::PairRequest(replay_request)))
        .await;
    let decision = expect_pair_decision(replay.recv_envelope().await);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, "Pairing code invalid or expired");
    replay.expect_closed().await;
    assert_eq!(harness.devices().len(), 1);

    // A token whose TTL elapsed before the request is rejected the same way.
    let expired = start_harness(HostOptions {
        ttl: Duration::ZERO,
        ..HostOptions::default()
    })
    .await;
    let expired_token = expired.pairing_token();
    let mut expired_client = expired.connect().await;
    let server_nonce = expired_client.server_nonce();
    let expired_request =
        creds.pair_request(&expired_token, "Expired", &server_nonce, &all_scopes());
    expired_client
        .send_envelope(&envelope(envelope::Body::PairRequest(expired_request)))
        .await;
    let decision = expect_pair_decision(expired_client.recv_envelope().await);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, "Pairing code invalid or expired");
    expired_client.expect_closed().await;
    assert!(expired.devices().is_empty());
}

#[tokio::test]
async fn a_used_code_gives_a_new_code_without_the_timer_and_the_old_one_stays_refused() {
    let harness = start_harness(HostOptions {
        approver: Arc::new(AlwaysApprove),
        ..HostOptions::default()
    })
    .await;
    // The long interval means only a used code can bring the next one here.
    let mut ticker = tokio::time::interval(Duration::from_secs(3600));
    ticker.tick().await;
    let old_token = harness.pairing_token();

    let creds_a = DeviceCreds::generate();
    let mut client_a = harness.connect().await;
    let decision_a = pair_client(
        &mut client_a,
        &creds_a,
        &old_token,
        "Phone A",
        &all_scopes(),
    )
    .await;
    assert!(decision_a.accepted, "reason: {}", decision_a.reason);
    client_a.expect_closed().await;

    let new_token = tokio::time::timeout(
        Duration::from_secs(5),
        harness.pairing.next_token(&mut ticker),
    )
    .await
    .expect("a used code gives a new code without waiting for the timer");
    assert_ne!(new_token.token, old_token);

    let creds_b = DeviceCreds::generate();
    let mut client_b = harness.connect().await;
    let decision_b = pair_client(
        &mut client_b,
        &creds_b,
        &new_token.token,
        "Phone B",
        &all_scopes(),
    )
    .await;
    assert!(decision_b.accepted, "reason: {}", decision_b.reason);
    client_b.expect_closed().await;

    let creds_old = DeviceCreds::generate();
    let mut client_old = harness.connect().await;
    let server_nonce = client_old.server_nonce();
    let old_request = creds_old.pair_request(&old_token, "Old", &server_nonce, &all_scopes());
    client_old
        .send_envelope(&envelope(envelope::Body::PairRequest(old_request)))
        .await;
    let decision_old = expect_pair_decision(client_old.recv_envelope().await);
    assert!(!decision_old.accepted);
    assert_eq!(decision_old.reason, "Pairing code invalid or expired");
    client_old.expect_closed().await;
    assert_eq!(harness.devices().len(), 2);
}

#[tokio::test]
async fn denied_approval_rejects_and_does_not_persist_device() {
    let harness = start_harness(HostOptions {
        approver: Arc::new(DenyAll),
        ..HostOptions::default()
    })
    .await;
    let creds = DeviceCreds::generate();
    let token = harness.pairing_token();
    let mut client = harness.connect().await;
    let decision = pair_client(&mut client, &creds, &token, "Denied Phone", &all_scopes()).await;
    assert!(!decision.accepted);
    assert_eq!(decision.reason, "Denied on host");
    assert!(decision.device_id.is_empty());
    assert!(decision.granted_scopes.is_empty());
    client.expect_closed().await;
    assert!(harness.devices().is_empty());
}

#[tokio::test]
async fn pair_pending_is_sent_before_approval_completes() {
    let (approver, decision_tx) = ScriptedApprover::new();
    let approver_dyn: Arc<dyn PairingApprover> = approver.clone();
    let harness = start_harness(HostOptions {
        approver: approver_dyn,
        ..HostOptions::default()
    })
    .await;
    let creds = DeviceCreds::generate();
    let token = harness.pairing_token();
    let mut client = harness.connect().await;
    let server_nonce = client.server_nonce();
    let request = creds.pair_request(&token, "Blocked Phone", &server_nonce, &all_scopes());
    client
        .send_envelope(&envelope(envelope::Body::PairRequest(request)))
        .await;

    // The server must send PairPending without waiting for the host user.
    let pending = client.recv_envelope().await;
    assert!(
        matches!(
            pending.body,
            Some(envelope::Body::PairPending(deck_protocol::PairPending {}))
        ),
        "expected PairPending before approval, got {:?}",
        pending.body
    );

    decision_tx.send(true).expect("send approval decision");
    let decision = expect_pair_decision(client.recv_envelope().await);
    assert!(decision.accepted);
    assert_eq!(decision.granted_scopes, scope_numbers(&all_scopes()));
    client.expect_closed().await;

    let seen = approver.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].device_name, "Blocked Phone");
    let left = seen[0].deadline.saturating_duration_since(Instant::now());
    assert!(left <= APPROVAL_TIMEOUT && left > APPROVAL_TIMEOUT - Duration::from_secs(10));
    assert_eq!(APPROVAL_TIMEOUT, Duration::from_secs(120));
    assert_eq!(seen[0].scopes, all_scopes());
    let expected_addr = client.local_addr.to_string();
    assert_eq!(seen[0].remote_addr.as_deref(), Some(expected_addr.as_str()));
    assert_eq!(harness.devices().len(), 1);
}

#[tokio::test]
async fn concurrent_pairing_with_same_token_allows_only_one_device() {
    let (approver, decision_tx) = ScriptedApprover::new();
    let approver_dyn: Arc<dyn PairingApprover> = approver.clone();
    let harness = start_harness(HostOptions {
        approver: approver_dyn,
        ..HostOptions::default()
    })
    .await;
    let token = harness.pairing_token();
    let creds_one = DeviceCreds::generate();
    let creds_two = DeviceCreds::generate();
    let mut client_one = harness.connect().await;
    let mut client_two = harness.connect().await;

    let nonce_one = client_one.server_nonce();
    let request_one = creds_one.pair_request(&token, "First", &nonce_one, &all_scopes());
    client_one
        .send_envelope(&envelope(envelope::Body::PairRequest(request_one)))
        .await;
    let pending_one = client_one.recv_envelope().await;
    assert!(matches!(
        pending_one.body,
        Some(envelope::Body::PairPending(deck_protocol::PairPending {}))
    ));

    let nonce_two = client_two.server_nonce();
    let request_two = creds_two.pair_request(&token, "Second", &nonce_two, &all_scopes());
    client_two
        .send_envelope(&envelope(envelope::Body::PairRequest(request_two)))
        .await;
    // The second request is checked at once and gets PairPending, then waits in
    // line behind the first. It must not get a decision while the first is pending.
    expect_pending_soon(&mut client_two).await;
    client_two.expect_no_event(Duration::from_millis(150)).await;

    decision_tx.send(true).expect("send approval decision");
    let decision_one = expect_pair_decision(client_one.recv_envelope().await);
    assert!(decision_one.accepted);
    client_one.expect_closed().await;

    let decision_two = expect_pair_decision(client_two.recv_envelope().await);
    assert!(!decision_two.accepted);
    assert_eq!(decision_two.reason, "Pairing code invalid or expired");
    client_two.expect_closed().await;

    assert_eq!(harness.devices().len(), 1);
    assert_eq!(harness.devices()[0].device_id, decision_one.device_id);
}

#[tokio::test]
async fn bad_signature_and_unknown_device_fail_with_generic_auth_failure() {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Paired Phone".to_string(),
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

    // Valid DER signature over the wrong transcript.
    let mut bad_signature = harness.connect().await;
    let server_nonce = bad_signature.server_nonce();
    let client_nonce = random_nonce();
    let mut auth = creds.client_auth(&device_id, &server_nonce, &client_nonce);
    auth.signature = creds.sign(b"deck-auth-v1\nwrong transcript");
    bad_signature
        .send_envelope(&envelope(envelope::Body::ClientAuth(auth)))
        .await;
    let result = expect_auth_result(bad_signature.recv_envelope().await);
    assert!(!result.ok);
    assert_eq!(result.reason, "Authentication failed");
    assert!(result.granted_scopes.is_empty());
    bad_signature.expect_closed().await;

    // Unknown device id, otherwise well-formed request.
    let mut unknown = harness.connect().await;
    let server_nonce = unknown.server_nonce();
    let client_nonce = random_nonce();
    let unknown_id = Uuid::new_v4().to_string();
    let auth = creds.client_auth(&unknown_id, &server_nonce, &client_nonce);
    unknown
        .send_envelope(&envelope(envelope::Body::ClientAuth(auth)))
        .await;
    let result = expect_auth_result(unknown.recv_envelope().await);
    assert!(!result.ok);
    assert_eq!(result.reason, "Authentication failed");
    assert!(result.granted_scopes.is_empty());
    unknown.expect_closed().await;

    // Invalid nonce and signature lengths use the same generic result.
    for auth in [
        ClientAuth {
            device_id: device_id.clone(),
            client_nonce: vec![7u8; 31],
            signature: creds.sign(b"irrelevant"),
        },
        ClientAuth {
            device_id: device_id.clone(),
            client_nonce: random_nonce().to_vec(),
            signature: vec![1u8; 7],
        },
    ] {
        let mut bad_length = harness.connect().await;
        bad_length
            .send_envelope(&envelope(envelope::Body::ClientAuth(auth)))
            .await;
        let result = expect_auth_result(bad_length.recv_envelope().await);
        assert!(!result.ok);
        assert_eq!(result.reason, "Authentication failed");
        assert!(result.granted_scopes.is_empty());
        bad_length.expect_closed().await;
    }
}

#[tokio::test]
async fn non_handshake_wrong_version_and_malformed_first_envelopes_close() {
    let harness = start_harness(HostOptions::default()).await;

    // Non-handshake first envelope.
    let mut non_handshake = harness.connect().await;
    non_handshake
        .send_envelope(&envelope(envelope::Body::Request(Request {
            id: 1,
            body: Some(request::Body::Ping(deck_protocol::PingRequest {
                client_time_ms: 1,
            })),
        })))
        .await;
    non_handshake.expect_closed().await;

    // Wrong envelope protocol version.
    let creds = DeviceCreds::generate();
    let token = harness.pairing_token();
    let mut wrong_version = harness.connect().await;
    let server_nonce = wrong_version.server_nonce();
    let request = creds.pair_request(&token, "Wrong Version", &server_nonce, &all_scopes());
    let mut bad_envelope = envelope(envelope::Body::PairRequest(request));
    bad_envelope.protocol_version = 2;
    wrong_version.send_envelope(&bad_envelope).await;
    wrong_version.expect_closed().await;

    // Malformed protobuf bytes.
    let mut malformed = harness.connect().await;
    malformed.send_raw_binary(vec![0xff, 0xff, 0xff]).await;
    malformed.expect_closed().await;

    // Wrong first envelope type in an otherwise valid envelope.
    let mut wrong_type = harness.connect().await;
    wrong_type
        .send_envelope(&envelope(envelope::Body::ServerHello(
            deck_protocol::ServerHello {
                protocol_version: 1,
                host_id: "fake".to_string(),
                host_name: "Fake".to_string(),
                server_nonce: vec![0u8; 32],
                server_time_ms: 0,
            },
        )))
        .await;
    wrong_type.expect_closed().await;

    assert!(harness.devices().is_empty());
}

#[tokio::test]
async fn handshake_times_out_after_ten_seconds() {
    let harness = start_harness(HostOptions::default()).await;
    let mut client = harness.connect().await;
    let started = Instant::now();
    client.expect_closed_within(Duration::from_secs(12)).await;
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_secs(9),
        "handshake closed too early: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(12),
        "handshake should close around 10s, took {elapsed:?}"
    );
}

const NO_ANSWER: &str = "No answer on the PC. Try again.";

type Shown = (ApprovalRequest, mpsc::Sender<bool>);

/// Hands each request to the test and waits for the test's answer. It gives up
/// as soon as the device has left, as the window and the terminal do, and
/// otherwise waits however long it takes: the server must not depend on the
/// approver to give up.
struct HandApprover(UnboundedSender<Shown>);

impl PairingApprover for HandApprover {
    fn approve(&self, request: &ApprovalRequest) -> bool {
        let (reply, answer) = mpsc::channel();
        let _ = self.0.send((request.clone(), reply));
        loop {
            match answer.recv_timeout(Duration::from_millis(10)) {
                Ok(allowed) => return allowed,
                Err(mpsc::RecvTimeoutError::Timeout) if request.departed.has_left() => {
                    return false;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
}

/// Answers yes exactly when the time is up.
struct AnswersAtTheLimit;

impl PairingApprover for AnswersAtTheLimit {
    fn approve(&self, request: &ApprovalRequest) -> bool {
        std::thread::sleep(request.deadline.saturating_duration_since(Instant::now()));
        true
    }
}

async fn hand_harness(limit: Duration) -> (common::Harness, UnboundedReceiver<Shown>) {
    let (tx, shown) = unbounded_channel();
    let harness = start_harness(HostOptions {
        approver: Arc::new(HandApprover(tx)),
        approval_timeout: limit,
        ..HostOptions::default()
    })
    .await;
    (harness, shown)
}

async fn ask_to_pair(client: &mut TestClient, token: &str, name: &str) {
    let request =
        DeviceCreds::generate().pair_request(token, name, &client.server_nonce(), &all_scopes());
    client
        .send_envelope(&envelope(envelope::Body::PairRequest(request)))
        .await;
}

async fn expect_pending(client: &mut TestClient) {
    let pending = client.recv_envelope().await;
    assert!(matches!(
        pending.body,
        Some(envelope::Body::PairPending(deck_protocol::PairPending {}))
    ));
}

#[tokio::test]
async fn unanswered_pairing_is_refused_and_a_late_approve_pairs_nothing() {
    let (harness, mut shown) = hand_harness(Duration::from_secs(1)).await;
    let token = harness.pairing_token();

    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "Forgotten").await;
    expect_pending(&mut first).await;
    let (_, forgotten) = shown.recv().await.expect("shown");
    let decision = expect_pair_decision(first.recv_envelope().await);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, NO_ANSWER);
    assert!(decision.device_id.is_empty());
    assert!(decision.granted_scopes.is_empty());
    first.expect_closed().await;
    assert!(harness.devices().is_empty());

    // The same code still works, and the forgotten call does not hold anyone up.
    let mut second = harness.connect().await;
    ask_to_pair(&mut second, &token, "Second").await;
    expect_pending(&mut second).await;
    let (_, reply) = shown.recv().await.expect("shown");
    forgotten
        .send(true)
        .expect("the first approver is still waiting");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(harness.devices().is_empty(), "a late approve pairs nothing");
    reply.send(true).expect("answer");
    assert!(expect_pair_decision(second.recv_envelope().await).accepted);
    let devices = harness.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "Second");
}

#[tokio::test]
async fn limit_starts_when_shown_and_an_answer_just_before_it_counts() {
    let limit = Duration::from_secs(3);
    let (harness, mut shown) = hand_harness(limit).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    let mut second = harness.connect().await;
    ask_to_pair(&mut first, &token, "First").await;
    expect_pending(&mut first).await;
    let (first_shown, _unanswered) = shown.recv().await.expect("shown");
    ask_to_pair(&mut second, &token, "Second").await;

    // Wait most of the limit out, so the client's own read timeout covers the rest.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(
        expect_pair_decision(first.recv_envelope().await).reason,
        NO_ANSWER
    );
    expect_pending(&mut second).await;
    let (second_shown, reply) = shown.recv().await.expect("shown");
    assert!(second_shown.deadline >= first_shown.deadline + limit);

    // Longer than what was left of the limit when the second request arrived.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    reply.send(true).expect("answer");
    assert!(expect_pair_decision(second.recv_envelope().await).accepted);
    assert_eq!(harness.devices().len(), 1);
}

#[tokio::test]
async fn an_approve_that_arrives_at_the_limit_is_too_late() {
    let harness = start_harness(HostOptions {
        approver: Arc::new(AnswersAtTheLimit),
        approval_timeout: Duration::from_millis(200),
        ..HostOptions::default()
    })
    .await;
    let mut client = harness.connect().await;
    ask_to_pair(&mut client, &harness.pairing_token(), "Too late").await;
    expect_pending(&mut client).await;
    let decision = expect_pair_decision(client.recv_envelope().await);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, NO_ANSWER);
    assert!(harness.devices().is_empty());
}

/// Connect and ask to pair while another request holds the PC.
async fn join_queue(harness: &common::Harness, token: &str, name: &str) -> TestClient {
    let mut client = harness.connect().await;
    ask_to_pair(&mut client, token, name).await;
    // Every queued phone gets PairPending at once, and the queue order is known from here on.
    expect_pending_soon(&mut client).await;
    client
}

#[tokio::test]
async fn a_queued_phone_that_left_gets_no_card() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "First").await;
    expect_pending(&mut first).await;
    let (_, first_reply) = shown.recv().await.expect("shown");

    // Gone without a word.
    drop(join_queue(&harness, &token, "Dropped").await);
    // Gone with a Close frame, the socket not yet torn down.
    let mut closed = join_queue(&harness, &token, "Closed").await;
    closed.send_close().await;
    // The same, with a ping waiting in front of the Close frame.
    let mut pinged_closed = join_queue(&harness, &token, "Pinged and closed").await;
    pinged_closed.send_ping().await;
    pinged_closed.send_close().await;
    // A phone says nothing after its request, so anything else ends the connection.
    let mut chatty = join_queue(&harness, &token, "Chatty").await;
    chatty.send_raw_binary(vec![0]).await;
    let mut texting = join_queue(&harness, &token, "Texting").await;
    texting.send_raw_text("hello").await;
    // Still there; a ping is harmless.
    let mut stayer = join_queue(&harness, &token, "Stayer").await;
    stayer.send_ping().await;

    first_reply.send(false).expect("answer");
    let (next, reply) = shown.recv().await.expect("shown");
    assert_eq!(next.device_name, "Stayer");
    chatty.expect_closed().await;
    texting.expect_closed().await;
    reply.send(true).expect("answer");
    // The code was not used up by the phones that left.
    assert!(expect_pair_decision(stayer.recv_envelope().await).accepted);
    let devices = harness.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "Stayer");
}

/// Polls until `check` holds, for at most `within`.
async fn wait_until(within: Duration, mut check: impl FnMut() -> bool) {
    let until = tokio::time::Instant::now() + within;
    while !check() {
        assert!(
            tokio::time::Instant::now() < until,
            "condition not met in time"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The next message, which must be PairPending and arrive well under a second.
async fn expect_pending_soon(client: &mut TestClient) {
    let pending = tokio::time::timeout(Duration::from_secs(1), client.recv_envelope())
        .await
        .expect("PairPending within a second");
    assert!(matches!(
        pending.body,
        Some(envelope::Body::PairPending(deck_protocol::PairPending {}))
    ));
}

/// The next message, which must be a refusal that arrives well under a second.
async fn expect_refusal_soon(client: &mut TestClient, reason: &str) {
    let envelope = tokio::time::timeout(Duration::from_secs(1), client.recv_envelope())
        .await
        .expect("PairDecision within a second");
    let decision = expect_pair_decision(envelope);
    assert!(!decision.accepted);
    assert_eq!(decision.reason, reason);
    assert!(decision.device_id.is_empty());
}

const INVALID_CODE: &str = "Pairing code invalid or expired";

#[tokio::test]
async fn a_device_that_leaves_while_its_card_shows_loses_the_card() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "Leaves").await;
    expect_pending(&mut first).await;
    let (leaving, _unanswered) = shown.recv().await.expect("shown");

    drop(first);
    wait_until(Duration::from_millis(500), || leaving.departed.has_left()).await;

    // The next device is asked about at once, and the code still works for it.
    let mut next = harness.connect().await;
    ask_to_pair(&mut next, &token, "Next").await;
    expect_pending_soon(&mut next).await;
    let (asked, reply) = shown.recv().await.expect("shown");
    assert_eq!(asked.device_name, "Next");
    reply.send(true).expect("answer");
    assert!(expect_pair_decision(next.recv_envelope().await).accepted);
    let devices = harness.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "Next");
}

#[tokio::test]
async fn a_device_that_leaves_as_its_card_is_allowed_is_not_stored() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut leaving = harness.connect().await;
    ask_to_pair(&mut leaving, &token, "Gone").await;
    expect_pending(&mut leaving).await;
    let (request, reply) = shown.recv().await.expect("shown");

    drop(leaving);
    wait_until(Duration::from_millis(500), || request.departed.has_left()).await;
    // The approver has given up already, so this answer goes nowhere.
    let _ = reply.send(true);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        harness.devices().is_empty(),
        "a device that left pairs nothing"
    );
}

#[tokio::test]
async fn a_ping_during_the_card_keeps_it_and_a_data_frame_takes_it_back() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut pinged = harness.connect().await;
    ask_to_pair(&mut pinged, &token, "Pinged").await;
    expect_pending(&mut pinged).await;
    let (request, reply) = shown.recv().await.expect("shown");
    pinged.send_ping().await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        !request.departed.has_left(),
        "a ping does not end the request"
    );
    reply.send(true).expect("answer");
    assert!(expect_pair_decision(pinged.recv_envelope().await).accepted);

    // A phone says nothing after its request, so data from it takes the card back.
    // The first code is used up now, so this one asks with the next code.
    let token = harness.pairing_token();
    let mut chatty = harness.connect().await;
    ask_to_pair(&mut chatty, &token, "Chatty").await;
    expect_pending(&mut chatty).await;
    let (request, _unanswered) = shown.recv().await.expect("shown");
    chatty.send_raw_binary(vec![0]).await;
    wait_until(Duration::from_millis(500), || request.departed.has_left()).await;
}

#[tokio::test]
async fn a_second_device_gets_pending_while_the_first_card_is_open() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "First").await;
    expect_pending(&mut first).await;
    let _first_shown = shown.recv().await.expect("shown");

    let mut second = harness.connect().await;
    ask_to_pair(&mut second, &token, "Second").await;
    expect_pending_soon(&mut second).await;
    assert!(shown.try_recv().is_err(), "the second device waits in line");
}

#[tokio::test]
async fn a_wrong_code_is_refused_at_once_while_the_pc_asks_about_another_device() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "First").await;
    expect_pending(&mut first).await;
    let _first_shown = shown.recv().await.expect("shown");

    let mut wrong = harness.connect().await;
    ask_to_pair(&mut wrong, "not-the-code", "Wrong").await;
    expect_refusal_soon(&mut wrong, INVALID_CODE).await;
    wrong.expect_closed().await;
    assert!(shown.try_recv().is_err(), "a wrong code gets no card");
}

#[tokio::test]
async fn two_devices_with_one_code_the_second_is_refused_at_its_turn_and_never_asked() {
    let (harness, mut shown) = hand_harness(APPROVAL_TIMEOUT).await;
    let token = harness.pairing_token();
    let mut first = harness.connect().await;
    ask_to_pair(&mut first, &token, "First").await;
    expect_pending(&mut first).await;
    let (_, reply) = shown.recv().await.expect("shown");

    let mut second = harness.connect().await;
    ask_to_pair(&mut second, &token, "Second").await;
    expect_pending_soon(&mut second).await;

    reply.send(true).expect("answer");
    assert!(expect_pair_decision(first.recv_envelope().await).accepted);
    expect_refusal_soon(&mut second, INVALID_CODE).await;
    assert!(shown.try_recv().is_err(), "the used code gets no card");
    let devices = harness.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].name, "First");
}
