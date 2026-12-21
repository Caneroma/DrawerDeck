mod common;

use std::time::Duration;

use common::{
    DeviceCreds, HostOptions, PrePairedDevice, all_scopes, authenticate_client,
    pair_and_authenticate, start_harness,
};
use deck_protocol::{PingRequest, Scope, request};

#[tokio::test]
async fn removed_device_is_disconnected_and_cannot_authenticate_again() {
    let harness = start_harness(HostOptions::default()).await;
    let (mut client, creds, device_id) =
        pair_and_authenticate(&harness, "Pixel Phone", &all_scopes()).await;

    let ping = client
        .send_request(
            1,
            request::Body::Ping(PingRequest {
                client_time_ms: 1234,
            }),
        )
        .await;
    assert!(ping.ok, "live connection answers before removal");

    assert!(harness.remove_device(&device_id), "device existed");
    assert!(harness.devices().is_empty(), "removal persisted to disk");

    client.expect_closed_within(Duration::from_secs(1)).await;

    let mut retry = harness.connect().await;
    let auth = authenticate_client(&mut retry, &creds, &device_id).await;
    assert!(!auth.ok, "removed device must not authenticate");
    assert_eq!(auth.reason, "Authentication failed");
    assert!(auth.granted_scopes.is_empty());
    retry.expect_closed().await;

    assert!(
        !harness.remove_device(&device_id),
        "second removal reports nothing removed"
    );
}

#[tokio::test]
async fn removing_one_device_leaves_other_live_connections_working() {
    let harness = start_harness(HostOptions::default()).await;
    let (mut removed, _, removed_id) =
        pair_and_authenticate(&harness, "Pixel Phone", &all_scopes()).await;
    let (mut kept, _, _) = pair_and_authenticate(&harness, "Old Tablet", &all_scopes()).await;

    assert!(harness.remove_device(&removed_id));
    removed.expect_closed_within(Duration::from_secs(1)).await;

    let ping = kept
        .send_request(
            2,
            request::Body::Ping(PingRequest {
                client_time_ms: 5678,
            }),
        )
        .await;
    assert!(ping.ok, "the other device stays connected");
    assert_eq!(harness.devices().len(), 1);
}

#[tokio::test]
async fn remove_all_closes_every_live_connection_and_blocks_reauthentication() {
    let harness = start_harness(HostOptions::default()).await;
    let (mut first, first_creds, first_id) =
        pair_and_authenticate(&harness, "Pixel Phone", &all_scopes()).await;
    let (mut second, second_creds, second_id) =
        pair_and_authenticate(&harness, "Old Tablet", &all_scopes()).await;

    assert_eq!(harness.remove_all_devices(), 2, "both devices removed");
    assert!(harness.devices().is_empty(), "removal persisted to disk");

    first.expect_closed_within(Duration::from_secs(1)).await;
    second.expect_closed_within(Duration::from_secs(1)).await;

    for (creds, device_id) in [(&first_creds, &first_id), (&second_creds, &second_id)] {
        let mut retry = harness.connect().await;
        let auth = authenticate_client(&mut retry, creds, device_id).await;
        assert!(!auth.ok, "removed device must not authenticate");
        assert_eq!(auth.reason, "Authentication failed");
        assert!(auth.granted_scopes.is_empty());
        retry.expect_closed().await;
    }

    assert_eq!(harness.remove_all_devices(), 0, "nothing left to remove");
}

#[tokio::test]
async fn revoking_power_control_closes_the_live_connection_and_reapplies_on_next_connect() {
    let creds = DeviceCreds::generate();
    let mut scopes = all_scopes();
    scopes.push(Scope::SystemPower);
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Pixel Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes,
        }),
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("paired")
        .device_id
        .clone();

    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &creds, &device_id).await;
    assert!(auth.ok, "device authenticates");
    assert!(
        auth.granted_scopes.contains(&(Scope::SystemPower as i32)),
        "power scope is granted while the toggle is on"
    );
    let ping = client
        .send_request(
            1,
            request::Body::Ping(PingRequest {
                client_time_ms: 1234,
            }),
        )
        .await;
    assert!(ping.ok, "live connection answers before the revoke");

    assert!(!harness.set_power_control("missing", false));
    assert!(harness.set_power_control(&device_id, false));
    client.expect_closed_within(Duration::from_secs(1)).await;
    assert!(
        !harness.devices()[0]
            .scope_numbers
            .contains(&(Scope::SystemPower as i32)),
        "revocation persists to the device store"
    );

    let mut next = harness.connect().await;
    let auth = authenticate_client(&mut next, &creds, &device_id).await;
    assert!(auth.ok, "device still pairs after the revoke");
    assert!(
        !auth.granted_scopes.contains(&(Scope::SystemPower as i32)),
        "the next connect no longer receives the power scope"
    );

    assert!(harness.set_power_control(&device_id, true));
    let mut granted = harness.connect().await;
    let auth = authenticate_client(&mut granted, &creds, &device_id).await;
    assert!(auth.ok, "device authenticates after the grant");
    assert!(
        auth.granted_scopes.contains(&(Scope::SystemPower as i32)),
        "a grant applies on the next connect"
    );
}

#[tokio::test]
async fn remove_all_with_no_devices_returns_zero() {
    let harness = start_harness(HostOptions::default()).await;
    assert_eq!(harness.remove_all_devices(), 0);
    assert!(harness.devices().is_empty());

    let creds = DeviceCreds::generate();
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &creds, "unpaired-device").await;
    assert!(!auth.ok, "an empty store admits no device");
}
