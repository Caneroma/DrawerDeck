mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{
    AlwaysApprove, DenyAll, DeviceCreds, HostOptions, PrePairedDevice, ScriptedApprover,
    all_scopes, authenticate_client, envelope, pair_client, random_nonce, scope_numbers,
    start_harness,
};
use deck_host::pairing::PairingApprover;
use deck_protocol::{AuthResult, ClientAuth, PairDecision, Request, envelope, request};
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
    // The second request blocks behind the server-wide pairing gate and must
    // not receive PairPending or a decision while the first is pending.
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
