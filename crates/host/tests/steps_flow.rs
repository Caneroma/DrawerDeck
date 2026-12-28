//! A button of several steps over the connection: the names a device sees, a run that
//! succeeds, a run refused as not ready (nothing runs), a start past the last step, a stop
//! in the middle of a wait, and the bytes a device gets, which never hold a script's text,
//! a command's folder or a link's address. Nothing real is pressed or set: the actions and
//! the sound are pretended.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::input::InputError;
use deck_host::macros::{MacroActions, MacroRegistry};
use deck_protocol::{
    MacroList, MacroRun, MacroRunState, Modifier, ProtocolError, Response, RunStepState, Scope,
    Stream as WatchStream, WatchRequest, event, request,
};
use prost::Message as _;

const MACROS: &str = r#"
[[macros]]
id = "work"
label = "Work"
kind = "steps"

[[macros.step]]
kind = "wait"
seconds = 1

[[macros.step]]
kind = "volume"
volume = 40

[[macros]]
id = "bad"
label = "Bad"
kind = "steps"

[[macros.step]]
kind = "open"
command = "deck-no-such-program-xyz"

[[macros]]
id = "long"
label = "Long"
kind = "steps"

[[macros.step]]
kind = "wait"
seconds = 60

[[macros.step]]
kind = "wait"
seconds = 1

[[macros]]
id = "secret"
label = "Secret"
kind = "steps"

[[macros.step]]
kind = "script"
interpreter = "sh"
script = "echo SECRETSCRIPT"

[[macros.step]]
kind = "open"
command = "/opt/secret-dir-xyz/tool"

[[macros.step]]
kind = "open"
url = "https://user:pw@private.example/a?token=SECRETTOKEN"
"#;

const SUCCEEDED: i32 = MacroRunState::Succeeded as i32;
const FAILED: i32 = MacroRunState::Failed as i32;
const RUNNING: i32 = MacroRunState::Running as i32;
const DONE: i32 = RunStepState::Done as i32;
const SKIPPED: i32 = RunStepState::Skipped as i32;
const FAILED_STEP: i32 = RunStepState::Failed as i32;

/// Keys are never pressed here: the presses are counted. Keys can be pressed on this PC,
/// so a steps button with keys is ready.
struct CountingActions {
    presses: AtomicUsize,
}

impl MacroActions for CountingActions {
    fn press_chord(&self, _modifiers: &[Modifier], _key: &str) -> Result<(), InputError> {
        self.presses.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn open_url_command(&self, _url: &str) -> (String, Vec<String>) {
        (
            "sh".to_string(),
            vec!["-c".to_string(), "exit 0".to_string()],
        )
    }

    fn keys_ready(&self) -> bool {
        true
    }
}

async fn start() -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(MACROS).expect("valid macros")),
        macro_actions: Some(Arc::new(CountingActions {
            presses: AtomicUsize::new(0),
        })),
        pre_paired: Some(PrePairedDevice {
            name: "Steps Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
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
    let watch = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(watch.ok, "{watch:?}");
    client
}

/// The next list for which `done` holds.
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

fn run_of<'a>(list: &'a MacroList, macro_id: &str) -> Option<&'a MacroRun> {
    list.runs.iter().find(|run| run.macro_id == macro_id)
}

fn error_of(response: &Response) -> ProtocolError {
    assert!(!response.ok, "expected an error: {response:?}");
    response.error.clone().expect("an error")
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

#[tokio::test]
async fn the_names_are_listed_and_a_run_of_every_step_succeeds_over_the_connection() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let list = list_until(&mut client, |list| !list.macros.is_empty()).await;
    let work = list
        .macros
        .iter()
        .find(|m| m.id == "work")
        .expect("the button");
    assert_eq!(work.step_names, ["Wait 1 s", "Volume 40%"]);

    let run = client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "work".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert!(run.ok, "{run:?}");
    let list = list_until(&mut client, |list| {
        run_of(list, "work").is_some_and(|run| run.state == SUCCEEDED)
    })
    .await;
    let run = run_of(&list, "work").expect("the run");
    assert_eq!(
        run.steps.iter().map(|s| s.state).collect::<Vec<_>>(),
        [DONE, DONE]
    );
    assert_eq!(run.steps[1].name, "Volume 40%");
}

#[tokio::test]
async fn a_step_that_cannot_work_is_refused_as_not_ready_and_nothing_runs() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "bad".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    let error = error_of(&response);
    assert_eq!(error.code, "NOT_READY");
    assert_eq!(
        error.message,
        "Not ready: deck-no-such-program-xyz is not on this PC."
    );
    assert!(harness.macros.catalog().runs.is_empty(), "no run was made");
}

#[tokio::test]
async fn a_start_past_the_last_step_is_an_invalid_argument() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "work".into(),
                confirm_acknowledged: false,
                from_step: 9,
                ..Default::default()
            }),
        )
        .await;
    assert_eq!(error_of(&response).code, "INVALID_ARGUMENT");
    assert!(harness.macros.catalog().runs.is_empty());
}

#[tokio::test]
async fn a_stop_in_the_middle_of_a_wait_ends_the_run_and_skips_the_rest() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let run = client
        .send_request(
            2,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "long".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert!(run.ok, "{run:?}");
    list_until(&mut client, |list| {
        run_of(list, "long")
            .is_some_and(|run| run.steps.first().is_some_and(|s| s.state == RUNNING_STEP))
    })
    .await;
    let stop = client
        .send_request(
            3,
            request::Body::StopMacro(deck_protocol::StopMacroRequest {
                macro_id: "long".into(),
            }),
        )
        .await;
    assert!(stop.ok, "{stop:?}");
    let list = list_until(&mut client, |list| {
        run_of(list, "long").is_some_and(|run| run.state != RUNNING)
    })
    .await;
    let run = run_of(&list, "long").expect("the run");
    assert_eq!(run.state, FAILED);
    assert!(run.stopped);
    assert_eq!(
        run.steps.iter().map(|s| s.state).collect::<Vec<_>>(),
        [FAILED_STEP, SKIPPED]
    );
}

const RUNNING_STEP: i32 = RunStepState::Running as i32;

#[tokio::test]
async fn the_bytes_a_device_gets_hold_no_script_no_folder_and_no_full_address() {
    let (harness, creds, device_id) = start().await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let mut seen: Vec<u8> = Vec::new();
    // The button's steps are only listed, never run here: its script is not started.
    let list = list_until(&mut client, |list| {
        list.macros.iter().any(|m| m.id == "secret")
    })
    .await;
    seen.extend(list.encode_to_vec());
    let secret = list
        .macros
        .iter()
        .find(|m| m.id == "secret")
        .expect("the button");
    assert_eq!(
        secret.step_names,
        ["Run a script", "Open tool", "Open private.example"]
    );
    while let Some(event) = client.event_within(Duration::from_millis(300)).await {
        if let Some(event::Body::MacroList(list)) = event.body {
            seen.extend(list.encode_to_vec());
        }
    }
    for forbidden in [
        "SECRETSCRIPT",
        "secret-dir-xyz",
        "SECRETTOKEN",
        "user:pw",
        "token=",
    ] {
        assert!(!contains(&seen, forbidden), "{forbidden} reached a device");
    }
}
