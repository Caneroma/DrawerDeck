//! The connection to OBS. One task holds it while a device or the window watches: it makes
//! the handshake, takes the events, answers the requests of `request` and gives up on a
//! request that is not answered in 5 s. It tries again after 5, 10, then 30 s; a wrong or
//! missing password stops it until the settings change.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, interval, sleep, timeout};
use tokio_tungstenite::tungstenite::protocol::{Message, WebSocketConfig};
use tokio_tungstenite::{WebSocketStream, client_async_with_config};

use super::{
    CLOSED, Held, Level, NO_ANSWER, NOT_DONE, Phase, QUICK_EVERY, ReadKey, Shared, scene_names,
    settings, wire,
};
use crate::alerts::service::unix_ms;

/// Connecting, the handshake, and each answer: 5 s at most.
const WAIT: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(250);
/// The most a message from OBS may be.
const MAX_MESSAGE: usize = 1 << 20;

type Ws = WebSocketStream<TcpStream>;
type Answer = Result<Value, &'static str>;

/// One request for the connection's task, and where its answer goes.
pub(super) struct Cmd {
    kind: &'static str,
    data: Value,
    reply: oneshot::Sender<Answer>,
}

/// How a connection ended.
enum End {
    /// Nobody watches any more, or the switch is off.
    Unwatched,
    /// The password was wrong or is missing: no try until it changes.
    Wrong,
    /// It was up and is gone, or a request was not answered.
    Lost,
    /// A setting changed: try again at once.
    Reconfigured,
    /// No connection: nothing listens, or the handshake failed.
    Refused,
}

/// What a message from OBS was.
enum Next {
    Json(Value),
    /// The close code OBS sent (0 for none).
    Closed(u16),
    Gone,
}

/// Seconds to wait after the `attempt`-th failed try: 5, 10, then 30.
pub(super) fn retry_after(attempt: usize) -> Duration {
    Duration::from_secs(match attempt {
        0 | 1 => 5,
        2 => 10,
        _ => 30,
    })
}

/// The wait before the next try: every 3 s for 30 s after OBS was opened, else `retry_after`.
pub(super) fn wait_before_next(quick_until: Option<Instant>, attempt: usize) -> Duration {
    match quick_until {
        Some(until) if Instant::now() < until => QUICK_EVERY,
        _ => retry_after(attempt),
    }
}

/// Reads the record again after a resume: the time it has run for does not count the pause.
async fn record_status(shared: Arc<Shared>) {
    if let Ok(status) = request(&shared, "GetRecordStatus", json!({})).await {
        shared.lock().record = wire::status(&status, unix_ms());
        shared.bump();
    }
}

/// Starts the connection's task unless one runs already. It runs while there is a watcher.
pub(super) fn ensure(shared: &Arc<Shared>) {
    if tokio::runtime::Handle::try_current().is_err() || shared.driving.swap(true, Ordering::SeqCst)
    {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        loop {
            drive(&shared).await;
            shared.driving.store(false, Ordering::SeqCst);
            let again = shared.watched() && shared.on() && !shared.lock().blocked;
            if !again || shared.driving.swap(true, Ordering::SeqCst) {
                return;
            }
        }
    });
}

/// Asks OBS for `kind` with `data`; the answer's data, or the reason it failed.
pub(super) async fn request(shared: &Shared, kind: &'static str, data: Value) -> Answer {
    let sender = shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let Some(sender) = sender else {
        return Err(CLOSED);
    };
    let (reply, answer) = oneshot::channel();
    sender.send(Cmd { kind, data, reply }).map_err(|_| CLOSED)?;
    answer.await.unwrap_or(Err(NO_ANSWER))
}

/// Reads one of the things a button chooses from, once per connection.
pub(super) async fn read(shared: Arc<Shared>, key: ReadKey) {
    match &key {
        ReadKey::Scene(scene) => {
            if let Ok(items) =
                request(&shared, "GetSceneItemList", json!({"sceneName": scene})).await
            {
                shared
                    .lock()
                    .items
                    .insert(scene.clone(), wire::items(&items));
            }
        }
        ReadKey::Input(name) => {
            let volume = request(&shared, "GetInputVolume", json!({"inputName": name})).await;
            let mute = request(&shared, "GetInputMute", json!({"inputName": name})).await;
            if let (Ok(volume), Ok(mute)) = (volume, mute)
                && let Some(mul) = volume["inputVolumeMul"].as_f64()
            {
                let muted = mute["inputMuted"].as_bool().unwrap_or(false);
                shared
                    .lock()
                    .inputs
                    .insert(name.clone(), Level { mul, muted });
            }
        }
    }
    shared.bump();
}

/// The first reads after the handshake: what the record, the stream, the replay buffer and
/// the program scene are now.
async fn initial(shared: Arc<Shared>) {
    let record = request(&shared, "GetRecordStatus", json!({})).await;
    let stream = request(&shared, "GetStreamStatus", json!({})).await;
    let replay = request(&shared, "GetReplayBufferStatus", json!({})).await;
    let scene = request(&shared, "GetCurrentProgramScene", json!({})).await;
    let scenes = request(&shared, "GetSceneList", json!({})).await;
    let now = unix_ms();
    {
        let mut held = shared.lock();
        if let Ok(list) = &scenes {
            held.scenes = scene_names(list);
        }
        if let Ok(status) = &record {
            held.record = wire::status(status, now);
        }
        if let Ok(status) = &stream {
            held.stream = wire::status(status, now);
        }
        if let Ok(status) = &replay {
            held.replay = status["outputActive"].as_bool().unwrap_or(false);
        }
        if let Ok(status) = &scene {
            held.scene = status["sceneName"].as_str().map(str::to_string);
        }
    }
    shared.bump();
}

/// Keeps the connection for as long as it is wanted, and tries again when it drops.
async fn drive(shared: &Arc<Shared>) {
    let mut attempt = 0usize;
    loop {
        if shared.lock().blocked {
            return;
        }
        if !shared.watched() || !shared.on() {
            shared.set_phase(Phase::Idle);
            return;
        }
        // A try while OBS stays closed keeps "OBS is closed" on the tiles, not "looking".
        if shared.lock().phase != Phase::Closed {
            shared.set_phase(Phase::Trying);
        }
        match once(shared).await {
            End::Unwatched => {
                shared.set_phase(Phase::Idle);
                return;
            }
            End::Wrong => {
                shared.lock().blocked = true;
                shared.set_phase(Phase::Wrong);
                return;
            }
            End::Lost => {
                attempt = 0;
                shared.set_phase(Phase::Trying);
            }
            End::Reconfigured => {
                attempt = 0;
                continue;
            }
            End::Refused => {
                attempt += 1;
                shared.set_phase(Phase::Closed);
            }
        }
        let wait = wait_before_next(shared.lock().quick_until, attempt);
        tokio::select! {
            () = sleep(wait) => {}
            () = shared.reconfigured.notified() => attempt = 0,
        }
    }
}

/// One try: connect, handshake, then the session until it ends.
async fn once(shared: &Arc<Shared>) -> End {
    let port = shared.port();
    let Ok(Ok(tcp)) = timeout(WAIT, TcpStream::connect((Ipv4Addr::LOCALHOST, port))).await else {
        return End::Refused;
    };
    let config = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE));
    let url = format!("ws://127.0.0.1:{port}/");
    let Ok(Ok((mut ws, _))) = timeout(WAIT, client_async_with_config(url, tcp, Some(config))).await
    else {
        return End::Refused;
    };
    let hello = match next(&mut ws).await {
        Next::Json(hello) if hello["op"] == 0 => hello,
        _ => return End::Refused,
    };
    let auth = match hello["d"].get("authentication") {
        None => None,
        Some(auth) => {
            let Some(password) = settings::read_password(&shared.data_dir) else {
                return End::Wrong;
            };
            let (Some(challenge), Some(salt)) = (auth["challenge"].as_str(), auth["salt"].as_str())
            else {
                return End::Refused;
            };
            Some(wire::auth(&password, salt, challenge))
        }
    };
    let mut data = json!({
        "rpcVersion": wire::RPC_VERSION,
        "eventSubscriptions": wire::SUBSCRIPTIONS,
    });
    if let Some(auth) = auth {
        data["authentication"] = json!(auth);
    }
    if ws
        .send(Message::text(json!({"op": 1, "d": data}).to_string()))
        .await
        .is_err()
    {
        return End::Refused;
    }
    match next(&mut ws).await {
        Next::Json(identified) if identified["op"] == 2 => {}
        Next::Closed(wire::AUTH_FAILED) => return End::Wrong,
        _ => return End::Refused,
    }

    let (tx, rx) = mpsc::unbounded_channel();
    *shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(tx);
    {
        let mut held: std::sync::MutexGuard<'_, Held> = shared.lock();
        held.phase = Phase::Up;
        held.record = Default::default();
        held.stream = Default::default();
        held.replay = false;
        held.scene = None;
        held.scenes.clear();
        held.items.clear();
        held.inputs.clear();
        held.attempted.clear();
    }
    shared.bump();
    tokio::spawn(initial(Arc::clone(shared)));
    let end = run(shared, &mut ws, rx).await;
    *shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = None;
    let _ = ws.close(None).await;
    end
}

/// The session: events in, requests out, answers back, and the checks that end it.
async fn run(shared: &Arc<Shared>, ws: &mut Ws, mut cmds: mpsc::UnboundedReceiver<Cmd>) -> End {
    let mut pending: HashMap<String, (Instant, oneshot::Sender<Answer>)> = HashMap::new();
    let mut sent = 0u64;
    let mut tick = interval(TICK);
    loop {
        tokio::select! {
            incoming = next(ws) => match incoming {
                Next::Json(message) => match message["op"].as_i64() {
                    Some(5) => {
                        if message["d"]["eventType"] == "RecordStateChanged"
                            && message["d"]["eventData"]["outputState"] == wire::RESUMED
                        {
                            tokio::spawn(record_status(Arc::clone(shared)));
                        }
                        let changed = {
                            let mut held = shared.lock();
                            wire::apply_event(
                                &mut held,
                                message["d"]["eventType"].as_str().unwrap_or_default(),
                                &message["d"]["eventData"],
                                unix_ms(),
                            )
                        };
                        if changed {
                            shared.bump();
                        }
                    }
                    Some(7) => {
                        let id = message["d"]["requestId"].as_str().unwrap_or_default();
                        if let Some((_, reply)) = pending.remove(id) {
                            let _ = reply.send(answer(&message["d"]));
                        }
                    }
                    _ => {}
                },
                _ => return End::Lost,
            },
            Some(cmd) = cmds.recv() => {
                sent += 1;
                let id = sent.to_string();
                let frame = json!({
                    "op": 6,
                    "d": {"requestType": cmd.kind, "requestId": id, "requestData": cmd.data},
                });
                if ws.send(Message::text(frame.to_string())).await.is_err() {
                    let _ = cmd.reply.send(Err(NO_ANSWER));
                    return End::Lost;
                }
                pending.insert(id, (Instant::now() + WAIT, cmd.reply));
            }
            _ = tick.tick() => {
                if !shared.watched() || !shared.on() {
                    return End::Unwatched;
                }
                if pending.values().any(|(due, _)| Instant::now() >= *due) {
                    return End::Lost;
                }
            }
            () = shared.reconfigured.notified() => return End::Reconfigured,
        }
    }
}

fn answer(data: &Value) -> Answer {
    if data["requestStatus"]["result"].as_bool() == Some(true) {
        Ok(data["responseData"].clone())
    } else {
        Err(NOT_DONE)
    }
}

async fn next(ws: &mut Ws) -> Next {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(text.as_str()).map_or(Next::Gone, Next::Json);
            }
            Some(Ok(Message::Close(frame))) => {
                return Next::Closed(frame.map_or(0, |frame| u16::from(frame.code)));
            }
            Some(Ok(_)) => {}
            _ => return Next::Gone,
        }
    }
}
