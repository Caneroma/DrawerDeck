//! One of a few over the wire: scopes, refusals, the choice that is set, the
//! outputs that are not there, and the states a watching device gets. The sound
//! server is pretended; this PC's sound is never touched and no sink name is sent.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::levels::outputs::{Availability, Outputs, Port, Sink};
use deck_host::levels::{LevelTools, Stream};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    Control, Macro, MacroList, Modifier, ProtocolError, Response, Scope, Stream as WatchStream,
    SwitchState, WatchRequest, event, request, response,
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
id = "outputs"
label = "Sound"
kind = "few"

[macros.few]
outputs = [
  { name = "sink-secret-card", port = "port-secret-speaker", label = "Speakers", icon = ":speaker-high" },
  { name = "sink-secret-card", port = "port-secret-headphones", label = "Headphones", icon = ":headphones" },
  { name = "sink-secret-other", label = "Other", icon = ":monitor" },
]

[[macros]]
id = "echo"
label = "Echo"
command = "echo"
args = ["hello"]
"#;

fn sink(name: &str, description: &str, ports: Vec<Port>, active: Option<&str>) -> Sink {
    Sink {
        name: name.to_string(),
        description: description.to_string(),
        form_factor: String::new(),
        bus: String::new(),
        icon_name: String::new(),
        ports,
        active_port: active.map(str::to_string),
    }
}

fn port(name: &str, kind: &str, availability: Availability) -> Port {
    Port {
        name: name.to_string(),
        description: kind.to_string(),
        kind: kind.to_string(),
        availability,
    }
}

fn listing() -> Outputs {
    Outputs {
        default: Some("sink-secret-card".to_string()),
        sinks: vec![
            sink(
                "sink-secret-card",
                "Secret Card",
                vec![
                    port("port-secret-speaker", "Speaker", Availability::Unknown),
                    port(
                        "port-secret-headphones",
                        "Headphones",
                        Availability::NotAvailable,
                    ),
                ],
                Some("port-secret-speaker"),
            ),
            sink("sink-secret-other", "Other Card", Vec::new(), None),
        ],
    }
}

/// Pretended sound tools: the outputs are kept here, and every change is recorded.
#[derive(Default)]
struct PretendOutputs {
    listing: Mutex<Option<Outputs>>,
    calls: Mutex<Vec<String>>,
}

impl PretendOutputs {
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn changes(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|call| call.starts_with("default") || call.starts_with("port"))
            .collect()
    }
}

#[async_trait]
impl LevelTools for PretendOutputs {
    async fn pc(&self) -> Option<f64> {
        None
    }
    async fn set_pc(&self, _value: f64) -> bool {
        false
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
    async fn set_light(&self, _value: f64) -> bool {
        false
    }
    async fn streams(&self, _command: &str, _args: &[String]) -> Option<Vec<Stream>> {
        Some(Vec::new())
    }
    async fn set_stream(&self, _id: u64, _value: f64) -> bool {
        false
    }
    async fn press(&self, _modifiers: &[Modifier], _key: &str) -> bool {
        false
    }
    fn keys_available(&self) -> bool {
        false
    }
    async fn outputs(&self) -> Option<Outputs> {
        self.calls.lock().unwrap().push("outputs".to_string());
        self.listing.lock().unwrap().clone()
    }
    async fn set_default_output(&self, name: &str) -> bool {
        self.calls.lock().unwrap().push(format!("default {name}"));
        if let Some(listing) = self.listing.lock().unwrap().as_mut() {
            listing.default = Some(name.to_string());
        }
        true
    }
    async fn set_output_port(&self, name: &str, port: &str) -> bool {
        self.calls
            .lock()
            .unwrap()
            .push(format!("port {name} {port}"));
        true
    }
}

async fn start(scopes: &[Scope], tools: Arc<PretendOutputs>) -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let registry = MacroRegistry::from_toml(MACROS).expect("valid macros");
    let harness = start_harness(HostOptions {
        macros: Some(registry),
        levels: Some(tools),
        pre_paired: Some(PrePairedDevice {
            name: "Few Phone".to_string(),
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

fn error_of(response: &Response) -> ProtocolError {
    assert!(!response.ok, "expected an error: {response:?}");
    response.error.clone().expect("an error")
}

async fn choose(client: &mut TestClient, id: u64, macro_id: &str, choice: u32) -> Response {
    client
        .send_request(
            id,
            request::Body::Choose(deck_protocol::ChooseRequest {
                macro_id: macro_id.to_string(),
                choice,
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

async fn watch_macros(client: &mut TestClient) -> Response {
    client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await
}

#[tokio::test]
async fn a_choice_needs_the_macros_run_scope_and_nothing_is_changed_without_it() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = choose(&mut client, 1, "outputs", 3).await;
    assert_eq!(error_of(&response).code, "PERMISSION_DENIED");
    assert!(tools.changes().is_empty(), "{:?}", tools.calls());
}

#[tokio::test]
async fn a_choice_sets_the_default_output_and_its_port_and_is_acknowledged() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    // Headphones are plugged in for this one.
    tools.listing.lock().unwrap().as_mut().unwrap().sinks[0].ports[1].availability =
        Availability::Available;
    let response = choose(&mut client, 1, "outputs", 2).await;
    assert!(response.ok, "{response:?}");
    assert!(matches!(response.result, Some(response::Result::Ack(_))));
    assert_eq!(
        tools.changes(),
        [
            "default sink-secret-card",
            "port sink-secret-card port-secret-headphones"
        ]
    );
}

#[tokio::test]
async fn an_output_that_is_not_there_is_refused_as_not_connected_and_nothing_is_set() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    // Choice 2 is the headphones, which are not available.
    let response = choose(&mut client, 1, "outputs", 2).await;
    let error = error_of(&response);
    assert_eq!(error.code, "NOT_THERE");
    assert_eq!(error.message, "Not connected");
    assert!(tools.changes().is_empty(), "{:?}", tools.calls());
}

#[tokio::test]
async fn a_choice_for_another_kind_an_unknown_button_or_an_output_that_does_not_exist_is_refused() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert_eq!(
        error_of(&choose(&mut client, 1, "vol", 1).await).code,
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        error_of(&choose(&mut client, 2, "echo", 1).await).code,
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        error_of(&choose(&mut client, 3, "nope", 1).await).code,
        "NOT_FOUND"
    );
    assert_eq!(
        error_of(&choose(&mut client, 4, "outputs", 0).await).code,
        "INVALID_ARGUMENT"
    );
    assert_eq!(
        error_of(&choose(&mut client, 5, "outputs", 4).await).code,
        "INVALID_ARGUMENT"
    );
    assert!(tools.changes().is_empty(), "{:?}", tools.calls());
}

#[tokio::test]
async fn a_one_of_a_few_is_not_run_and_a_run_says_it_is_chosen() {
    let tools = Arc::new(PretendOutputs::default());
    let (harness, creds, device_id) = start(&[Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    let response = client
        .send_request(
            1,
            request::Body::RunMacro(deck_protocol::RunMacroRequest {
                macro_id: "outputs".into(),
                confirm_acknowledged: false,
                from_step: 0,
                ..Default::default()
            }),
        )
        .await;
    assert_eq!(error_of(&response).code, "INVALID_ARGUMENT");
    assert!(tools.changes().is_empty());
}

#[tokio::test]
async fn the_catalog_gives_the_labels_and_pictures_and_the_states_say_which_is_chosen_and_which_is_not_there()
 {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert!(watch_macros(&mut client).await.ok);
    let list = loop {
        let list = macro_list(&mut client).await;
        if list.states.iter().any(|state| state.macro_id == "outputs") {
            break list;
        }
    };
    let button: &Macro = list
        .macros
        .iter()
        .find(|m| m.id == "outputs")
        .expect("the button");
    assert_eq!(button.control, Control::OneOfAFew as i32);
    let choices: Vec<(u32, &str, &str)> = button
        .choices
        .iter()
        .map(|choice| (choice.id, choice.label.as_str(), choice.icon.as_str()))
        .collect();
    assert_eq!(
        choices,
        [
            (1, "Speakers", ":speaker-high"),
            (2, "Headphones", ":headphones"),
            (3, "Other", ":monitor"),
        ]
    );
    let state = list
        .states
        .iter()
        .find(|s| s.macro_id == "outputs")
        .unwrap();
    assert_eq!(state.state, SwitchState::On as i32);
    assert_eq!(state.chosen, Some(1));
    assert_eq!(state.gone, [2]);
    // No name of a sink or a port reaches the device.
    let sent = format!("{list:?}");
    assert!(!sent.contains("sink-secret"), "{sent}");
    assert!(!sent.contains("port-secret"), "{sent}");
    assert!(!sent.contains("Secret Card"), "{sent}");
}

#[tokio::test]
async fn a_choice_made_elsewhere_shows_on_the_watching_device() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) = start(&[Scope::MacrosRead], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert!(watch_macros(&mut client).await.ok);
    tools.listing.lock().unwrap().as_mut().unwrap().default = Some("sink-secret-other".into());
    // The sound server's outputs are read at most every two seconds, and the readings are
    // pushed a second later: the change is pushed within three seconds, so it is read then.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let shown = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let list = macro_list(&mut client).await;
            let state = list
                .states
                .iter()
                .find(|s| s.macro_id == "outputs")
                .cloned();
            if let Some(state) = state.filter(|state| state.chosen == Some(3)) {
                return state;
            }
        }
    })
    .await
    .expect("the change elsewhere is shown");
    assert_eq!(shown.chosen, Some(3));
}

#[tokio::test]
async fn a_watching_device_gets_the_outputs_back_without_a_restart() {
    let tools = Arc::new(PretendOutputs {
        listing: Mutex::new(Some(listing())),
        ..PretendOutputs::default()
    });
    let (harness, creds, device_id) =
        start(&[Scope::MacrosRead, Scope::MacrosRun], tools.clone()).await;
    let mut client = connect(&harness, &creds, &device_id).await;
    assert!(watch_macros(&mut client).await.ok);
    let gone_now = |states: &[deck_protocol::MacroState]| {
        states
            .iter()
            .find(|s| s.macro_id == "outputs")
            .map(|s| s.gone.clone())
    };
    tools
        .listing
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .sinks
        .remove(1);
    // The sound server's outputs are read at most every two seconds, and the readings are
    // pushed a second later: the change is pushed within three seconds, so it is read then.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let without = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let list = macro_list(&mut client).await;
            if let Some(gone) = gone_now(&list.states).filter(|gone| gone.contains(&3)) {
                return gone;
            }
        }
    })
    .await
    .expect("the output that went is shown as gone");
    assert_eq!(without, [2, 3]);

    tools
        .listing
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .sinks
        .push(sink("sink-secret-other", "Other Card", Vec::new(), None));
    // The sound server's outputs are read at most every two seconds, and the readings are
    // pushed a second later: the change is pushed within three seconds, so it is read then.
    tokio::time::sleep(Duration::from_secs(3)).await;
    let back = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let list = macro_list(&mut client).await;
            if let Some(gone) = gone_now(&list.states).filter(|gone| !gone.contains(&3)) {
                return gone;
            }
        }
    })
    .await
    .expect("the output that came back is shown as there");
    assert_eq!(back, [2]);
    let response = choose(&mut client, 2, "outputs", 3).await;
    assert!(response.ok, "{response:?}");
}
