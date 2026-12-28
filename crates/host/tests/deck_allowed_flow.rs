//! A button not allowed yet is refused over the wire by a hold, a wheel, a slider and a
//! one-of-a-few choice, and the catalog says so. Nothing is pressed or set.
mod common;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::macros::MacroRegistry;
use deck_protocol::{ChooseRequest, HoldKeysRequest, Response, Scope, SetLevelRequest, request};

const MACROS: &str = r#"
[[macros]]
id = "held"
label = "Held"
kind = "hotkey"
keys = ["ctrl", "escape"]
hold = true
allowed = false

[[macros]]
id = "vol"
label = "Volume"
kind = "level"
allowed = false

[macros.level]
of = "pc"
how = "wheel"

[[macros]]
id = "outputs"
label = "Sound"
kind = "few"
allowed = false

[macros.few]
outputs = [
  { name = "sink-secret-card", port = "port-secret-speaker", label = "Speakers", icon = ":speaker-high" },
  { name = "sink-secret-other", label = "Other", icon = ":monitor" },
]
"#;

async fn start() -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let registry = MacroRegistry::from_toml(MACROS).expect("valid macros");
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        pre_paired: Some(PrePairedDevice {
            name: "Allowed Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::MacrosRun],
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

async fn connect(harness: &Harness, creds: &DeviceCreds, device_id: &str) -> TestClient {
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

fn code_of(response: &Response) -> String {
    assert!(!response.ok, "expected a refusal: {response:?}");
    response.error.clone().expect("an error").code
}

#[tokio::test]
async fn hold_wheel_slider_and_choice_are_refused_as_not_allowed() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;

    let hold = client
        .send_request(
            1,
            request::Body::HoldKeys(HoldKeysRequest {
                macro_id: "held".to_string(),
                again: false,
            }),
        )
        .await;
    assert_eq!(code_of(&hold), "NOT_ALLOWED");

    let level = client
        .send_request(
            2,
            request::Body::SetLevel(SetLevelRequest {
                macro_id: "vol".to_string(),
                value: 0.5,
            }),
        )
        .await;
    assert_eq!(code_of(&level), "NOT_ALLOWED");

    let choice = client
        .send_request(
            3,
            request::Body::Choose(ChooseRequest {
                macro_id: "outputs".to_string(),
                choice: 0,
            }),
        )
        .await;
    assert_eq!(code_of(&choice), "NOT_ALLOWED");
}
