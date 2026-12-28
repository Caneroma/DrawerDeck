//! A device asks the PC to open a GitHub tile's page (`OpenInfo`) with GitHub on: a device in the
//! connection's list opens the page with the PC's opener and gets the Ack once it was handed over;
//! a device outside the list gets "Permission denied" and nothing opens. The opener is a stand-in
//! that records the address; no browser runs, and the real `gh` is never run.

#![cfg(unix)]

mod common;

use std::sync::{Arc, Mutex};

use common::{DeviceCreds, HostOptions, PrePairedDevice, authenticate_client, start_harness};
use deck_host::connections::GITHUB;
use deck_host::input::InputError;
use deck_host::macros::{MacroActions, MacroRegistry};
use deck_protocol::{Modifier, OpenInfoRequest, Scope, request, response};

const CATALOG: &str = r#"
[[macros]]
id = "pulls"
label = "Pull requests"
kind = "info"

[macros.info]
shows = "pulls"
"#;

/// An opener that records each address it was asked to open, and opens nothing: `true` succeeds.
#[derive(Default)]
struct Recorder(Mutex<Vec<String>>);

impl MacroActions for Recorder {
    fn press_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
        Ok(())
    }

    fn open_url_command(&self, url: &str) -> (String, Vec<String>) {
        self.0.lock().unwrap().push(url.to_string());
        ("true".to_string(), Vec::new())
    }
}

/// A PC with GitHub on and a phone with the run scope; `listed` puts the phone in GitHub's list.
async fn pc(listed: bool) -> (common::Harness, common::TestClient, Arc<Recorder>) {
    let creds = DeviceCreds::generate();
    let recorder = Arc::new(Recorder::default());
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::MacrosRun],
        }),
        macros: Some(MacroRegistry::from_toml(CATALOG).expect("the catalogue loads")),
        macro_actions: Some(recorder.clone()),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let phone = vec![device.clone()];
    harness
        .alerts
        .set_connection(GITHUB, true, if listed { &phone } else { &[] })
        .expect("GitHub is switched on");
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);
    (harness, client, recorder)
}

fn open(macro_id: &str) -> request::Body {
    request::Body::OpenInfo(OpenInfoRequest {
        macro_id: macro_id.to_string(),
    })
}

#[tokio::test]
async fn a_device_in_the_list_opens_the_page_on_the_pc_and_gets_the_ack_after_it() {
    let (_harness, mut client, recorder) = pc(true).await;
    let response = client.send_request(1, open("pulls")).await;
    assert!(response.ok, "{response:?}");
    assert!(matches!(response.result, Some(response::Result::Ack(_))));
    assert_eq!(
        recorder.0.lock().unwrap().as_slice(),
        ["https://github.com/pulls".to_string()],
        "the PC's opener got the address it makes itself"
    );
}

#[tokio::test]
async fn a_device_outside_the_list_is_refused_and_nothing_opens() {
    let (_harness, mut client, recorder) = pc(false).await;
    let response = client.send_request(1, open("pulls")).await;
    assert!(!response.ok);
    assert_eq!(response.error.expect("an error").code, "PERMISSION_DENIED");
    assert!(recorder.0.lock().unwrap().is_empty());
}
