//! Level buttons over the wire: scopes, refusals, the newest value, keys and the
//! states a device watches. The tools are pretended; this PC's sound, brightness
//! and keys are never touched.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::levels::{LevelTools, Stream};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    Control, MacroList, Modifier, ProtocolError, Request, Response, Scope, Stream as WatchStream,
    SwitchState, WatchRequest, envelope, event, request, response,
};

const MACROS: &str = r#"
[[macros]]
id = "vol"
label = "Volume"
kind = "level"

[macros.level]
of = "pc"
how = "wheel"

[[macros]]
id = "light"
label = "Light"
kind = "level"

[macros.level]
of = "light"
how = "slider"

[[macros]]
id = "keys"
label = "Keys"
kind = "level"

[macros.level]
of = "keys"
how = "wheel"
right = ["right"]
left = ["left"]

[[macros]]
id = "echo"
label = "Echo"
command = "echo"
args = ["hello"]
"#;

/// Pretended tools that record what they were asked.
#[derive(Default)]
struct Tools {
    pc: Mutex<Option<f64>>,
    /// How long a read of the PC's level takes: a slow sound tool.
    read_delay: Mutex<Duration>,
    calls: Mutex<Vec<String>>,
    running: AtomicUsize,
    most: AtomicUsize,
}

impl Tools {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn note(&self, call: String) {
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        self.calls.lock().unwrap().push(call);
        self.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl LevelTools for Tools {
    async fn pc(&self) -> Option<f64> {
        let delay = *self.read_delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        *self.pc.lock().unwrap()
    }
    async fn set_pc(&self, value: f64) -> bool {
        self.note(format!("pc {value}"));
        true
    }
    async fn mic(&self) -> Option<f64> {
        None
    }
    async fn set_mic(&self, _value: f64) -> bool {
        false
    }
    async fn light(&self) -> Option<f64> {
        None
    }
    async fn set_light(&self, value: f64) -> bool {
        self.note(format!("light {value}"));
        true
    }
    async fn streams(&self, _command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        Some(Vec::new())
    }
    async fn set_stream(&self, _id: u64, _value: f64) -> bool {
        false
    }
    async fn press(&self, _modifiers: &[Modifier], key: &str) -> bool {
        self.note(format!("press {key}"));
        true
    }
    fn keys_available(&self) -> bool {
        true
    }
}

async fn start(scopes: &[Scope], tools: Arc<Tools>) -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let registry = MacroRegistry::from_toml(MACROS).expect("valid macros");
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        levels: Some(tools),
        pre_paired: Some(PrePairedDevice {
            name: "Level Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: scopes.to_vec(),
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

fn error_code(response: &Response) -> String {
    assert!(!response.ok, "expected an error: {response:?}");
    response
        .error
        .as_ref()
        .map(|e: &ProtocolError| e.code.clone())
        .unwrap_or_default()
}

async fn set_level(client: &mut TestClient, id: u64, macro_id: &str, value: f64) -> Response {
    client
        .send_request(
            id,
            request::Body::SetLevel(deck_protocol::SetLevelRequest {
                macro_id: macro_id.to_string(),
                value,
            }),
        )
        .await
}

async fn macro_list(client: &mut TestClient) -> MacroList {
    loop {
        if let Some(event::Body::MacroList(list)) = client.recv_event().await.body {
            return list;
        }
    }
}

#[tokio::test]
async fn a_level_needs_the_macros_run_scope() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = set_level(&mut client, 1, "vol", 0.5).await;
    assert_eq!(error_code(&response), "PERMISSION_DENIED");
    let turn = client
        .send_request(
            2,
            request::Body::TurnKeys(deck_protocol::TurnKeysRequest {
                macro_id: "keys".to_string(),
                steps: 1,
            }),
        )
        .await;
    assert_eq!(error_code(&turn), "PERMISSION_DENIED");
    let choose = client
        .send_request(
            3,
            request::Body::Choose(deck_protocol::ChooseRequest {
                macro_id: "vol".to_string(),
                choice: 1,
            }),
        )
        .await;
    assert_eq!(error_code(&choose), "PERMISSION_DENIED");
    assert!(tools.calls().is_empty());
}

#[tokio::test]
async fn a_level_is_set_and_acknowledged_and_the_tool_gets_the_value() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = set_level(&mut client, 1, "vol", 0.25).await;
    assert!(response.ok, "{response:?}");
    assert!(matches!(response.result, Some(response::Result::Ack(_))));
    assert_eq!(tools.calls(), ["pc 0.25"]);
}

#[tokio::test]
async fn a_value_that_is_not_a_number_is_refused_and_others_are_clamped() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = set_level(&mut client, 1, "vol", f64::NAN).await;
    assert_eq!(error_code(&response), "INVALID_ARGUMENT");
    let response = set_level(&mut client, 2, "vol", 3.0).await;
    assert!(response.ok);
    assert_eq!(tools.calls(), ["pc 1"]);
}

#[tokio::test]
async fn a_level_request_for_another_kind_or_an_unknown_button_is_refused() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert_eq!(
        error_code(&set_level(&mut client, 1, "echo", 0.5).await),
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        error_code(&set_level(&mut client, 2, "nope", 0.5).await),
        "NOT_FOUND"
    );
    assert!(tools.calls().is_empty());
}

#[tokio::test]
async fn a_burst_of_values_ends_with_the_last_one_and_one_tool_at_a_time() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    for step in 1..=100u64 {
        client
            .send_envelope(&common::envelope(envelope::Body::Request(Request {
                id: step,
                body: Some(request::Body::SetLevel(deck_protocol::SetLevelRequest {
                    macro_id: "light".to_string(),
                    value: step as f64 / 100.0,
                })),
            })))
            .await;
    }
    let mut answered = 0;
    while answered < 100 {
        if let Some(envelope::Body::Response(response)) = client.recv_envelope().await.body {
            assert!(response.ok, "{response:?}");
            answered += 1;
        }
    }
    let calls = tools.calls();
    assert_eq!(
        calls.last().map(String::as_str),
        Some("light 1"),
        "{calls:?}"
    );
    assert_eq!(tools.most.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn keys_are_turned_and_a_button_of_another_kind_is_not() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let turn = |id, macro_id: &str, steps| {
        (
            id,
            request::Body::TurnKeys(deck_protocol::TurnKeysRequest {
                macro_id: macro_id.to_string(),
                steps,
            }),
        )
    };
    let (id, body) = turn(1, "keys", 3);
    assert!(client.send_request(id, body).await.ok);
    let (id, body) = turn(2, "vol", 3);
    assert_eq!(
        error_code(&client.send_request(id, body).await),
        "INVALID_ARGUMENT"
    );
    // The forward presses finish first: a step back sent while they wait cancels one of them.
    tokio::time::sleep(Duration::from_millis(150)).await;
    let (id, body) = turn(3, "keys", -1);
    assert!(client.send_request(id, body).await.ok);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(
        tools.calls(),
        ["press right", "press right", "press right", "press left"]
    );
}

#[tokio::test]
async fn a_level_button_is_not_run_and_choose_is_refused() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let run = client
        .send_request(
            1,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "vol".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert_eq!(error_code(&run), "INVALID_ARGUMENT");
    let choose = client
        .send_request(
            2,
            request::Body::Choose(deck_protocol::ChooseRequest {
                macro_id: "vol".into(),
                choice: 1,
            }),
        )
        .await;
    assert_eq!(error_code(&choose), "INVALID_ARGUMENT");
    assert!(tools.calls().is_empty());
}

#[tokio::test]
async fn the_catalog_says_what_each_control_is_and_the_states_carry_what_can_be_read() {
    let tools = Arc::new(Tools::default());
    *tools.pc.lock().unwrap() = Some(0.45);
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let watch = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(watch.ok);
    let list = macro_list(&mut client).await;
    let control = |id: &str| list.macros.iter().find(|m| m.id == id).expect(id).control;
    assert_eq!(control("vol"), Control::Wheel as i32);
    assert_eq!(control("light"), Control::Slider as i32);
    assert_eq!(control("echo"), Control::Button as i32);
    assert!(list.macros.iter().find(|m| m.id == "keys").unwrap().blind);
    // The levels are read beside the list: the first list may come before them.
    let list = states_of(&mut client, "vol").await;
    let state = |id: &str| list.states.iter().find(|s| s.macro_id == id).cloned();
    assert_eq!(state("vol").and_then(|s| s.value), Some(0.45));
    assert_eq!(state("vol").map(|s| s.state), Some(SwitchState::On as i32));
    // The light cannot be read here: nothing is claimed, and it says so.
    assert_eq!(state("light").and_then(|s| s.value), None);
    assert_eq!(
        state("light").map(|s| s.state),
        Some(SwitchState::Unknown as i32)
    );
    // Keys have no number: a wheel of keys is on.
    assert_eq!(state("keys").map(|s| s.state), Some(SwitchState::On as i32));
}

/// Receives lists until one carries the state of the button `macro_id`.
async fn states_of(client: &mut TestClient, macro_id: &str) -> MacroList {
    loop {
        let list = macro_list(client).await;
        if list.states.iter().any(|s| s.macro_id == macro_id) {
            return list;
        }
    }
}

#[tokio::test]
async fn a_changed_button_is_sent_at_once_even_while_a_slow_sound_read_holds_the_levels() {
    let tools = Arc::new(Tools::default());
    *tools.read_delay.lock().unwrap() = Duration::from_secs(2);
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let watch = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(watch.ok);
    // The first list is there before the slow read has answered.
    let first = tokio::time::timeout(Duration::from_millis(100), macro_list(&mut client))
        .await
        .expect("the first list is not held up by the levels");
    assert_eq!(first.macros.len(), 4);

    // A button changes while the read is still going: its list is there within 100 ms.
    harness
        .macros
        .replace_registry(MacroRegistry::from_toml(MACROS_CHANGED).expect("valid macros"));
    let next = tokio::time::timeout(Duration::from_millis(100), async {
        loop {
            let list = macro_list(&mut client).await;
            if list
                .macros
                .iter()
                .any(|m| m.id == "echo" && m.label == "Echoed")
            {
                return list;
            }
        }
    })
    .await
    .expect("the changed button is sent within 100 ms");
    assert!(next.macros.iter().any(|m| m.id == "echo"));
}

/// The catalog after a button was renamed: the same buttons, one with a new label.
const MACROS_CHANGED: &str = r#"
[[macros]]
id = "vol"
label = "Volume"
kind = "level"

[macros.level]
of = "pc"
how = "wheel"

[[macros]]
id = "light"
label = "Light"
kind = "level"

[macros.level]
of = "light"
how = "slider"

[[macros]]
id = "keys"
label = "Keys"
kind = "level"

[macros.level]
of = "keys"
how = "wheel"
right = ["right"]
left = ["left"]

[[macros]]
id = "echo"
label = "Echoed"
command = "echo"
args = ["hello"]
"#;

fn turn_request(macro_id: &str, steps: i32) -> request::Body {
    request::Body::TurnKeys(deck_protocol::TurnKeysRequest {
        macro_id: macro_id.to_string(),
        steps,
    })
}

fn presses(tools: &Tools) -> usize {
    tools
        .calls()
        .iter()
        .filter(|call| call.starts_with("press"))
        .count()
}

#[tokio::test]
async fn keys_still_waiting_stop_when_the_connection_that_turned_them_ends() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert!(client.send_request(1, turn_request("keys", 20)).await.ok);
    drop(client);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        presses(&tools) <= 2,
        "{} presses after the connection ended",
        presses(&tools)
    );
}

#[tokio::test]
async fn keys_still_waiting_stop_when_their_button_is_deleted() {
    let tools = Arc::new(Tools::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert!(client.send_request(1, turn_request("keys", 20)).await.ok);
    // The keys button is taken out of the file; the wheel is then nothing.
    let without_keys: String = MACROS_CHANGED
        .split("\n[[macros]]")
        .filter(|block| !block.contains("id = \"keys\""))
        .collect::<Vec<_>>()
        .join("\n[[macros]]");
    harness
        .macros
        .replace_registry(MacroRegistry::from_toml(&without_keys).expect("valid macros"));
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        presses(&tools) <= 2,
        "{} presses after the button was deleted",
        presses(&tools)
    );
    let answer = client.send_request(2, turn_request("keys", 1)).await;
    assert_eq!(error_code(&answer), "NOT_FOUND");
}
