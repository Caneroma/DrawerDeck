//! Discord's choices are held on the PC: a device on Discord's list is refused what is switched
//! off there, whatever its page shows. No Discord is reached.

mod common;

use std::time::Duration;

use common::{
    DeviceCreds, HostOptions, PrePairedDevice, TestClient, authenticate_client, start_harness,
};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    JoinVoiceRequest, MacroList, Scope, Stream as WatchStream, WatchRequest, event, request,
};

#[tokio::test]
async fn a_listed_device_is_refused_a_channel_while_join_is_off() {
    let phone = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Run Phone".to_string(),
            public_key_der: phone.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
        }),
        ..HostOptions::default()
    })
    .await;
    let id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired")
        .device_id
        .clone();
    harness
        .alerts
        .set_connection("discord", true, std::slice::from_ref(&id))
        .expect("listed");
    harness
        .alerts
        .set_choice("discord", "join", false)
        .expect("switched off");

    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &phone, &id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    let response = client
        .send_request(
            1,
            request::Body::JoinVoice(JoinVoiceRequest {
                channel_id: "0123456789abcdef".into(),
            }),
        )
        .await;
    assert_eq!(response.error.expect("refused").message, "Off on the PC.");
}

const DISCORD_VOICE: &str = r#"
[[macros]]
id = "voice"
label = "Voice"
kind = "app"
app = "discord"
does = "voice"
group = "Voice"
"#;

fn off_on_device_for_voice(list: &MacroList) -> bool {
    list.states.iter().any(|state| {
        state.macro_id == "voice"
            && state
                .info
                .as_ref()
                .is_some_and(|info| info.line == "Off on this device")
    })
}

/// The first list within `limit` that `wanted` accepts; none means the test fails.
async fn list_within(
    client: &mut TestClient,
    limit: Duration,
    wanted: impl Fn(&MacroList) -> bool,
) -> Option<MacroList> {
    tokio::time::timeout(limit, async {
        loop {
            let event = client.event_within(Duration::from_millis(100)).await;
            if let Some(event::Body::MacroList(list)) = event.and_then(|event| event.body)
                && wanted(&list)
            {
                return list;
            }
        }
    })
    .await
    .ok()
}

#[tokio::test]
async fn a_device_put_on_or_off_discords_list_gets_its_buttons_again_within_the_recheck() {
    let phone = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(DISCORD_VOICE).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Run Phone".to_string(),
            public_key_der: phone.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
        }),
        ..HostOptions::default()
    })
    .await;
    let id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired")
        .device_id
        .clone();
    harness
        .alerts
        .set_connection("discord", true, std::slice::from_ref(&id))
        .expect("listed");

    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, &phone, &id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    let response = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(response.ok, "{response:?}");
    let first = list_within(&mut client, Duration::from_secs(10), |list| {
        !list.macros.is_empty()
    })
    .await
    .expect("the first list");
    assert!(!off_on_device_for_voice(&first), "listed: {first:?}");

    harness
        .alerts
        .set_connection_device("discord", &id, false, std::slice::from_ref(&id))
        .expect("taken off the list");
    let off = list_within(&mut client, Duration::from_secs(3), off_on_device_for_voice).await;
    assert!(
        off.is_some(),
        "off the list: the voice button must read off"
    );

    harness
        .alerts
        .set_connection_device("discord", &id, true, std::slice::from_ref(&id))
        .expect("put back on the list");
    let on = list_within(&mut client, Duration::from_secs(3), |list| {
        !off_on_device_for_voice(list)
    })
    .await;
    assert!(
        on.is_some(),
        "back on the list: the voice button must not read off"
    );
}
