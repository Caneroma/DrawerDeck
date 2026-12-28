//! The connection to Discord's app. One task holds it while a listed device watches the voice or
//! the alerts: it opens the door, authenticates (renewing a token once when Discord refuses it),
//! subscribes to the events, answers the requests of the link by nonce (5 s each), and tries again
//! after 5, 10 then 30 s when the door is closed. The sign-in asks the person in Discord first.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, interval, sleep};

use super::door::{self, Door, FRAME, Lost, PING, PONG, Reply};
use super::sign_in::{self, Stored, WebError};
use super::voice::{self, Change, Here, Row};
use super::{
    CHANNEL_GONE, DEVICE_GONE, May, NOT_CONNECTED, NOT_DONE, OFF_ON_PC, PERSON_GONE, Phase, Shared,
    why,
};
use crate::alerts::book::What;
use crate::alerts::service::unix_ms;
use crate::apps::Problem;
use crate::connections::DISCORD;

const WAIT: Duration = door::WAIT;
/// How long the person has to answer Discord's question.
const AUTHORIZE_WAIT: Duration = Duration::from_secs(120);
const TICK: Duration = Duration::from_millis(250);
const CHANNELS_EVERY: Duration = Duration::from_secs(30);
/// The names of the servers' voice channels: reused for 30 s when the window asks, read every 5 min
/// otherwise; the window waits for a reading that runs, at most 10 s.
pub(super) const NAMES_WINDOW: Duration = Duration::from_secs(30);
const NAMES_EVERY: Duration = Duration::from_secs(300);
pub(super) const NAMES_WAIT: Duration = Duration::from_secs(10);
/// The voice stream reads the voice state about once a second while a device watches it.
const VOICE_READ_FOR: Duration = Duration::from_secs(5);
const ALERTS_EVERY: Duration = Duration::from_secs(5);
/// The events of the channel the person is in: subscribed on joining, let go on leaving.
const CHANNEL_EVENTS: [&str; 5] = [
    "VOICE_STATE_CREATE",
    "VOICE_STATE_UPDATE",
    "VOICE_STATE_DELETE",
    "SPEAKING_START",
    "SPEAKING_STOP",
];
/// Discord's answer to a request, or the words for why there is none.
pub(super) type Answer = Result<Value, &'static str>;

/// One request of the link, for the session's task, and where its answer goes.
pub struct Cmd {
    cmd: &'static str,
    evt: Option<&'static str>,
    args: Value,
    reply: oneshot::Sender<Answer>,
}

/// How a try ended.
enum End {
    /// Nobody watches any more, or the switch is off.
    Unwatched,
    /// There is no token kept, or Discord refused the renewed one: nothing to try without a sign-in.
    Unsigned,
    /// No door answers, or the token could not be renewed now: try again later.
    Closed,
    /// It was up and is gone, or a request was not answered.
    Lost,
    /// A setting changed: try again at once.
    Reconfigured,
}

enum Auth {
    Refused,
    Lost,
}

/// What a renewal came to.
enum Renewal {
    Refused,
    NoAnswer,
    /// The file was removed meanwhile (a disconnect): the new tokens are revoked, nothing kept.
    Gone,
}

/// Seconds to wait after the `attempt`-th failed try: 5, 10, then 30.
fn retry_after(attempt: usize) -> Duration {
    Duration::from_secs(match attempt {
        0 | 1 => 5,
        2 => 10,
        _ => 30,
    })
}

/// Starts the session's task unless one runs already. It runs while a device watches.
pub(super) fn ensure(shared: &Arc<Shared>) {
    // The window asks at every frame: with no sign-in kept, or the switch off, nothing starts.
    // A sign-in that runs, or that Discord or the web refused, keeps the phase to itself: a
    // watcher does not try again by itself.
    let parked = {
        let held = shared.lock();
        !held.linked()
            || matches!(
                held.phase,
                Phase::Asking
                    | Phase::Refused
                    | Phase::SaidNo
                    | Phase::NotOwner
                    | Phase::WrongSecret
                    | Phase::NoInternet
            )
    };
    if parked
        || !shared.on()
        || tokio::runtime::Handle::try_current().is_err()
        || shared.driving.swap(true, Ordering::SeqCst)
    {
        return;
    }
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        loop {
            drive(&shared).await;
            shared.driving.store(false, Ordering::SeqCst);
            // A watcher that came after `drive` found nobody watching starts the next try here; a
            // try that ended with no sign-in or a refusal waits for the next watch.
            let again = shared.watched() && shared.on() && shared.lock().phase == Phase::Idle;
            if !again || shared.driving.swap(true, Ordering::SeqCst) {
                return;
            }
        }
    });
}

/// Tells the devices at once when the person changes a choice: the link's own signal, at each
/// change of the connections that changes Discord's.
pub(super) fn follow_choices(shared: &Arc<Shared>) {
    if tokio::runtime::Handle::try_current().is_err() {
        return;
    }
    let mut changes = shared.alerts.changes();
    let mut last = shared.connections.current().get(DISCORD);
    let link = Arc::downgrade(shared);
    tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let Some(shared) = link.upgrade() else {
                return;
            };
            let now = shared.connections.current().get(DISCORD);
            if now != last {
                last = now;
                shared.bump();
            }
        }
    });
}

/// Connects while a listed device watches the alerts: the alerts have no signal of their own, so
/// the look is every 5 s. The look ends with the link.
pub(super) fn watch_alerts(link: Weak<Shared>) {
    if tokio::runtime::Handle::try_current().is_err() {
        return;
    }
    tokio::spawn(async move {
        let mut look = interval(ALERTS_EVERY);
        loop {
            look.tick().await;
            let Some(shared) = link.upgrade() else {
                return;
            };
            if shared.alerts_watched() && shared.on() {
                ensure(&shared);
            }
        }
    });
}

/// The connection's word on the phase. A sign-in that runs keeps it to itself.
fn say(shared: &Shared, phase: Phase) {
    {
        let mut held = shared.lock();
        if held.phase == Phase::Asking {
            return;
        }
        held.phase = phase;
    }
    shared.bump();
}

async fn drive(shared: &Arc<Shared>) {
    let mut attempt = 0usize;
    loop {
        if !shared.watched() || !shared.on() {
            say(shared, Phase::Idle);
            return;
        }
        if shared.lock().phase != Phase::Closed {
            say(shared, Phase::Looking);
        }
        match once(shared).await {
            End::Unwatched => {
                say(shared, Phase::Idle);
                return;
            }
            End::Unsigned => {
                say(shared, Phase::NotConnected);
                return;
            }
            End::Lost => {
                attempt = 0;
                say(shared, Phase::Looking);
            }
            End::Reconfigured => {
                attempt = 0;
                continue;
            }
            End::Closed => {
                attempt += 1;
                say(shared, Phase::Closed);
            }
        }
        tokio::select! {
            () = sleep(retry_after(attempt)) => {}
            () = shared.reconfigured.notified() => attempt = 0,
        }
    }
}

/// One try: the door, the token, then the session until it ends.
async fn once(shared: &Arc<Shared>) -> End {
    let (mut door, me) = match connect(shared).await {
        Ok(pair) => pair,
        Err(end) => return end,
    };
    {
        let mut held = shared.lock();
        held.phase = Phase::Connected;
        held.said.clear();
        held.account.clear();
        held.voice = voice::Voice {
            me: Some(me).filter(|id| !id.is_empty()),
            ..voice::Voice::default()
        };
    }
    let (tx, rx) = mpsc::unbounded_channel();
    *shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = Some(tx);
    shared.bump();
    tokio::spawn(initial(Arc::clone(shared)));
    let end = run(shared, &mut door, rx).await;
    *shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner()) = None;
    shared.lock().voice = voice::Voice::default();
    shared.bump();
    end
}

/// Opens the door and authenticates. Discord's refusal of the token: renewed once, then the
/// tokens are deleted (the id and secret stay). No answer to a renewal: the token still valid is
/// used, an ended one waits for the connection and is tried again.
async fn connect(shared: &Arc<Shared>) -> Result<(Door, String), End> {
    let Some(mut stored) = sign_in::load(&shared.data_dir) else {
        return Err(End::Unsigned);
    };
    if !stored.has_tokens() {
        return Err(End::Unsigned);
    }
    if stored.renew_due(unix_ms()) {
        match renew(shared, &mut stored).await {
            Ok(()) => {}
            Err(Renewal::Refused) => return Err(forget(shared)),
            Err(Renewal::Gone) => return Err(End::Unsigned),
            Err(Renewal::NoAnswer) if stored.ends_ms > unix_ms() => {}
            Err(Renewal::NoAnswer) => return Err(End::Lost),
        }
    }
    let mut door = door::open(&shared.doors, &stored.client_id)
        .await
        .ok_or(End::Closed)?;
    match authenticate(&mut door, &stored.access).await {
        Ok(me) => return Ok((door, me)),
        Err(Auth::Lost) => return Err(End::Lost),
        Err(Auth::Refused) => {}
    }
    drop(door);
    match renew(shared, &mut stored).await {
        Ok(()) => {}
        Err(Renewal::Refused) => return Err(forget(shared)),
        Err(Renewal::Gone) => return Err(End::Unsigned),
        Err(Renewal::NoAnswer) => return Err(End::Lost),
    }
    let mut door = door::open(&shared.doors, &stored.client_id)
        .await
        .ok_or(End::Closed)?;
    match authenticate(&mut door, &stored.access).await {
        Ok(me) => Ok((door, me)),
        Err(Auth::Lost) => Err(End::Lost),
        Err(Auth::Refused) => Err(forget(shared)),
    }
}

/// Deletes the tokens (the id and secret stay): Discord refused them.
fn forget(shared: &Arc<Shared>) -> End {
    let _ = shared.change_kept(false, |stored| {
        stored.access.clear();
        stored.refresh.clear();
        stored.ends_ms = 0;
    });
    End::Unsigned
}

/// Renews the access token and keeps the new tokens, if the file is still there.
async fn renew(shared: &Arc<Shared>, stored: &mut Stored) -> Result<(), Renewal> {
    let tokens = shared
        .web
        .renew(&stored.client_id, &stored.secret, &stored.refresh)
        .await
        .map_err(|error| match error {
            WebError::Refused => Renewal::Refused,
            WebError::NoAnswer => Renewal::NoAnswer,
        })?;
    match shared.change_kept(false, |kept| {
        kept.access = tokens.access.clone();
        kept.refresh = tokens.refresh.clone();
        kept.ends_ms = tokens.ends_ms;
    }) {
        Ok(true) => {}
        Ok(false) => {
            let _ = shared
                .web
                .revoke(&stored.client_id, &stored.secret, &tokens.access)
                .await;
            return Err(Renewal::Gone);
        }
        Err(_) => return Err(Renewal::NoAnswer),
    }
    stored.access = tokens.access;
    stored.refresh = tokens.refresh;
    stored.ends_ms = tokens.ends_ms;
    Ok(())
}

/// Authenticates on this connection: the person's id on success.
async fn authenticate(door: &mut Door, token: &str) -> Result<String, Auth> {
    match door::call(
        door,
        "AUTHENTICATE",
        json!({"access_token": token}),
        "auth",
        WAIT,
    )
    .await
    {
        Ok(Reply::Data(data)) => Ok(data["user"]["id"].as_str().unwrap_or_default().to_string()),
        Ok(Reply::Error(_, _)) => Err(Auth::Refused),
        Err(Lost) => Err(Auth::Lost),
    }
}

/// The first reads after the authentication: the settings, the channel the person is in, the
/// events, and the list of channels.
async fn initial(shared: Arc<Shared>) {
    subscribe(&shared, "VOICE_SETTINGS_UPDATE", json!({})).await;
    subscribe(&shared, "VOICE_CHANNEL_SELECT", json!({})).await;
    subscribe(&shared, "NOTIFICATION_CREATE", json!({})).await;
    if let Ok(settings) = request(&shared, "GET_VOICE_SETTINGS", json!({})).await {
        shared
            .lock()
            .voice
            .apply("VOICE_SETTINGS_UPDATE", &settings);
    }
    if let Ok(selected) = request(&shared, "GET_SELECTED_VOICE_CHANNEL", json!({})).await
        && let Some(id) = selected["id"].as_str()
    {
        enter(&shared, id.to_string()).await;
    }
    read_names(&shared, Duration::ZERO).await;
    shared.bump();
}

/// Sends one request to Discord by the session, and waits for its answer.
async fn send(
    shared: &Shared,
    cmd: &'static str,
    evt: Option<&'static str>,
    args: Value,
) -> Answer {
    let sender = shared
        .session
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let Some(sender) = sender else {
        return Err(NOT_CONNECTED);
    };
    let (reply, answer) = oneshot::channel();
    sender
        .send(Cmd {
            cmd,
            evt,
            args,
            reply,
        })
        .map_err(|_| NOT_CONNECTED)?;
    answer.await.unwrap_or(Err(NOT_DONE))
}

async fn request(shared: &Shared, cmd: &'static str, args: Value) -> Answer {
    send(shared, cmd, None, args).await
}

async fn subscribe(shared: &Shared, evt: &'static str, args: Value) {
    let _ = send(shared, "SUBSCRIBE", Some(evt), args).await;
}

async fn unsubscribe(shared: &Shared, channel: &str) {
    for evt in CHANNEL_EVENTS {
        let _ = send(
            shared,
            "UNSUBSCRIBE",
            Some(evt),
            json!({"channel_id": channel}),
        )
        .await;
    }
}

/// Puts the person in this channel: its name, its server and its people, then the events of it.
async fn enter(shared: &Arc<Shared>, id: String) {
    let Ok(channel) = request(shared, "GET_CHANNEL", json!({"channel_id": id})).await else {
        return;
    };
    let states = channel["voice_states"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let previous = {
        let mut held = shared.lock();
        let server = held
            .servers
            .get(channel["guild_id"].as_str().unwrap_or_default())
            .cloned()
            .unwrap_or_default();
        let previous = held.voice.here.as_ref().map(|here| here.id.clone());
        held.voice.enter(
            Here {
                id: id.clone(),
                name: voice::clean_name(channel["name"].as_str().unwrap_or_default()),
                server,
                since_ms: unix_ms(),
            },
            &states,
        );
        previous
    };
    want_pictures(shared);
    if previous.as_deref() == Some(id.as_str()) {
        return;
    }
    if let Some(old) = previous {
        unsubscribe(shared, &old).await;
    }
    for evt in CHANNEL_EVENTS {
        subscribe(shared, evt, json!({"channel_id": id})).await;
    }
    remember_channel(shared, &id);
    shared.bump();
}

/// Keeps the channel as last used, in the settings file.
fn remember_channel(shared: &Shared, id: &str) {
    let _ = shared.change_kept(false, |stored| {
        voice::remember(&mut stored.last_channels, id);
        stored.last_channels.truncate(voice::MAX_LAST);
    });
}

/// The voice channels of every server (the names), then their counts. One reading runs at a time:
/// a call waits for the running one, and a reading younger than `age` is not repeated. The names
/// are in the list as each server's are read, so a caller that stops waiting loses nothing.
pub(super) async fn read_names(shared: &Arc<Shared>, age: Duration) {
    let mut at = shared.names.lock().await;
    if at.is_some_and(|read| read.elapsed() < age) {
        return;
    }
    let Ok(guilds) = request(shared, "GET_GUILDS", json!({})).await else {
        return;
    };
    let old = shared.lock().voice.rows.clone();
    let before: HashMap<String, u32> = old.iter().map(|row| (row.id.clone(), row.inside)).collect();
    let mut rows = Vec::new();
    let mut done = HashSet::new();
    let mut servers = HashMap::new();
    let mut failed = 0;
    for guild in guilds["guilds"]
        .as_array()
        .into_iter()
        .flatten()
        .take(voice::MAX_SERVERS)
    {
        let (Some(guild_id), Some(name)) = (guild["id"].as_str(), guild["name"].as_str()) else {
            continue;
        };
        let server = voice::clean_name(name);
        servers.insert(guild_id.to_string(), server.clone());
        match request(shared, "GET_CHANNELS", json!({"guild_id": guild_id})).await {
            Ok(channels) => {
                for channel in channels["channels"].as_array().into_iter().flatten() {
                    if channel["type"].as_i64() != Some(2) {
                        continue;
                    }
                    if let Some(id) = channel["id"].as_str() {
                        rows.push(Row {
                            id: id.to_string(),
                            name: voice::clean_name(channel["name"].as_str().unwrap_or_default()),
                            server: server.clone(),
                            inside: 0,
                        });
                    }
                }
            }
            Err(_) => {
                // No answer: this server keeps the channels it had.
                failed += 1;
                rows.extend(old.iter().filter(|row| row.server == server).cloned());
            }
        }
        done.insert(server);
        publish_names(shared, &rows, &old, &done, &before);
    }
    if failed > 0 {
        tracing::warn!(
            servers = failed,
            "Discord gave no voice channels for some servers"
        );
    }
    shared.lock().servers = servers.into_iter().collect();
    let mut rows = shared.lock().voice.rows.clone();
    let (buttons, _) = order_keys(shared);
    count(shared, &mut rows, &buttons).await;
    shared.lock().voice.rows = rows;
    *at = Some(Instant::now());
    shared.bump();
}

/// Puts the names read so far into the list, in its order. The servers not read yet keep their
/// channels; each channel keeps its count.
fn publish_names(
    shared: &Shared,
    rows: &[Row],
    old: &[Row],
    done: &HashSet<String>,
    before: &HashMap<String, u32>,
) {
    let (buttons, last) = order_keys(shared);
    let mut seen = HashSet::new();
    let all: Vec<Row> = rows
        .iter()
        .chain(old.iter().filter(|row| !done.contains(&row.server)))
        .filter(|row| seen.insert(row.id.clone()))
        .map(|row| Row {
            inside: before.get(&row.id).copied().unwrap_or_default(),
            ..row.clone()
        })
        .collect();
    shared.lock().voice.rows = voice::ordered(all, &buttons, &last);
    shared.bump();
}

/// The counts again, in the order the channels now have; the names stay as they are.
pub(super) async fn read_counts(shared: &Arc<Shared>) {
    let _reading = shared.names.lock().await;
    let rows = shared.lock().voice.rows.clone();
    let (buttons, last) = order_keys(shared);
    let mut rows = voice::ordered(rows, &buttons, &last);
    count(shared, &mut rows, &buttons).await;
    shared.lock().voice.rows = rows;
    // The person's own channel: its people's pictures, as this round reads them.
    let here = shared
        .lock()
        .voice
        .here
        .as_ref()
        .map(|here| here.id.clone());
    if let Some(id) = here
        && let Ok(channel) = request(shared, "GET_CHANNEL", json!({"channel_id": id})).await
    {
        let states = channel["voice_states"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        shared.lock().voice.refresh_avatars(&states);
        want_pictures(shared);
    }
    shared.bump();
}

/// Starts the loads of the pictures of the people in the channel the person is in, while the tile
/// is watched and a device may see who is there. Nothing waits for them: a load bumps the state.
pub(super) fn want_pictures(shared: &Arc<Shared>) {
    let (salt, people, read) = {
        let held = shared.lock();
        let read = held
            .voice_read
            .is_some_and(|at| at.elapsed() < VOICE_READ_FOR);
        (held.salt.clone(), held.voice.people.clone(), read)
    };
    if !(read || shared.watched()) || !shared.may(May::Who) {
        return;
    }
    for person in people.iter().filter(|person| !person.avatar.is_empty()) {
        let wire = voice::picture_id(&salt, &person.key, &person.avatar);
        shared.pictures.want(&wire, &person.key, &person.avatar);
    }
}

/// What the list is ordered by: the channels with a button, and those last used.
fn order_keys(shared: &Shared) -> (Vec<String>, Vec<String>) {
    let buttons = shared.lock().buttons.iter().cloned().collect();
    let last = sign_in::load(&shared.data_dir)
        .map(|stored| stored.last_channels)
        .unwrap_or_default();
    (buttons, last)
}

/// The people in the channels a device sees (the first `MAX_SENT`) and in those with a button;
/// the others keep their count.
async fn count(shared: &Shared, rows: &mut [Row], buttons: &[String]) {
    for (n, row) in rows.iter_mut().enumerate() {
        if n >= voice::MAX_SENT && !buttons.contains(&row.id) {
            continue;
        }
        if let Ok(channel) = request(shared, "GET_CHANNEL", json!({"channel_id": row.id})).await {
            row.inside = channel["voice_states"]
                .as_array()
                .map_or(0, |states| states.len() as u32);
        }
    }
}

/// Applies one event; true when only a person's speaking changed (those are told 5 times a second).
fn dispatch(shared: &Arc<Shared>, evt: &str, data: &Value) -> bool {
    if evt == "NOTIFICATION_CREATE" {
        let shared = Arc::clone(shared);
        let data = data.clone();
        tokio::spawn(async move { notice(&shared, &data).await });
        return false;
    }
    let (change, before) = {
        let mut held = shared.lock();
        let before = held.voice.here.as_ref().map(|here| here.id.clone());
        let change = held.voice.apply(evt, data);
        if change == Change::Left {
            held.voice.leave();
        }
        (change, before)
    };
    if change != Change::None {
        want_pictures(shared);
    }
    match change {
        Change::Joined(id) => {
            let shared = Arc::clone(shared);
            tokio::spawn(async move { enter(&shared, id).await });
            false
        }
        Change::Left => {
            if let Some(old) = before {
                let shared = Arc::clone(shared);
                tokio::spawn(async move { unsubscribe(&shared, &old).await });
            }
            shared.bump();
            false
        }
        Change::Changed => evt.starts_with("SPEAKING"),
        Change::None => false,
    }
}

/// Whether the channel is a direct one: with one person (1) or a few (3). No answer: no.
async fn is_direct(shared: &Shared, channel: &Value) -> bool {
    request(shared, "GET_CHANNEL", json!({"channel_id": channel}))
        .await
        .is_ok_and(|channel| matches!(channel["type"].as_i64(), Some(1 | 3)))
}

/// Keeps a mention or a direct message as an alert, as far as the person chose it. The text is shown only when the person switched
/// that on, cut to 60 letters.
pub(super) async fn notice(shared: &Shared, data: &Value) {
    let message = &data["message"];
    let author = &message["author"];
    let Some(author_id) = author["id"].as_str() else {
        return;
    };
    let me = shared.lock().voice.me.clone();
    if me.as_deref() == Some(author_id) {
        return;
    }
    let content = message["content"].as_str().unwrap_or_default();
    let mention = me.as_deref().is_some_and(|id| {
        content.contains(&format!("<@{id}>")) || content.contains(&format!("<@!{id}>"))
    });
    let who_raw = author["global_name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .or(author["username"].as_str())
        .unwrap_or_default();
    let who = match voice::clean_name(who_raw) {
        name if name.is_empty() => "someone".to_string(),
        name => name,
    };
    let what = if mention {
        if !shared.may(May::Mention) {
            return;
        }
        What::Mentioned
    } else {
        if !shared.may(May::Dm) || !is_direct(shared, &data["channel_id"]).await {
            return;
        }
        What::Says
    };
    let mut name = if mention {
        format!("{who} mentioned you")
    } else {
        format!("Message from {who}")
    };
    let shows = shared
        .connections
        .current()
        .get(crate::apps::AppName::Discord.connection())
        .choices
        .get("text")
        .copied()
        .unwrap_or(false);
    if shows {
        let text = voice::clean_to(content, 60);
        if !text.is_empty() {
            name = format!("{name}: {text}");
        }
    }
    let id = message["id"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| unix_ms().to_string());
    let _ = shared
        .alerts
        .take_discord_alert(&format!("discord:{id}"), what, &name);
}

/// The session: events in, requests out, answers back, and the checks that end it.
async fn run(shared: &Arc<Shared>, door: &mut Door, mut cmds: mpsc::UnboundedReceiver<Cmd>) -> End {
    let mut pending: HashMap<String, (Instant, oneshot::Sender<Answer>)> = HashMap::new();
    let mut sent = 0u64;
    let mut tick = interval(TICK);
    let mut read_at = Instant::now();
    let mut speaking_dirty = false;
    loop {
        tokio::select! {
            incoming = door.recv() => match incoming {
                Ok(frame) => match frame.op {
                    PING => {
                        if door.send(PONG, &frame.body).await.is_err() {
                            return End::Lost;
                        }
                    }
                    FRAME => {
                        if let Some(nonce) = frame.body["nonce"].as_str() {
                            if let Some((_, reply)) = pending.remove(nonce) {
                                let answer = if frame.body["evt"] == "ERROR" {
                                    Err(NOT_DONE)
                                } else {
                                    Ok(frame.body["data"].clone())
                                };
                                let _ = reply.send(answer);
                            }
                        } else if frame.body["cmd"] == "DISPATCH" {
                            let evt = frame.body["evt"].as_str().unwrap_or_default();
                            speaking_dirty |= dispatch(shared, evt, &frame.body["data"]);
                        }
                    }
                    _ => {}
                },
                Err(Lost) => return End::Lost,
            },
            Some(cmd) = cmds.recv() => {
                sent += 1;
                let nonce = sent.to_string();
                let mut frame = json!({"cmd": cmd.cmd, "args": cmd.args, "nonce": nonce});
                if let Some(evt) = cmd.evt {
                    frame["evt"] = json!(evt);
                }
                if door.send(FRAME, &frame).await.is_err() {
                    let _ = cmd.reply.send(Err(NOT_DONE));
                    return End::Lost;
                }
                pending.insert(nonce, (Instant::now() + WAIT, cmd.reply));
            }
            _ = tick.tick() => {
                if !shared.watched() || !shared.on() {
                    return End::Unwatched;
                }
                if pending.values().any(|(due, _)| Instant::now() >= *due) {
                    return End::Lost;
                }
                if speaking_dirty {
                    speaking_dirty = false;
                    shared.bump();
                }
                let voice_read = shared
                    .lock()
                    .voice_read
                    .is_some_and(|at| at.elapsed() < VOICE_READ_FOR);
                let any_button = !shared.lock().buttons.is_empty();
                if read_at.elapsed() >= CHANNELS_EVERY && (voice_read || any_button) {
                    read_at = Instant::now();
                    refresh_names(shared);
                    refresh_counts(shared);
                }
            }
            () = shared.reconfigured.notified() => return End::Reconfigured,
        }
    }
}

/// The voice of the person's Discord: mute or deafen, leave, and join (the channel by Discord's id).
pub(super) async fn set_voice(
    shared: &Arc<Shared>,
    muted: Option<bool>,
    deafened: Option<bool>,
    leave: bool,
) -> Result<(), &'static str> {
    if (muted.is_some() || deafened.is_some()) && !shared.may(May::Mute)
        || leave && !shared.may(May::Join)
    {
        return Err(OFF_ON_PC);
    }
    if shared.lock().phase != Phase::Connected {
        return Err(why(shared.lock().phase));
    }
    if let Some(mute) = muted {
        request(shared, "SET_VOICE_SETTINGS", json!({"mute": mute})).await?;
    }
    if let Some(deaf) = deafened {
        request(shared, "SET_VOICE_SETTINGS", json!({"deaf": deaf})).await?;
    }
    if leave {
        request(
            shared,
            "SELECT_VOICE_CHANNEL",
            json!({"channel_id": null, "force": false}),
        )
        .await?;
        refresh_counts(shared);
    }
    Ok(())
}

/// Reads the counts in a task of its own, so that a count follows a join or a leave at once.
fn refresh_counts(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    tokio::spawn(async move { read_counts(&shared).await });
}

/// Reads the names in a task of its own; a reading younger than 5 min is not repeated.
fn refresh_names(shared: &Arc<Shared>) {
    let shared = Arc::clone(shared);
    tokio::spawn(async move { read_names(&shared, NAMES_EVERY).await });
}

/// Sends what the person's wheels and switches ask. One request is under way for each key; a newer
/// value waits for it and goes next, so the last value always arrives. A refusal of a request sent
/// this way is not reported: the next move asks again.
pub(super) fn ask(shared: &Arc<Shared>, asks: Vec<voice::Ask>) {
    for (key, cmd, args) in asks {
        let mut newest = shared
            .newest
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if let Some(slot) = newest.get_mut(&key) {
            *slot = Some((cmd, args));
            continue;
        }
        newest.insert(key.clone(), None);
        drop(newest);
        let shared = Arc::clone(shared);
        tokio::spawn(async move {
            let mut next = (cmd, args);
            loop {
                let _ = request(&shared, next.0, next.1).await;
                let mut newest = shared
                    .newest
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                match newest.get_mut(&key).and_then(Option::take) {
                    Some(waiting) => next = waiting,
                    None => {
                        newest.remove(&key);
                        return;
                    }
                }
            }
        });
    }
}

/// The mic and sound levels and switches. "Mic and sound" must be on; nothing asked is nothing done.
pub(super) fn set_sound(shared: &Arc<Shared>, asks: Vec<voice::Ask>) -> Result<(), &'static str> {
    if asks.is_empty() {
        return Ok(());
    }
    if !shared.may(May::Mute) {
        return Err(OFF_ON_PC);
    }
    let phase = shared.lock().phase;
    if phase != Phase::Connected {
        return Err(why(phase));
    }
    ask(shared, asks);
    Ok(())
}

/// The volume or mute for this PC of a person in the channel the PC is in, by the id the device got.
/// Needs "Mic and sound" and "Who is in my channel" on; never oneself.
pub(super) fn set_person(
    shared: &Arc<Shared>,
    wire: &str,
    volume: Option<u32>,
    hushed: Option<bool>,
) -> Result<(), &'static str> {
    if !shared.may(May::Mute) || !shared.may(May::Who) {
        return Err(OFF_ON_PC);
    }
    let (phase, user) = {
        let held = shared.lock();
        let user = held
            .voice
            .people
            .iter()
            .find(|person| !person.me && voice::wire_id(&held.salt, &person.key) == wire)
            .map(|person| person.key.clone());
        (held.phase, user)
    };
    if phase != Phase::Connected {
        return Err(why(phase));
    }
    let user = user.ok_or(PERSON_GONE)?;
    ask(shared, voice::person_asks(&user, volume, hushed));
    Ok(())
}

/// Makes the device of this name the PC's mic (or sound output). The name is one of the devices
/// Discord listed; its id is asked of Discord here and never leaves the PC.
pub(super) async fn pick_device(
    shared: &Arc<Shared>,
    mic: bool,
    name: &str,
) -> Result<(), &'static str> {
    if !shared.may(May::Mute) {
        return Err(OFF_ON_PC);
    }
    let phase = shared.lock().phase;
    if phase != Phase::Connected {
        return Err(why(phase));
    }
    let id = {
        let held = shared.lock();
        let sound = held.voice.sound.as_ref().ok_or(DEVICE_GONE)?;
        let list = if mic {
            &sound.mic_devices
        } else {
            &sound.sound_devices
        };
        list.iter()
            .find(|device| device.name == name)
            .map(|device| device.id.clone())
            .ok_or(DEVICE_GONE)?
    };
    let args = if mic {
        json!({"input": {"device_id": id}})
    } else {
        json!({"output": {"device_id": id}})
    };
    let settings = request(shared, "SET_VOICE_SETTINGS", args).await?;
    shared
        .lock()
        .voice
        .apply("VOICE_SETTINGS_UPDATE", &settings);
    shared.bump();
    Ok(())
}

/// Joins the channel with this Discord id. The press is the person's wish, so `force` is set.
pub(super) async fn join(shared: &Arc<Shared>, id: &str) -> Result<(), &'static str> {
    if !shared.may(May::Join) {
        return Err(OFF_ON_PC);
    }
    let phase = shared.lock().phase;
    if phase != Phase::Connected {
        return Err(why(phase));
    }
    if !shared.lock().voice.rows.iter().any(|row| row.id == id) {
        return Err(CHANNEL_GONE);
    }
    request(
        shared,
        "SELECT_VOICE_CHANNEL",
        json!({"channel_id": id, "force": true}),
    )
    .await?;
    refresh_counts(shared);
    Ok(())
}

/// Whether the list may be read now: the connection is up.
pub(super) async fn wait_connected(shared: &Arc<Shared>) -> Result<(), Problem> {
    let phase = shared.lock().phase;
    if phase == Phase::Connected {
        Ok(())
    } else {
        Err(Problem(why(phase)))
    }
}

/// What a question to Discord that gave no code means: 4002 (an unknown command) and no answer
/// in time are a refusal; any other error is the person's no or a wrong app id; a lost door is
/// Closed.
pub(super) fn asked_phase(asked: &Result<Option<Reply>, Lost>) -> Phase {
    match asked {
        Err(Lost) => Phase::Closed,
        Ok(None) | Ok(Some(Reply::Error(4002, _))) => Phase::Refused,
        Ok(Some(Reply::Error(5000, said))) if said.contains("invalid_scope") => Phase::NotOwner,
        Ok(Some(Reply::Error(_, _))) => Phase::SaidNo,
        Ok(Some(Reply::Data(_))) => Phase::NotConnected,
    }
}

/// Takes the next number for a sign-in and keeps its id and secret, with no token; the state is
/// Asking at once. None when they could not be kept.
pub(super) fn begin(shared: &Shared, client_id: &str, secret: &str) -> Option<u64> {
    let mut number = 0;
    let mut salt = String::new();
    let kept = shared.change_kept(true, |stored| {
        number = shared.signing.fetch_add(1, Ordering::SeqCst) + 1;
        stored.client_id = client_id.to_string();
        stored.secret = secret.to_string();
        stored.access.clear();
        stored.refresh.clear();
        stored.ends_ms = 0;
        salt = sign_in::salt_of(stored);
    });
    if !matches!(kept, Ok(true)) {
        shared.set_phase(Phase::NotConnected);
        return None;
    }
    {
        let mut held = shared.lock();
        held.salt = salt;
        held.phase = Phase::Asking;
        held.said.clear();
        held.account.clear();
    }
    shared.bump();
    Some(number)
}

/// Ends the sign-in that runs. Under the store's lock: its token is either dropped, or already
/// kept and the sign-in over.
pub(super) fn cancel(shared: &Shared) {
    let _guard = shared
        .store
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    {
        let mut held = shared.lock();
        if held.phase != Phase::Asking {
            return;
        }
        shared.signing.fetch_add(1, Ordering::SeqCst);
        held.phase = Phase::NotConnected;
    }
    shared.bump();
}

/// Discord's text as the window may show it: no control characters, at most `most` characters.
fn words(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(most)
        .collect()
}

/// Says how the sign-in with this number ended, unless it was cancelled or replaced meanwhile.
fn conclude(shared: &Shared, number: u64, phase: Phase) {
    conclude_said(shared, number, phase, "", None);
}

/// Like `conclude`, and keeps Discord's words and the account's name for the window.
fn conclude_said(shared: &Shared, number: u64, phase: Phase, said: &str, account: Option<&str>) {
    {
        let mut held = shared.lock();
        if shared.signing.load(Ordering::SeqCst) != number {
            return;
        }
        held.phase = phase;
        held.said = words(said, 120);
        held.account = words(account.unwrap_or_default(), 32);
    }
    shared.bump();
}

/// The sign-in: Discord asks the person (up to 120 s); the code becomes tokens, kept on this PC.
/// After every wait it goes on only if its number is still the latest.
pub(super) async fn sign_in(shared: &Arc<Shared>, number: u64, client_id: String, secret: String) {
    let current = || shared.signing.load(Ordering::SeqCst) == number;
    let door = door::open(&shared.doors, &client_id).await;
    if !current() {
        return;
    }
    let Some(mut door) = door else {
        return conclude(shared, number, Phase::Closed);
    };
    let account = door.user.clone();
    let asked = door::call_timed(
        &mut door,
        "AUTHORIZE",
        json!({"client_id": client_id, "scopes": sign_in::SCOPES}),
        "authorize",
        AUTHORIZE_WAIT,
    )
    .await;
    if !current() {
        return;
    }
    let code = match &asked {
        Ok(Some(Reply::Data(data))) => match data["code"].as_str() {
            Some(code) => code.to_string(),
            None => return conclude(shared, number, Phase::NotConnected),
        },
        Ok(Some(Reply::Error(code, said))) => {
            tracing::warn!(code, message = %words(said, 120), "Discord did not authorize the app");
            let phase = asked_phase(&asked);
            return conclude_said(shared, number, phase, said, account.as_deref());
        }
        _ => return conclude(shared, number, asked_phase(&asked)),
    };
    drop(door);
    let tokens = match shared.web.exchange(&client_id, &secret, &code).await {
        Ok(tokens) => tokens,
        Err(WebError::Refused) => return conclude(shared, number, Phase::WrongSecret),
        Err(WebError::NoAnswer) => return conclude(shared, number, Phase::NoInternet),
    };
    let mut taken = false;
    let kept = shared.change_kept(false, |stored| {
        // Looked at and kept under the store's lock, where a cancel takes its number too.
        if current() {
            stored.access = tokens.access.clone();
            stored.refresh = tokens.refresh.clone();
            stored.ends_ms = tokens.ends_ms;
            shared.lock().phase = Phase::NotConnected;
            taken = true;
        }
    });
    if taken && matches!(kept, Ok(true)) {
        shared.bump();
        ensure(shared);
    } else {
        // Cancelled, replaced or disconnected meanwhile: the new token is revoked, not kept.
        let _ = shared.web.revoke(&client_id, &secret, &tokens.access).await;
        conclude(shared, number, Phase::NotConnected);
    }
}

/// Deletes the kept file and revokes the tokens it held, also when the revoke fails. The session
/// ends. The file is read and removed under the store's lock, so no change lands after it.
pub(super) async fn disconnect(shared: &Arc<Shared>) -> std::io::Result<()> {
    let (removed, held) = {
        let _guard = shared
            .store
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let held = sign_in::load(&shared.data_dir);
        let removed = sign_in::remove(&shared.data_dir);
        if removed.is_ok() {
            shared.lock().kept = None;
        }
        (removed, held)
    };
    if let Some(stored) = held
        && stored.has_tokens()
    {
        let _ = shared
            .web
            .revoke(&stored.client_id, &stored.secret, &stored.access)
            .await;
    }
    {
        let mut held = shared.lock();
        held.said.clear();
        held.account.clear();
    }
    shared.reconfigured.notify_waiters();
    shared.set_phase(Phase::NotConnected);
    shared.pictures.clear();
    removed
}
