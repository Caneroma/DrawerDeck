//! A volume step over the connection while a phone watches the media stream (its music bar): the
//! step sets the PC's sound and reads it back, and it must succeed, not read the last sample the
//! phone was sent. Nothing real is set: the PC's media is the simulated one of the test host.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::macros::MacroRegistry;
use deck_host::media::mock::MockMediaBackend;
use deck_protocol::{
    MacroList, MacroRunState, Scope, Stream as WatchStream, WatchRequest, event, request,
};

const MACROS: &str = r#"
[[macros]]
id = "sound"
label = "Sound"
kind = "steps"

[[macros.step]]
kind = "volume"
volume = 40
"#;

const SUCCEEDED: i32 = MacroRunState::Succeeded as i32;

async fn start() -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(MACROS).expect("valid macros")),
        media: Some(Arc::new(MockMediaBackend::new())),
        pre_paired: Some(PrePairedDevice {
            name: "Music Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun, Scope::SystemRead],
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

async fn connect_watching_media(
    harness: &Harness,
    creds: &DeviceCreds,
    device_id: &str,
) -> TestClient {
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    for (id, stream) in [(1, WatchStream::Macros), (2, WatchStream::Media)] {
        let watch = client
            .send_request(
                id,
                request::Body::Watch(WatchRequest {
                    stream: stream as i32,
                }),
            )
            .await;
        assert!(watch.ok, "{watch:?}");
    }
    client
}

/// The next macro list for which `done` holds.
async fn list_until(
    client: &mut TestClient,
    mut done: impl FnMut(&MacroList) -> bool,
) -> MacroList {
    tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(event::Body::MacroList(list)) = client.recv_event().await.body
                && done(&list)
            {
                return list;
            }
        }
    })
    .await
    .expect("the list arrives in time")
}

#[tokio::test]
async fn a_volume_step_succeeds_while_a_phone_watches_the_media_stream() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect_watching_media(&harness, &creds, &device_id).await;
    let run = client
        .send_request(
            3,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "sound".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert!(run.ok, "{run:?}");
    let list = list_until(&mut client, |list| {
        list.runs
            .iter()
            .any(|run| run.macro_id == "sound" && run.state != MacroRunState::Running as i32)
    })
    .await;
    let run = list
        .runs
        .iter()
        .find(|run| run.macro_id == "sound")
        .expect("the run");
    assert_eq!(run.state, SUCCEEDED, "{run:?}");
}
