mod common;

use std::time::Duration;

use common::{
    DeviceCreds, HostOptions, ScriptedApprover, all_scopes, authenticate_client,
    pair_and_authenticate, pair_client, start_harness,
};
use deck_host::pairing::ClientKind;
use deck_protocol::{PingRequest, request};

#[tokio::test]
async fn pairing_a_same_name_device_replaces_the_old_one_and_closes_its_connection() {
    let (approver, decisions) = ScriptedApprover::new();
    let harness = start_harness(HostOptions {
        approver: approver.clone(),
        ..HostOptions::default()
    })
    .await;

    decisions.send(true).expect("first decision");
    let (mut old, old_creds, old_id) =
        pair_and_authenticate(&harness, "OnePlus CPH2649", &all_scopes()).await;

    decisions.send(true).expect("second decision");
    let (mut fresh, _, fresh_id) =
        pair_and_authenticate(&harness, "  onePlus cph2649", &all_scopes()).await;

    let seen = approver.seen();
    assert_eq!(seen.len(), 2);
    assert!(seen[0].replaces.is_none(), "first pairing replaces nothing");
    let replaced = seen[1]
        .replaces
        .as_ref()
        .expect("second approval names the device it replaces");
    assert_eq!(replaced.device_id, old_id);
    assert_eq!(replaced.name, "OnePlus CPH2649");
    assert!(replaced.last_seen_ms.is_some());

    old.expect_closed_within(Duration::from_secs(1)).await;
    let stored: Vec<String> = harness.devices().into_iter().map(|d| d.device_id).collect();
    assert_eq!(stored, vec![fresh_id.clone()], "old record removed on disk");

    let mut retry = harness.connect().await;
    let auth = authenticate_client(&mut retry, &old_creds, &old_id).await;
    assert!(!auth.ok, "replaced device must not authenticate");
    retry.expect_closed().await;

    let ping = fresh
        .send_request(1, request::Body::Ping(PingRequest { client_time_ms: 42 }))
        .await;
    assert!(ping.ok, "the replacement stays connected");
}

#[tokio::test]
async fn a_browser_pairing_replaces_a_native_device_with_the_same_name() {
    let (approver, decisions) = ScriptedApprover::new();
    let harness = start_harness(HostOptions {
        approver: approver.clone(),
        ..HostOptions::default()
    })
    .await;

    decisions.send(true).expect("first decision");
    let (mut phone, _, phone_id) = pair_and_authenticate(&harness, "Laptop", &all_scopes()).await;

    decisions.send(true).expect("second decision");
    let creds = DeviceCreds::generate();
    let token = harness.pairing_token();
    let mut browser = harness.connect_browser().await;
    let decision = pair_client(&mut browser, &creds, &token, "Laptop", &all_scopes()).await;
    assert!(
        decision.accepted,
        "browser pairing accepted: {}",
        decision.reason
    );
    browser.expect_closed().await;

    let seen = approver.seen();
    assert_eq!(seen[1].kind, ClientKind::Browser);
    assert_eq!(
        seen[1].replaces.as_ref().map(|d| d.device_id.as_str()),
        Some(phone_id.as_str())
    );
    phone.expect_closed_within(Duration::from_secs(1)).await;
    assert_eq!(harness.devices().len(), 1);
    assert_eq!(harness.devices()[0].device_id, decision.device_id);
}

#[tokio::test]
async fn a_name_that_matches_nothing_replaces_nothing() {
    let (approver, decisions) = ScriptedApprover::new();
    let harness = start_harness(HostOptions {
        approver: approver.clone(),
        ..HostOptions::default()
    })
    .await;

    decisions.send(true).expect("first decision");
    let (mut first, _, _) = pair_and_authenticate(&harness, "Pixel Phone", &all_scopes()).await;
    decisions.send(true).expect("second decision");
    let (mut second, _, _) = pair_and_authenticate(&harness, "Old Tablet", &all_scopes()).await;

    assert!(
        approver
            .seen()
            .iter()
            .all(|request| request.replaces.is_none())
    );
    assert_eq!(harness.devices().len(), 2);
    let ping = first
        .send_request(1, request::Body::Ping(PingRequest { client_time_ms: 1 }))
        .await;
    assert!(ping.ok, "the other device is untouched");
    let ping = second
        .send_request(2, request::Body::Ping(PingRequest { client_time_ms: 2 }))
        .await;
    assert!(ping.ok);
}
