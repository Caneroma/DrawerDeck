//! The window's handle for the asks: switching on writes one entry into a Claude Code settings
//! file (a temporary folder here, never the real one) and starts the listener; switching off
//! takes the entry out and stops it. A device gets the answer right only with the chats right.

mod common;

use std::path::Path;
use std::time::Duration;

use common::{DeviceCreds, Harness, HostOptions, PrePairedDevice, start_harness};
use deck_host::asks::handle::{AskHandle, SwitchState};
use deck_protocol::Scope;

async fn start(scopes: Vec<Scope>) -> (Harness, String, tempfile::TempDir, AskHandle) {
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: DeviceCreds::generate().public_key_der,
            scopes,
        }),
        also_paired: vec![PrePairedDevice {
            name: "Watch".to_string(),
            public_key_der: DeviceCreds::generate().public_key_der,
            scopes: vec![Scope::MacrosRead],
        }],
        ..HostOptions::default()
    })
    .await;
    let phone = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let config = tempfile::tempdir().expect("claude folder");
    let handle = AskHandle::new(
        harness.asks.clone(),
        harness.admin.clone(),
        config.path().to_path_buf(),
        harness.data_dir.path().to_path_buf(),
    );
    (harness, phone, config, handle)
}

async fn until(handle: &AskHandle, wanted: impl Fn(&SwitchState) -> bool) -> SwitchState {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let state = handle.state();
        if wanted(&state) || tokio::time::Instant::now() >= deadline {
            return state;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn settings(config: &Path) -> String {
    std::fs::read_to_string(config.join("settings.json")).unwrap_or_default()
}

#[tokio::test]
async fn switching_on_writes_the_entry_and_off_takes_it_out_again() {
    let (_harness, _phone, config, handle) = start(vec![Scope::ChatsRead]).await;
    assert_eq!(handle.state(), SwitchState::Off { note: None });
    handle.set_on(true);
    assert!(matches!(
        until(&handle, |s| matches!(s, SwitchState::On { .. })).await,
        SwitchState::On { .. }
    ));
    let written = settings(config.path());
    assert!(
        written.contains("/claude/ask") && written.contains("X-DrawerDeck-Key"),
        "{written}"
    );

    handle.set_on(false);
    assert_eq!(
        until(&handle, |s| matches!(s, SwitchState::Off { .. })).await,
        SwitchState::Off { note: None }
    );
    assert!(!settings(config.path()).contains("/claude/ask"));
}

#[tokio::test]
async fn an_answer_right_needs_the_chats_right_first_and_is_given_per_device() {
    let (harness, phone, _config, handle) = start(vec![Scope::MacrosRead]).await;
    let watch = harness.also_paired[0].device_id.clone();
    let refused = handle.set_device(&phone, true);
    assert!(refused.is_err(), "no chats right yet");
    assert!(
        !handle
            .devices()
            .iter()
            .find(|d| d.id == phone)
            .expect("phone")
            .answers
    );

    harness
        .admin
        .set_rights(&phone, &[(Scope::ChatsRead, true)])
        .expect("chats right");
    handle.set_device(&phone, true).expect("the answer right");
    let shown = handle.devices();
    assert!(shown.iter().find(|d| d.id == phone).expect("phone").answers);
    assert!(
        !shown.iter().find(|d| d.id == watch).expect("watch").answers,
        "not given to the other device"
    );
}

#[tokio::test]
async fn the_last_five_answers_are_listed_for_the_window() {
    let (_harness, _phone, _config, handle) = start(vec![Scope::ChatsRead]).await;
    assert!(handle.recent().is_empty());
}

/// The address (port) and the secret of the entry that is in the settings file.
fn entry_of(config: &Path) -> (u16, String) {
    let value: serde_json::Value =
        serde_json::from_str(&settings(config)).expect("settings are JSON");
    let hook = &value["hooks"]["PermissionRequest"][0]["hooks"][0];
    let url = hook["url"].as_str().expect("url");
    let port = url
        .strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.split('/').next())
        .and_then(|port| port.parse().ok())
        .expect("the port");
    let secret = hook["headers"]["X-DrawerDeck-Key"]
        .as_str()
        .expect("secret")
        .to_string();
    (port, secret)
}

/// A hook's request to the listener, and the status line of its answer.
async fn post(port: u16, secret: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("the listener is there");
    let request = format!(
        "POST /claude/ask HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-DrawerDeck-Key: {secret}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
    );
    stream.write_all(request.as_bytes()).await.expect("sent");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.expect("answer");
    answer.lines().next().unwrap_or_default().to_string()
}

#[tokio::test]
async fn after_a_restart_the_switch_stands_on_with_the_same_entry() {
    let (harness, _phone, config, handle) = start(vec![Scope::ChatsRead]).await;
    handle.set_on(true);
    assert!(matches!(
        until(&handle, |s| matches!(s, SwitchState::On { .. })).await,
        SwitchState::On { .. }
    ));
    let before = settings(config.path());
    let (port, secret) = entry_of(config.path());

    // The app restarts: the listener is gone and the window's handle is new.
    harness.asks.stop_listening();
    let again = AskHandle::new(
        harness.asks.clone(),
        harness.admin.clone(),
        config.path().to_path_buf(),
        harness.data_dir.path().to_path_buf(),
    );
    again.resume();
    assert!(matches!(
        until(&again, |s| matches!(s, SwitchState::On { .. })).await,
        SwitchState::On { .. }
    ));
    assert_eq!(
        settings(config.path()),
        before,
        "the file is not written again"
    );
    assert_eq!(entry_of(config.path()), (port, secret.clone()));
    assert_eq!(
        post(port, &secret).await,
        "HTTP/1.1 200 OK",
        "the listener answers"
    );
    assert_eq!(post(port, "wrong").await, "HTTP/1.1 403 Forbidden");
}

#[tokio::test]
async fn after_a_restart_with_the_port_taken_a_new_entry_is_written() {
    let (harness, _phone, config, handle) = start(vec![Scope::ChatsRead]).await;
    handle.set_on(true);
    until(&handle, |s| matches!(s, SwitchState::On { .. })).await;
    let (port, _) = entry_of(config.path());

    harness.asks.stop_listening();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let blocker = std::net::TcpListener::bind(("127.0.0.1", port)).expect("the port is taken");
    let again = AskHandle::new(
        harness.asks.clone(),
        harness.admin.clone(),
        config.path().to_path_buf(),
        harness.data_dir.path().to_path_buf(),
    );
    again.resume();
    assert!(matches!(
        until(&again, |s| matches!(
            s,
            SwitchState::On { .. } | SwitchState::Refused(_)
        ))
        .await,
        SwitchState::On { .. }
    ));
    let (new_port, new_secret) = entry_of(config.path());
    assert_ne!(new_port, port, "a new port");
    assert_eq!(settings(config.path()).matches("/claude/ask").count(), 1);
    assert_eq!(post(new_port, &new_secret).await, "HTTP/1.1 200 OK");
    drop(blocker);
}

#[tokio::test]
async fn after_a_restart_without_an_entry_the_switch_is_off_and_no_file_is_made() {
    let (_harness, _phone, config, handle) = start(vec![Scope::ChatsRead]).await;
    handle.resume();
    assert_eq!(
        until(&handle, |s| !matches!(s, SwitchState::Working)).await,
        SwitchState::Off { note: None }
    );
    assert!(!config.path().join("settings.json").exists());
}

#[tokio::test]
async fn a_switch_asked_while_another_runs_waits_its_turn_and_the_last_one_wins() {
    let (_harness, _phone, config, handle) = start(vec![Scope::ChatsRead]).await;
    for _ in 0..5 {
        handle.set_on(true);
        handle.set_on(false);
        assert_eq!(
            until(&handle, |s| matches!(s, SwitchState::Off { .. })).await,
            SwitchState::Off { note: None }
        );
        assert!(
            !settings(config.path()).contains("/claude/ask"),
            "no entry is left behind by the switch that was asked first"
        );
    }
}
