//! Buttons for other programs over the wire, one rule each: the scope, the connection, the
//! question the person saw, the rows, the values a device watches, the scenes and the level.
//! The program is pretended (`PretendApp`); nothing real is read or run.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::apps::pretend::PretendApp;
use deck_host::apps::{AppLinks, AppName};
use deck_host::macros::MacroRegistry;
use deck_protocol::{
    ChooseRequest, Control, InfoRow, MacroList, ProtocolError, Response, RowCan, RunMacroRequest,
    RunRowRequest, Scope, SetLevelRequest, Stream as WatchStream, SwitchState, WatchRequest, event,
    request, response,
};

const MACROS: &str = r#"
[[macros]]
id = "record"
label = "Record"
kind = "app"
app = "obs"
does = "record"
group = "Stream"

[[macros]]
id = "live"
label = "Live"
kind = "app"
app = "obs"
does = "live"
group = "Stream"

[[macros]]
id = "scenes"
label = "Scenes"
kind = "app"
app = "obs"
does = "scenes"
targets = ["Game", "Break"]
group = "Stream"

[[macros]]
id = "mic"
label = "Mic"
kind = "app"
app = "obs"
does = "sound"
target = "Mic in OBS"
group = "Stream"
"#;

struct Fixture {
    harness: Harness,
    obs: Arc<PretendApp>,
    runner: DeviceCreds,
    runner_id: String,
    looker: DeviceCreds,
    looker_id: String,
}

async fn fixture() -> Fixture {
    let runner = DeviceCreds::generate();
    let looker = DeviceCreds::generate();
    let obs = Arc::new(PretendApp::new(AppName::Obs));
    let mut apps = AppLinks::default();
    apps.register(AppName::Obs, obs.clone());
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(MACROS).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Run Phone".to_string(),
            public_key_der: runner.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
        }),
        also_paired: vec![PrePairedDevice {
            name: "Look Phone".to_string(),
            public_key_der: looker.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }],
        apps,
        ..HostOptions::default()
    })
    .await;
    let runner_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired")
        .device_id
        .clone();
    let looker_id = harness.also_paired[0].device_id.clone();
    Fixture {
        harness,
        obs,
        runner,
        runner_id,
        looker,
        looker_id,
    }
}

impl Fixture {
    async fn runner(&self) -> TestClient {
        connect(&self.harness, &self.runner, &self.runner_id).await
    }

    async fn looker(&self) -> TestClient {
        connect(&self.harness, &self.looker, &self.looker_id).await
    }

    fn obs_on(&self, on: bool) {
        self.harness
            .alerts
            .set_connection("obs", on, &[])
            .expect("OBS switched");
    }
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

fn expect_ack(response: &Response) {
    assert!(response.ok, "expected Ack, got {:?}", response.error);
    assert!(matches!(response.result, Some(response::Result::Ack(_))));
}

async fn run(
    client: &mut TestClient,
    id: u64,
    macro_id: &str,
    confirm: bool,
    asked: &str,
) -> Response {
    let body = request::Body::RunMacro(RunMacroRequest {
        macro_id: macro_id.into(),
        confirm_acknowledged: confirm,
        asked: asked.into(),
        ..Default::default()
    });
    client.send_request(id, body).await
}

async fn run_row(
    client: &mut TestClient,
    id: u64,
    row: &str,
    confirm: bool,
    asked: &str,
    can: RowCan,
) -> Response {
    let body = request::Body::RunRow(RunRowRequest {
        macro_id: "record".into(),
        row_id: row.into(),
        confirm_acknowledged: confirm,
        asked: asked.into(),
        can: can as i32,
    });
    client.send_request(id, body).await
}

fn listed(id: &str, can: RowCan, ask: &str) -> InfoRow {
    InfoRow {
        id: id.into(),
        title: "Scene".into(),
        can: can as i32,
        ask: ask.into(),
        ..Default::default()
    }
}

async fn watch_macros(client: &mut TestClient) {
    let response = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: WatchStream::Macros as i32,
            }),
        )
        .await;
    assert!(response.ok, "{response:?}");
}

/// The first list (of the events the device gets) that the test wants.
async fn until_list(client: &mut TestClient, wanted: impl Fn(&MacroList) -> bool) -> MacroList {
    tokio::time::timeout(Duration::from_secs(10), async {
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
    .expect("the wanted list")
}

fn info_of<'a>(list: &'a MacroList, id: &str) -> Option<&'a deck_protocol::InfoValue> {
    list.states
        .iter()
        .find(|state| state.macro_id == id)
        .and_then(|state| state.info.as_ref())
}

#[tokio::test]
async fn a_device_without_the_run_right_is_refused() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    let mut looker = fixture.looker().await;
    let refused = run(&mut looker, 1, "record", false, "").await;
    assert_eq!(error_of(&refused).code, "PERMISSION_DENIED");
    assert!(fixture.obs.runs().is_empty());
}

#[tokio::test]
async fn a_tap_is_refused_while_the_connection_is_off_and_runs_when_it_is_on() {
    let fixture = fixture().await;
    let mut runner = fixture.runner().await;
    let off = run(&mut runner, 1, "record", false, "").await;
    assert_eq!(error_of(&off).message, "Off on the PC.");
    assert!(fixture.obs.runs().is_empty());
    fixture.obs_on(true);
    expect_ack(&run(&mut runner, 2, "record", false, "").await);
    assert_eq!(fixture.obs.runs().len(), 1);
}

#[tokio::test]
async fn a_closed_program_is_said_so_in_one_sentence_and_the_first_tile_of_the_deck_opens_it() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    fixture.obs.set_closed(true);
    let mut runner = fixture.runner().await;
    let other = run(&mut runner, 1, "live", false, "").await;
    assert_eq!(error_of(&other).message, "OBS is closed");
    expect_ack(&run(&mut runner, 2, "record", false, "").await);
    assert_eq!(fixture.obs.runs(), vec!["open".to_string()]);
}

#[tokio::test]
async fn a_question_must_be_the_one_the_person_saw_and_confirmed() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    fixture.obs.set_reading("", "", "Go live now?", vec![]);
    let mut runner = fixture.runner().await;
    assert_eq!(
        error_of(&run(&mut runner, 1, "record", false, "").await).code,
        "CONFIRM_REQUIRED"
    );
    assert_eq!(
        error_of(&run(&mut runner, 2, "record", true, "").await).code,
        "CONFIRM_REQUIRED"
    );
    expect_ack(&run(&mut runner, 3, "record", true, "Go live now?").await);
    assert_eq!(fixture.obs.runs().len(), 1);
}

#[tokio::test]
async fn a_question_that_changed_meanwhile_is_refused_and_asks_to_look_again() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    fixture.obs.set_reading("", "", "Stop the stream?", vec![]);
    let mut runner = fixture.runner().await;
    // The person saw "Go live now?", which is not the question now.
    let changed = run(&mut runner, 1, "record", true, "Go live now?").await;
    assert_eq!(
        error_of(&changed).message,
        "It changed meanwhile. Look again."
    );
    // A question that is gone is refused too when it was answered.
    fixture.obs.set_reading("", "", "", vec![]);
    let gone = run(&mut runner, 2, "record", false, "Stop the stream?").await;
    assert_eq!(error_of(&gone).message, "It changed meanwhile. Look again.");
    assert!(fixture.obs.runs().is_empty());
}

#[tokio::test]
async fn a_row_needs_only_its_own_question_and_a_gone_or_changed_row_is_refused() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    fixture.obs.set_reading(
        "1",
        "",
        "Go live now?",
        vec![
            listed("row-1", RowCan::Stop, "Stop it now?"),
            listed("row-2", RowCan::Start, ""),
        ],
    );
    let mut runner = fixture.runner().await;
    // The tile's question does not stop a row without its own question.
    expect_ack(&run_row(&mut runner, 1, "row-2", false, "", RowCan::Start).await);
    assert_eq!(
        error_of(&run_row(&mut runner, 2, "row-1", false, "", RowCan::Stop).await).code,
        "CONFIRM_REQUIRED"
    );
    expect_ack(&run_row(&mut runner, 3, "row-1", true, "Stop it now?", RowCan::Stop).await);
    assert_eq!(
        error_of(&run_row(&mut runner, 4, "row-3", false, "", RowCan::Start).await).code,
        "INVALID_ARGUMENT"
    );
    let changed = run_row(&mut runner, 5, "row-2", false, "", RowCan::Stop).await;
    assert_eq!(
        error_of(&changed).message,
        "It changed meanwhile. Look again."
    );
    assert_eq!(fixture.obs.runs().len(), 2);
}

#[tokio::test]
async fn a_watching_device_gets_the_value_and_then_the_changed_one() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    let mut runner = fixture.runner().await;
    watch_macros(&mut runner).await;
    let first = until_list(&mut runner, |list| {
        info_of(list, "record").is_some_and(|info| info.value == "Off")
    })
    .await;
    assert_eq!(info_of(&first, "record").expect("a value").value, "Off");
    expect_ack(&run(&mut runner, 2, "record", false, "").await);
    until_list(&mut runner, |list| {
        info_of(list, "record").is_some_and(|info| info.value == "Recording")
    })
    .await;
}

#[tokio::test]
async fn a_connection_that_is_off_shows_off_on_the_pc_dimmed() {
    let fixture = fixture().await;
    let mut runner = fixture.runner().await;
    watch_macros(&mut runner).await;
    let list = until_list(&mut runner, |list| info_of(list, "record").is_some()).await;
    let info = info_of(&list, "record").expect("a value");
    assert_eq!(info.value, "Off on the PC");
    assert!(info.dimmed);
}

#[tokio::test]
async fn scenes_are_chosen_by_their_number_and_a_closed_program_dims_them() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    let mut runner = fixture.runner().await;
    watch_macros(&mut runner).await;
    let choose = request::Body::Choose(ChooseRequest {
        macro_id: "scenes".into(),
        choice: 2,
    });
    expect_ack(&runner.send_request(2, choose).await);
    assert_eq!(fixture.obs.runs(), vec!["Break".to_string()]);
    let list = until_list(&mut runner, |list| {
        list.states.iter().any(|state| {
            state.macro_id == "scenes"
                && state.chosen == Some(2)
                && state.state == SwitchState::On as i32
        })
    })
    .await;
    assert!(list.states.len() >= 4);
    let record = list.states.iter().find(|state| state.macro_id == "record");
    assert!(record.is_some_and(|state| state.state == SwitchState::Unknown as i32));
    let bad = request::Body::Choose(ChooseRequest {
        macro_id: "scenes".into(),
        choice: 9,
    });
    assert_eq!(
        error_of(&runner.send_request(3, bad).await).code,
        "INVALID_ARGUMENT"
    );
    fixture.obs.set_closed(true);
    let dimmed = until_list(&mut runner, |list| {
        info_of(list, "scenes").is_some_and(|info| info.dimmed)
    })
    .await;
    assert!(info_of(&dimmed, "scenes").is_some_and(|info| info.dimmed));
}

#[tokio::test]
async fn the_sound_wheel_sets_the_level_and_shows_it() {
    let fixture = fixture().await;
    fixture.obs_on(true);
    let mut runner = fixture.runner().await;
    watch_macros(&mut runner).await;
    let set = request::Body::SetLevel(SetLevelRequest {
        macro_id: "mic".into(),
        value: 0.25,
    });
    expect_ack(&runner.send_request(2, set).await);
    until_list(&mut runner, |list| {
        list.states.iter().any(|state| {
            state.macro_id == "mic"
                && state.value == Some(0.25)
                && state.state == SwitchState::On as i32
        })
    })
    .await;
    // A scene is not a level.
    let wrong = request::Body::SetLevel(SetLevelRequest {
        macro_id: "scenes".into(),
        value: 0.5,
    });
    assert_eq!(
        error_of(&runner.send_request(3, wrong).await).code,
        "INVALID_ARGUMENT"
    );
}

const NOT_ALLOWED_MACROS: &str = r#"
[[macros]]
id = "record"
label = "Record"
kind = "app"
app = "obs"
does = "record"
allowed = false

[[macros]]
id = "scenes"
label = "Scenes"
kind = "app"
app = "obs"
does = "scenes"
targets = ["Game", "Break"]
allowed = false

[[macros]]
id = "mic"
label = "Mic"
kind = "app"
app = "obs"
does = "sound"
target = "Mic in OBS"
allowed = false
"#;

#[tokio::test]
async fn a_button_not_allowed_yet_is_neither_read_nor_watched_and_no_press_reaches_the_program() {
    let runner = DeviceCreds::generate();
    let obs = Arc::new(PretendApp::new(AppName::Obs));
    let mut apps = AppLinks::default();
    apps.register(AppName::Obs, obs.clone());
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(NOT_ALLOWED_MACROS).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Run Phone".to_string(),
            public_key_der: runner.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
        }),
        apps,
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired")
        .device_id
        .clone();
    harness
        .alerts
        .set_connection("obs", true, &[])
        .expect("OBS switched");
    let mut client = connect(&harness, &runner, &device_id).await;
    watch_macros(&mut client).await;
    let list = until_list(&mut client, |list| !list.macros.is_empty()).await;
    assert!(info_of(&list, "record").is_none());
    assert_eq!(obs.watchers(), 0);

    let refused = run(&mut client, 2, "record", false, "").await;
    assert_eq!(error_of(&refused).code, "NOT_ALLOWED");
    let row = client
        .send_request(
            3,
            request::Body::RunRow(RunRowRequest {
                macro_id: "scenes".into(),
                row_id: "Game".into(),
                confirm_acknowledged: false,
                asked: String::new(),
                can: RowCan::Start as i32,
            }),
        )
        .await;
    assert_eq!(error_of(&row).code, "NOT_ALLOWED");
    let choice = client
        .send_request(
            4,
            request::Body::Choose(ChooseRequest {
                macro_id: "scenes".into(),
                choice: 1,
            }),
        )
        .await;
    assert_eq!(error_of(&choice).code, "NOT_ALLOWED");
    let level = client
        .send_request(
            5,
            request::Body::SetLevel(SetLevelRequest {
                macro_id: "mic".into(),
                value: 0.5,
            }),
        )
        .await;
    assert_eq!(error_of(&level).code, "NOT_ALLOWED");
    assert!(obs.runs().is_empty());
}

const VOICE_MACROS: &str = r#"
[[macros]]
id = "voice"
label = "Voice"
kind = "app"
app = "discord"
does = "voice"
group = "Voice"
"#;

#[tokio::test]
async fn the_voice_button_is_the_voice_tile_and_a_device_not_listed_gets_no_voice() {
    let runner = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        macros: Some(MacroRegistry::from_toml(VOICE_MACROS).expect("valid macros")),
        pre_paired: Some(PrePairedDevice {
            name: "Run Phone".to_string(),
            public_key_der: runner.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead, Scope::MacrosRun],
        }),
        ..HostOptions::default()
    })
    .await;
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired")
        .device_id
        .clone();
    let mut client = connect(&harness, &runner, &device_id).await;
    watch_macros(&mut client).await;
    let list = until_list(&mut client, |list| !list.macros.is_empty()).await;
    let voice = list
        .macros
        .iter()
        .find(|m| m.id == "voice")
        .expect("the voice button");
    assert_eq!(voice.control, Control::Voice as i32);
    let watch = WatchRequest {
        stream: WatchStream::Voice as i32,
    };
    expect_ack(&client.send_request(2, request::Body::Watch(watch)).await);
    let state = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let event = client.event_within(Duration::from_millis(100)).await;
            if let Some(event::Body::Voice(voice)) = event.and_then(|event| event.body) {
                return voice;
            }
        }
    })
    .await
    .expect("a voice state");
    assert_eq!(
        (state.state, state.channel.is_empty(), state.people.len()),
        (0, true, 0)
    );
}
