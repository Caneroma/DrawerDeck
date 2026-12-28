//! Tests of the OBS link against a pretended OBS on a loopback port, written from the
//! official description. No real OBS is used, and no name or password of a real setup.

use std::net::Ipv4Addr;
use std::num::NonZeroU16;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use deck_protocol::{InfoTone, InfoValue};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use super::*;
use crate::apps::{AppLink, AppName, AppSpec, Does};
use crate::connections::store::ConnectionsStore;

const CHALLENGE: &str = "Zm9vYmFy";
const SALT: &str = "c2FsdA==";
const AUTH_FAILED_CODE: u16 = 4009;

/// What the pretended OBS has been asked, and how many connections it has taken.
#[derive(Clone, Default)]
struct Seen {
    requests: Arc<Mutex<Vec<(String, Value)>>>,
    accepted: Arc<Mutex<usize>>,
}

impl Seen {
    fn asked(&self, kind: &str) -> Vec<Value> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|(asked, _)| asked == kind)
            .map(|(_, data)| data.clone())
            .collect()
    }

    fn connections(&self) -> usize {
        *self.accepted.lock().unwrap()
    }
}

/// The pretended OBS: its password (if any), and the events a test pushes to it.
struct Fake {
    port: u16,
    seen: Seen,
    push: mpsc::UnboundedSender<(&'static str, Value)>,
}

impl Fake {
    async fn start(password: Option<&'static str>) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Seen::default();
        let (push, events) = mpsc::unbounded_channel();
        tokio::spawn(serve(listener, password, seen.clone(), events));
        Self { port, seen, push }
    }

    fn event(&self, kind: &'static str, data: Value) {
        self.push.send((kind, data)).unwrap();
    }
}

/// The authentication string, worked out here from the description's formula.
fn expected_auth(password: &str) -> String {
    let secret = STANDARD.encode(Sha256::digest(format!("{password}{SALT}")));
    STANDARD.encode(Sha256::digest(format!("{secret}{CHALLENGE}")))
}

/// What the pretended OBS answers to each request the link makes.
fn answer_for(kind: &str) -> Value {
    match kind {
        "GetRecordStatus" => {
            json!({"outputActive": false, "outputPaused": false, "outputDuration": 0})
        }
        "GetStreamStatus" => json!({"outputActive": false, "outputDuration": 0}),
        "GetReplayBufferStatus" => json!({"outputActive": false}),
        "GetCurrentProgramScene" => json!({"sceneName": "Game"}),
        "GetSceneList" => json!({"scenes": [{"sceneName": "Game"}, {"sceneName": "Break"}]}),
        "GetSceneItemList" => json!({"sceneItems": [
            {"sceneItemId": 7, "sourceName": "Camera", "sceneItemEnabled": true}
        ]}),
        "GetInputList" => json!({"inputs": [{"inputName": "Mic in OBS"}]}),
        "GetInputVolume" => json!({"inputVolumeMul": 0.5, "inputVolumeDb": -6.0}),
        "GetInputMute" => json!({"inputMuted": false}),
        _ => json!({}),
    }
}

async fn serve(
    listener: TcpListener,
    password: Option<&'static str>,
    seen: Seen,
    mut events: mpsc::UnboundedReceiver<(&'static str, Value)>,
) {
    while let Ok((tcp, _)) = listener.accept().await {
        *seen.accepted.lock().unwrap() += 1;
        let Ok(mut ws) = accept_async(tcp).await else {
            continue;
        };
        let mut hello = json!({"obsWebSocketVersion": "5.5.2", "rpcVersion": 1});
        if password.is_some() {
            hello["authentication"] = json!({"challenge": CHALLENGE, "salt": SALT});
        }
        if ws
            .send(Message::text(json!({"op": 0, "d": hello}).to_string()))
            .await
            .is_err()
        {
            continue;
        }
        let Some(Ok(Message::Text(identify))) = ws.next().await else {
            continue;
        };
        let identify: Value = serde_json::from_str(identify.as_str()).unwrap();
        let sent = identify["d"]["authentication"].as_str().map(str::to_string);
        if password.map(expected_auth) != sent {
            let frame = CloseFrame {
                code: CloseCode::from(AUTH_FAILED_CODE),
                reason: "".into(),
            };
            let _ = ws.close(Some(frame)).await;
            continue;
        }
        let identified = json!({"op": 2, "d": {"negotiatedRpcVersion": 1}});
        if ws
            .send(Message::text(identified.to_string()))
            .await
            .is_err()
        {
            continue;
        }
        loop {
            tokio::select! {
                incoming = ws.next() => {
                    let Some(Ok(Message::Text(text))) = incoming else { break };
                    let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                    if frame["op"] != 6 {
                        continue;
                    }
                    let kind = frame["d"]["requestType"].as_str().unwrap_or_default().to_string();
                    let id = frame["d"]["requestId"].clone();
                    seen.requests
                        .lock()
                        .unwrap()
                        .push((kind.clone(), frame["d"]["requestData"].clone()));
                    let answer = json!({"op": 7, "d": {
                        "requestType": kind, "requestId": id,
                        "requestStatus": {"result": true, "code": 100},
                        "responseData": answer_for(frame["d"]["requestType"].as_str().unwrap_or_default()),
                    }});
                    if ws.send(Message::text(answer.to_string())).await.is_err() {
                        break;
                    }
                }
                Some((kind, data)) = events.recv() => {
                    let event = json!({"op": 5, "d": {"eventType": kind, "eventIntent": 1, "eventData": data}});
                    if ws.send(Message::text(event.to_string())).await.is_err() {
                        break;
                    }
                }
            }
        }
    }
}

/// A free loopback port: bound, then let go, so nothing listens on it.
async fn a_port_nothing_listens_on() -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    listener.local_addr().unwrap().port()
}

fn store(dir: &Path, port: u16, on: bool) -> Arc<ConnectionsStore> {
    let store = ConnectionsStore::load(Some(dir.join("connections.toml")));
    store
        .update(|connections| {
            let connection = connections.get_mut(AppName::Obs.connection());
            connection.on = on;
            connection.port = Some(port);
        })
        .unwrap();
    Arc::new(store)
}

fn link(dir: &Path, store: Arc<ConnectionsStore>, opener: Option<(&str, Vec<String>)>) -> ObsLink {
    let found = opener.map(|(command, args)| (command.to_string(), args));
    ObsLink::with_opener(store, dir.to_path_buf(), Arc::new(move || found.clone()))
}

fn spec(does: Does, target: &str) -> AppSpec {
    AppSpec::new(AppName::Obs, does, target).unwrap()
}

/// Waits until `done` holds (at most 5 s).
async fn wait_until(what: &str, done: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < until, "{what} did not happen");
        sleep(Duration::from_millis(20)).await;
    }
}

/// Waits until the connection is up and its first reads have landed (the program scene is known).
async fn wait_connected(link: &ObsLink) {
    wait_state(link, ObsState::Connected).await;
    wait_until("the first reads", || link.shared.lock().scene.is_some()).await;
}

async fn wait_state(link: &ObsLink, want: ObsState) {
    let until = Instant::now() + Duration::from_secs(5);
    while link.state() != want {
        assert!(
            Instant::now() < until,
            "state is {:?}, not {want:?}",
            link.state()
        );
        sleep(Duration::from_millis(20)).await;
    }
}

/// Waits until a tile shows what `done` accepts, and returns it.
async fn wait_value(
    link: &ObsLink,
    spec: &AppSpec,
    done: impl Fn(&InfoValue) -> bool,
) -> InfoValue {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let value = link.value(spec);
        if done(&value) {
            return value;
        }
        assert!(Instant::now() < until, "the tile shows {value:?}");
        sleep(Duration::from_millis(20)).await;
    }
}

#[test]
fn the_auth_string_is_the_documented_formula() {
    assert_eq!(
        wire::auth("pw", SALT, CHALLENGE),
        "mGg2gX4su0LKZbhrC/2R30DCosVCb8Wlg7ERVtO7+K0="
    );
}

#[test]
fn the_retry_waits_5_10_then_30_seconds() {
    let waits: Vec<u64> = (1..=5)
        .map(|attempt| session::retry_after(attempt).as_secs())
        .collect();
    assert_eq!(waits, [5, 10, 30, 30, 30]);
}

#[test]
fn the_events_move_what_the_link_knows() {
    let mut held = Held::default();
    let at = 1_000;
    assert!(wire::apply_event(
        &mut held,
        "RecordStateChanged",
        &json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED"}),
        at
    ));
    assert_eq!(
        held.record,
        Output {
            active: true,
            paused: false,
            started_ms: Some(at)
        }
    );
    wire::apply_event(
        &mut held,
        "RecordStateChanged",
        &json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_PAUSED"}),
        5_000,
    );
    assert_eq!(
        held.record,
        Output {
            active: true,
            paused: true,
            started_ms: Some(at)
        }
    );
    wire::apply_event(
        &mut held,
        "RecordStateChanged",
        &json!({"outputActive": false, "outputState": "OBS_WEBSOCKET_OUTPUT_STOPPED"}),
        6_000,
    );
    assert_eq!(held.record, Output::default());

    wire::apply_event(
        &mut held,
        "CurrentProgramSceneChanged",
        &json!({"sceneName": "Break"}),
        at,
    );
    assert_eq!(held.scene.as_deref(), Some("Break"));

    held.items.insert(
        "Game".into(),
        vec![Item {
            id: 7,
            source: "Camera".into(),
            enabled: true,
        }],
    );
    assert!(wire::apply_event(
        &mut held,
        "SceneItemEnableStateChanged",
        &json!({"sceneName": "Game", "sceneItemId": 7, "sceneItemEnabled": false}),
        at
    ));
    assert!(!held.items["Game"][0].enabled);
    assert!(!wire::apply_event(
        &mut held,
        "SceneItemEnableStateChanged",
        &json!({"sceneName": "Game", "sceneItemId": 9, "sceneItemEnabled": true}),
        at
    ));

    // A mute before the level is read is not kept: the read brings both.
    assert!(!wire::apply_event(
        &mut held,
        "InputMuteStateChanged",
        &json!({"inputName": "Mic", "inputMuted": true}),
        at
    ));
    wire::apply_event(
        &mut held,
        "InputVolumeChanged",
        &json!({"inputName": "Mic", "inputVolumeMul": 0.25}),
        at,
    );
    wire::apply_event(
        &mut held,
        "InputMuteStateChanged",
        &json!({"inputName": "Mic", "inputMuted": true}),
        at,
    );
    assert_eq!(
        held.inputs["Mic"],
        Level {
            mul: 0.25,
            muted: true
        }
    );
}

#[tokio::test]
async fn a_connection_without_password_is_connected_and_read() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    assert_eq!(fake.seen.asked("GetRecordStatus").len(), 1);
    assert_eq!(fake.seen.asked("GetCurrentProgramScene").len(), 1);
}

#[tokio::test]
async fn a_missing_password_stops_at_the_wrong_password_and_a_stored_one_connects() {
    let fake = Fake::start(Some("pw")).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_state(&link, ObsState::WrongPassword).await;
    sleep(Duration::from_millis(300)).await;
    assert_eq!(
        fake.seen.connections(),
        1,
        "no try again until the password changes"
    );

    link.set_password("pw").unwrap();
    wait_connected(&link).await;
}

#[tokio::test]
async fn a_wrong_password_is_not_tried_again() {
    let fake = Fake::start(Some("pw")).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    link.set_password("not-it").unwrap();
    let _watching = link.watch();
    wait_state(&link, ObsState::WrongPassword).await;
    sleep(Duration::from_millis(300)).await;
    assert_eq!(fake.seen.connections(), 1);
    let tile = link.value(&spec(Does::Record, ""));
    assert!(
        tile.dimmed && tile.line.is_empty(),
        "the window alone says the password is wrong"
    );
    assert_eq!(
        link.targets(Does::Scenes).await.unwrap_err(),
        Problem(WRONG_PASSWORD)
    );
}

#[tokio::test]
async fn nothing_listening_is_closed_and_the_opener_offers_to_open_obs() {
    let port = a_port_nothing_listens_on().await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), port, true), None);
    let _watching = link.watch();
    wait_state(&link, ObsState::Closed).await;

    let mut opener = spec(Does::Record, "");
    opener.opener = true;
    let tile = link.value(&opener);
    assert_eq!(
        (tile.value.as_str(), tile.label.as_str(), tile.opens),
        ("OBS is closed", "Open OBS", true)
    );
    let other = link.value(&spec(Does::Record, ""));
    assert!(other.dimmed);
    assert_eq!(link.run(&spec(Does::Record, ""), None).await, Err(CLOSED));
}

#[tokio::test]
async fn the_opener_says_when_obs_is_not_on_this_pc() {
    let port = a_port_nothing_listens_on().await;
    let dir = tempfile::tempdir().unwrap();
    let mut opener = spec(Does::Record, "");
    opener.opener = true;

    let none = link(dir.path(), store(dir.path(), port, true), None);
    let _watching = none.watch();
    wait_state(&none, ObsState::Closed).await;
    assert_eq!(none.run(&opener, None).await, Err(NOT_ON_PC));

    let missing = link(
        dir.path(),
        store(dir.path(), port, true),
        Some(("/nonexistent/obs-not-here", vec![])),
    );
    let _watching = missing.watch();
    wait_state(&missing, ObsState::Closed).await;
    assert_eq!(
        missing.run(&opener, None).await,
        Err("The program could not be started.")
    );
}

#[tokio::test]
async fn a_switched_off_connection_is_off_and_tries_nothing() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, false), None);
    let _watching = link.watch();
    sleep(Duration::from_millis(200)).await;
    assert_eq!(link.state(), ObsState::Off);
    assert_eq!(fake.seen.connections(), 0);
}

#[tokio::test]
async fn the_record_button_starts_shows_and_stops_the_recording() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Record, "");

    link.run(&button, None).await.unwrap();
    assert_eq!(fake.seen.asked("StartRecord").len(), 1);
    fake.event(
        "RecordStateChanged",
        json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED"}),
    );
    let lit = wait_value(&link, &button, |tile| tile.lit).await;
    assert!(lit.started_ms > 0);

    fake.event(
        "RecordStateChanged",
        json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_PAUSED"}),
    );
    let paused = wait_value(&link, &button, |tile| tile.value == "Paused").await;
    assert_eq!(paused.tone, InfoTone::Waits as i32);

    link.run(&button, None).await.unwrap();
    assert_eq!(fake.seen.asked("StopRecord").len(), 1);
}

#[tokio::test]
async fn the_live_button_asks_and_then_stops_the_stream() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Live, "");

    let off = wait_value(&link, &button, |tile| tile.label == "Go live").await;
    assert_eq!(off.ask, "Go live now?");
    assert_eq!(off.ask_line, "Everyone can see your screen then.");
    assert_eq!(off.ask_key, "Go live");

    fake.event(
        "StreamStateChanged",
        json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED"}),
    );
    let on = wait_value(&link, &button, |tile| tile.label == "Live").await;
    assert!(on.lit);
    assert_eq!(
        (on.ask.as_str(), on.ask_key.as_str()),
        ("Stop the stream?", "Stop")
    );
    link.run(&button, None).await.unwrap();
    assert_eq!(fake.seen.asked("StopStream").len(), 1);
}

#[tokio::test]
async fn the_replay_button_starts_the_buffer_and_then_saves() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Replay, "");

    link.run(&button, None).await.unwrap();
    assert_eq!(fake.seen.asked("StartReplayBuffer").len(), 1);
    assert_eq!(link.value(&button).value, "Started. Press again to save.");

    fake.event(
        "ReplayBufferStateChanged",
        json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_STARTED"}),
    );
    wait_until("the buffer is running", || link.shared.lock().replay).await;
    link.run(&button, None).await.unwrap();
    assert_eq!(fake.seen.asked("SaveReplayBuffer").len(), 1);
    assert_eq!(link.value(&button).value, "Saved");
}

#[tokio::test]
async fn the_source_button_turns_the_item_of_its_scene_on_and_off() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Source, "Game/Camera");

    wait_value(&link, &button, |tile| tile.value == "On" && tile.lit).await;
    link.run(&button, None).await.unwrap();
    let sent = fake.seen.asked("SetSceneItemEnabled");
    assert_eq!(
        sent,
        [json!({"sceneName": "Game", "sceneItemId": 7, "sceneItemEnabled": false})]
    );
}

#[tokio::test]
async fn the_scene_button_chooses_the_row_and_shows_the_scene_on() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Scenes, "");

    assert_eq!(
        wait_value(&link, &button, |tile| tile.value == "Game")
            .await
            .line,
        "Scene"
    );
    assert_eq!(link.chosen(&button).as_deref(), Some("Game"));
    link.run(&button, Some("Break")).await.unwrap();
    assert_eq!(
        fake.seen.asked("SetCurrentProgramScene"),
        [json!({"sceneName": "Break"})]
    );
    fake.event("CurrentProgramSceneChanged", json!({"sceneName": "Break"}));
    wait_value(&link, &button, |tile| tile.value == "Break").await;
    assert_eq!(link.chosen(&button).as_deref(), Some("Break"));
}

#[tokio::test]
async fn the_sound_wheel_sets_the_linear_level_and_shows_a_mute() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::Sound, "Mic in OBS");

    let shown = wait_value(&link, &button, |tile| tile.value == "50%").await;
    assert_eq!(shown.meter, Some(0.5));
    assert_eq!(link.level(&button), Some(0.5));

    link.set_level(&button, 0.25).await.unwrap();
    link.set_level(&button, 2.0).await.unwrap();
    assert_eq!(
        fake.seen.asked("SetInputVolume"),
        [
            json!({"inputName": "Mic in OBS", "inputVolumeMul": 0.25}),
            json!({"inputName": "Mic in OBS", "inputVolumeMul": 1.0}),
        ]
    );
    fake.event(
        "InputMuteStateChanged",
        json!({"inputName": "Mic in OBS", "inputMuted": true}),
    );
    wait_value(&link, &button, |tile| tile.value == "Muted").await;
}

#[tokio::test]
async fn the_window_lists_scenes_sources_and_sound_inputs() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);

    let scenes = link.targets(Does::Scenes).await.unwrap();
    assert_eq!(
        scenes
            .iter()
            .map(|target| target.name.as_str())
            .collect::<Vec<_>>(),
        ["Game", "Break"]
    );

    let sources = link.targets(Does::Source).await.unwrap();
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].id, "Game/Camera");
    assert_eq!(sources[0].name, "Camera");

    let inputs = link.targets(Does::Sound).await.unwrap();
    assert_eq!(
        inputs
            .iter()
            .map(|target| target.id.as_str())
            .collect::<Vec<_>>(),
        ["Mic in OBS"]
    );
}

#[test]
fn the_password_is_stored_owner_only_and_only_the_handshake_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!settings::password_stored(dir.path()));
    settings::set_password(dir.path(), "secret").unwrap();
    assert!(settings::password_stored(dir.path()));
    assert_eq!(
        settings::read_password(dir.path()).as_deref(),
        Some("secret")
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join(settings::FILE_NAME))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(
        settings::set_password(dir.path(), ""),
        Err(settings::SettingsError::Invalid)
    );
    assert_eq!(
        settings::set_password(dir.path(), "a\nb"),
        Err(settings::SettingsError::Invalid)
    );
    settings::forget_password(dir.path()).unwrap();
    settings::forget_password(dir.path()).unwrap();
    assert!(!settings::password_stored(dir.path()));
}

#[test]
fn the_port_is_4455_until_a_person_sets_another() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(dir.path(), DEFAULT_PORT, true);
    store
        .update(|connections| connections.get_mut(AppName::Obs.connection()).port = None)
        .unwrap();
    let link = link(dir.path(), Arc::clone(&store), None);
    assert_eq!(link.shared.port(), DEFAULT_PORT);
    link.set_port(NonZeroU16::new(4456).unwrap()).unwrap();
    assert_eq!(link.shared.port(), 4456);
    let reloaded = ConnectionsStore::load(Some(dir.path().join("connections.toml")));
    assert_eq!(reloaded.current().get("obs").port, Some(4456));
}

#[test]
fn after_open_the_tries_come_every_3_seconds_for_30_seconds() {
    let soon = Instant::now() + Duration::from_secs(30);
    assert_eq!(
        session::wait_before_next(Some(soon), 4),
        Duration::from_secs(3)
    );
    assert_eq!(session::wait_before_next(None, 4), Duration::from_secs(30));
    assert_eq!(session::wait_before_next(None, 1), Duration::from_secs(5));
}

#[test]
fn a_source_is_split_by_the_longest_known_scene_it_begins_with() {
    let scenes = ["Game".to_string(), "Game/Night".to_string()];
    assert_eq!(
        split_target(&scenes, "Game/Night/Cam"),
        Some(("Game/Night", "Cam"))
    );
    assert_eq!(
        split_target(&scenes, "Game/Cam/Mic"),
        Some(("Game", "Cam/Mic"))
    );
    assert_eq!(split_target(&scenes, "Break/Cam"), None);
    assert_eq!(split_target(&scenes, "Game"), None);
}

#[tokio::test]
async fn a_resumed_record_reads_its_status_again() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    fake.event(
        "RecordStateChanged",
        json!({"outputActive": true, "outputState": "OBS_WEBSOCKET_OUTPUT_RESUMED"}),
    );
    wait_until("the record is read again", || {
        fake.seen.asked("GetRecordStatus").len() >= 2
    })
    .await;
}

#[tokio::test]
async fn a_closed_obs_says_so_on_a_wheel_and_a_scene_button_and_dims_them() {
    let port = a_port_nothing_listens_on().await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), port, true), None);
    let _watching = link.watch();
    wait_state(&link, ObsState::Closed).await;
    for does in [Does::Sound, Does::Scenes] {
        let tile = link.value(&spec(does, "Mic in OBS"));
        assert_eq!(
            (tile.value.as_str(), tile.dimmed),
            ("OBS is closed", true),
            "{does:?}"
        );
    }
    assert_eq!(link.value(&spec(Does::Record, "")).value, "");
}

#[tokio::test]
async fn a_closed_obs_is_not_shown_as_looking_on_a_later_try() {
    let port = a_port_nothing_listens_on().await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), port, true), None);
    let _watching = link.watch();
    wait_state(&link, ObsState::Closed).await;
    let mut changes = link.changed();
    // The next try comes after 5 s; in between, no change may show "looking".
    let until = Instant::now() + Duration::from_secs(6);
    while let Ok(Ok(())) = tokio::time::timeout_at(until, changes.changed()).await {
        assert_ne!(link.state(), ObsState::LookingForIt);
    }
    assert_eq!(link.state(), ObsState::Closed);
}

#[tokio::test]
async fn the_mute_button_toggles_the_input_and_shows_the_mute() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let button = spec(Does::SourceMute, "Mic in OBS");

    let on = wait_value(&link, &button, |tile| tile.value == "On" && tile.lit).await;
    assert_eq!(on.line, "Mic in OBS");
    link.run(&button, None).await.unwrap();
    assert_eq!(
        fake.seen.asked("ToggleInputMute"),
        [json!({"inputName": "Mic in OBS"})]
    );
    fake.event(
        "InputMuteStateChanged",
        json!({"inputName": "Mic in OBS", "inputMuted": true}),
    );
    let muted = wait_value(&link, &button, |tile| tile.value == "Muted").await;
    assert_eq!(muted.tone, InfoTone::Failed as i32);
    assert!(!muted.lit);

    fake.event(
        "InputMuteStateChanged",
        json!({"inputName": "Mic in OBS", "inputMuted": false}),
    );
    wait_value(&link, &button, |tile| tile.value == "On" && tile.lit).await;
}

#[tokio::test]
async fn the_sound_wheel_mute_key_toggles_the_same_input_and_is_lit_while_heard() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let link = link(dir.path(), store(dir.path(), fake.port, true), None);
    let _watching = link.watch();
    wait_connected(&link).await;
    let wheel = spec(Does::Sound, "Mic in OBS");

    let heard = wait_value(&link, &wheel, |tile| tile.value == "50%").await;
    assert!(heard.lit);
    link.run(&wheel, None).await.unwrap();
    assert_eq!(
        fake.seen.asked("ToggleInputMute"),
        [json!({"inputName": "Mic in OBS"})]
    );
    fake.event(
        "InputMuteStateChanged",
        json!({"inputName": "Mic in OBS", "inputMuted": true}),
    );
    let muted = wait_value(&link, &wheel, |tile| tile.value == "Muted").await;
    assert!(!muted.lit);
}

#[tokio::test]
async fn the_mute_button_is_refused_while_obs_is_closed_or_off() {
    let fake = Fake::start(None).await;
    let dir = tempfile::tempdir().unwrap();
    let off = link(dir.path(), store(dir.path(), fake.port, false), None);
    let _watching = off.watch();
    sleep(Duration::from_millis(200)).await;
    assert_eq!(
        off.run(&spec(Does::SourceMute, "Mic in OBS"), None).await,
        Err(CLOSED)
    );

    let other = tempfile::tempdir().unwrap();
    let port = a_port_nothing_listens_on().await;
    let closed = link(other.path(), store(other.path(), port, true), None);
    let _watching = closed.watch();
    wait_state(&closed, ObsState::Closed).await;
    assert_eq!(
        closed
            .run(&spec(Does::SourceMute, "Mic in OBS"), None)
            .await,
        Err(CLOSED)
    );
    assert!(fake.seen.asked("ToggleInputMute").is_empty());
}
