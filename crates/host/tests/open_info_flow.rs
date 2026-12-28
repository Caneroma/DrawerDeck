//! A device asks the PC to open the page of an info tile (`OpenInfo`). It needs the button's
//! scope and the right of the tile's kind: a device without it gets "Permission denied", an
//! unknown button "Macro not found", a button that is not an info tile is refused, and a tile
//! with no page to open says "Nothing to open". Nothing is opened yet, and nothing of the value
//! is sent.

mod common;

use common::{DeviceCreds, HostOptions, PrePairedDevice, authenticate_client, start_harness};
use deck_host::macros::MacroRegistry;
use deck_protocol::{OpenInfoRequest, Scope, request, response};

const CATALOG: &str = r#"
[[macros]]
id = "pulls"
label = "Pull requests"
kind = "info"

[macros.info]
shows = "pulls"

[[macros]]
id = "disk"
label = "Disk"
kind = "info"

[macros.info]
shows = "disk"

[[macros]]
id = "city"
label = "Tokyo"
kind = "info"

[macros.info]
shows = "city"
zone = "Asia/Tokyo"

[[macros]]
id = "plain"
label = "Plain"
command = "app"
"#;

/// A phone with `scopes`, paired and signed in to a PC that has the catalogue above.
async fn phone(scopes: Vec<Scope>) -> (common::Harness, common::TestClient, String) {
    let creds = DeviceCreds::generate();
    let macros = MacroRegistry::from_toml(CATALOG).expect("the catalogue loads");
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes,
        }),
        macros: Some(macros),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);
    (harness, client, device)
}

fn open(macro_id: &str) -> request::Body {
    request::Body::OpenInfo(OpenInfoRequest {
        macro_id: macro_id.to_string(),
    })
}

/// The error code of a refused request.
fn code_of(response: &deck_protocol::Response) -> String {
    response.error.clone().expect("an error").code
}

#[tokio::test]
async fn a_device_without_the_right_of_the_tile_is_refused() {
    let (_harness, mut client, _device) = phone(vec![Scope::MacrosRun, Scope::SystemRead]).await;
    let response = client.send_request(1, open("pulls")).await;
    assert!(!response.ok);
    assert_eq!(code_of(&response), "PERMISSION_DENIED");
}

#[tokio::test]
async fn a_device_without_the_run_scope_is_refused() {
    let (_harness, mut client, _device) = phone(vec![Scope::SystemRead]).await;
    let response = client.send_request(1, open("disk")).await;
    assert_eq!(code_of(&response), "PERMISSION_DENIED");
}

#[tokio::test]
async fn an_unknown_button_is_not_found() {
    let (_harness, mut client, _device) = phone(vec![Scope::MacrosRun, Scope::SystemRead]).await;
    let response = client.send_request(1, open("nothing")).await;
    assert_eq!(code_of(&response), "NOT_FOUND");
}

#[tokio::test]
async fn a_button_that_is_not_an_info_tile_is_refused() {
    let (_harness, mut client, _device) = phone(vec![Scope::MacrosRun, Scope::SystemRead]).await;
    let response = client.send_request(1, open("plain")).await;
    assert_eq!(code_of(&response), "INVALID_ARGUMENT");
    let message = response.error.expect("an error").message;
    assert_eq!(message, "Not an info tile");
}

#[tokio::test]
async fn a_tile_with_the_right_and_no_page_says_nothing_to_open() {
    let (_harness, mut client, _device) = phone(vec![Scope::MacrosRun, Scope::SystemRead]).await;
    let response = client.send_request(1, open("disk")).await;
    assert!(!response.ok);
    assert_eq!(code_of(&response), "INVALID_ARGUMENT");
    assert_eq!(response.error.expect("an error").message, "Nothing to open");
    // A city tile needs no right of its own, and has no page either.
    let city = client.send_request(2, open("city")).await;
    assert_eq!(city.error.expect("an error").message, "Nothing to open");
    assert!(!matches!(city.result, Some(response::Result::Ack(_))));
}
