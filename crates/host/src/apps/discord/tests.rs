//! The door against a pretended Discord: a Unix socket in a temp folder, invented answers.

use std::path::Path;

use serde_json::json;
use tokio::net::UnixListener;

use super::door::{self, Door, FRAME, HANDSHAKE, PING, PONG, Reply};

/// Serves one connection: answers the handshake with READY, then runs `script` on the door.
async fn pretend(
    path: &Path,
    script: impl FnOnce(Door) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>
    + Send
    + 'static,
) -> tokio::task::JoinHandle<()> {
    let listener = UnixListener::bind(path).expect("bind");
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("accept");
        let mut door = Door::new(Box::new(stream));
        let hello = door.recv().await.expect("hello");
        assert_eq!(hello.op, HANDSHAKE);
        door.send(
            FRAME,
            &json!({"cmd": "DISPATCH", "evt": "READY", "data": {"v": 1}}),
        )
        .await
        .expect("ready");
        script(door).await;
    })
}

#[test]
fn frame_round_trip_is_little_endian_and_length_checked() {
    let bytes = door::encode(FRAME, &json!({"a": 1}));
    assert_eq!(&bytes[0..4], &1u32.to_le_bytes());
    assert_eq!(&bytes[4..8], &(bytes.len() as u32 - 8).to_le_bytes());
}

#[tokio::test]
async fn an_oversized_frame_is_lost() {
    let mut head = Vec::new();
    head.extend_from_slice(&1u32.to_le_bytes());
    head.extend_from_slice(&((door::MAX_FRAME as u32) + 1).to_le_bytes());
    let mut reader = head.as_slice();
    assert!(door::read_frame(&mut reader).await.is_err());
}

#[tokio::test]
async fn open_finds_the_door_that_answers_the_handshake() {
    let folder = tempfile::tempdir().expect("temp");
    let path = folder.path().join("discord-ipc-1");
    let server = pretend(&path, |mut door| {
        Box::pin(async move {
            let _ = door.recv().await;
        })
    })
    .await;
    let found = door::open(&[folder.path().to_path_buf()], "12345678901234567")
        .await
        .expect("a door");
    drop(found);
    server.abort();
}

#[tokio::test]
async fn ping_is_answered_with_pong_and_call_matches_its_nonce() {
    let folder = tempfile::tempdir().expect("temp");
    let path = folder.path().join("discord-ipc-0");
    let server = pretend(&path, |mut door| {
        Box::pin(async move {
            door.send(PING, &json!("x")).await.expect("ping");
            let request = door.recv().await.expect("request");
            assert_eq!(request.body["nonce"], "7");
            let pong = door.recv().await.expect("pong");
            assert_eq!(pong.op, PONG);
            door.send(
                FRAME,
                &json!({"cmd": "GET_VOICE_SETTINGS", "nonce": "7", "data": {"mute": true}}),
            )
            .await
            .expect("reply");
        })
    })
    .await;
    let mut found = door::open(&[folder.path().to_path_buf()], "12345678901234567")
        .await
        .expect("a door");
    let reply = door::call(&mut found, "GET_VOICE_SETTINGS", json!({}), "7", door::WAIT)
        .await
        .expect("answer");
    assert_eq!(reply, Reply::Data(json!({"mute": true})));
    server.abort();
}

mod sign_in {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::super::sign_in::{self, Stored, Web, WebError};

    const FAKE_SECRET: &str = "fake-secret-0123456789";

    /// A loopback web stand-in: answers one request with `status` and `body`, and gives the
    /// request text back.
    async fn web_once(
        status: &str,
        body: &'static str,
    ) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        let status = status.to_string();
        let task = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("accept");
            let mut seen = Vec::new();
            let mut chunk = [0u8; 1024];
            loop {
                let read = stream.read(&mut chunk).await.expect("read");
                seen.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&seen).to_string();
                if let Some(head_end) = text.find("\r\n\r\n") {
                    let length = text[..head_end]
                        .lines()
                        .find_map(|line| {
                            line.strip_prefix("content-length: ")
                                .or_else(|| line.strip_prefix("Content-Length: "))
                        })
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if seen.len() >= head_end + 4 + length {
                        break;
                    }
                }
                if read == 0 {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.expect("write");
            String::from_utf8_lossy(&seen).to_string()
        });
        (base, task)
    }

    #[test]
    fn ids_and_secrets_are_checked() {
        assert!(sign_in::valid_client_id("12345678901234567"));
        assert!(sign_in::valid_client_id("12345678901234567890"));
        assert!(!sign_in::valid_client_id("1234567890123456"));
        assert!(!sign_in::valid_client_id("1234567890123456a"));
        assert!(sign_in::valid_secret(FAKE_SECRET));
        assert!(!sign_in::valid_secret(""));
        assert!(!sign_in::valid_secret("a\nb"));
    }

    #[test]
    fn debug_never_shows_the_secret_or_tokens() {
        let stored = Stored {
            client_id: "12345678901234567".into(),
            secret: FAKE_SECRET.into(),
            access: "fake-access".into(),
            ..Stored::default()
        };
        let text = format!("{stored:?}");
        assert!(!text.contains(FAKE_SECRET));
        assert!(!text.contains("fake-access"));
        assert!(!text.contains("12345678901234567"));
    }

    #[test]
    fn the_file_round_trips_and_is_owner_only() {
        let dir = tempfile::tempdir().expect("temp");
        let mut stored = Stored {
            client_id: "12345678901234567".into(),
            secret: FAKE_SECRET.into(),
            access: "fake-access".into(),
            refresh: "fake-refresh".into(),
            ends_ms: 5,
            ..Stored::default()
        };
        sign_in::salt_of(&mut stored);
        sign_in::save(dir.path(), &stored).expect("save");
        assert_eq!(sign_in::load(dir.path()), Some(stored.clone()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join(sign_in::FILE_NAME))
                .expect("meta")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        sign_in::remove(dir.path()).expect("remove");
        assert_eq!(sign_in::load(dir.path()), None);
        sign_in::remove(dir.path()).expect("nothing to remove is fine");
    }

    #[test]
    fn a_token_answer_needs_both_tokens() {
        let good = br#"{"access_token":"a","refresh_token":"r","expires_in":3600}"#;
        let tokens = sign_in::tokens_of(good, 1000).expect("tokens");
        assert_eq!(tokens.ends_ms, 1000 + 3_600_000);
        assert!(sign_in::tokens_of(br#"{"access_token":"a","expires_in":3600}"#, 0).is_err());
        assert!(sign_in::tokens_of(b"not json", 0).is_err());
    }

    #[test]
    fn a_token_under_a_day_is_renewed() {
        let stored = Stored {
            ends_ms: 10_000,
            ..Stored::default()
        };
        assert!(stored.renew_due(0));
        assert!(
            !Stored {
                ends_ms: u64::MAX,
                ..Stored::default()
            }
            .renew_due(0)
        );
    }

    #[tokio::test]
    async fn exchange_sends_the_code_and_reads_the_tokens() {
        let (base, task) = web_once(
            "200 OK",
            r#"{"access_token":"fake-a","refresh_token":"fake-r","expires_in":604800}"#,
        )
        .await;
        let tokens = Web::new(&base)
            .exchange("12345678901234567", FAKE_SECRET, "fake-code")
            .await
            .expect("tokens");
        assert_eq!(tokens.access, "fake-a");
        let request = task.await.expect("request");
        assert!(request.starts_with("POST /api/oauth2/token "));
        assert!(request.contains("grant_type=authorization_code"));
        assert!(request.contains("code=fake-code"));
    }

    #[tokio::test]
    async fn a_refused_web_call_is_one_word() {
        let (base, task) = web_once("401 Unauthorized", r#"{"error":"invalid"}"#).await;
        let answer = Web::new(&base)
            .revoke("12345678901234567", FAKE_SECRET, "fake-a")
            .await;
        assert_eq!(answer, Err(WebError::Refused));
        let _ = task.await;
    }

    #[tokio::test]
    async fn a_call_with_no_one_there_is_no_answer() {
        let answer = Web::new("http://127.0.0.1:1")
            .revoke("12345678901234567", FAKE_SECRET, "fake-a")
            .await;
        assert_eq!(answer, Err(WebError::NoAnswer));
    }

    #[tokio::test]
    async fn a_redirect_is_not_followed() {
        let (base, task) = web_once("302 Found", "").await;
        let answer = Web::new(&base)
            .renew("12345678901234567", FAKE_SECRET, "fake-r")
            .await;
        assert_eq!(answer, Err(WebError::NoAnswer));
        let _ = task.await;
    }
}

/// The link against a pretended Discord (a socket in a temp folder) and a pretended web address
/// (loopback). The people and servers are invented.
mod link {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, UnixListener};
    use tokio::sync::Semaphore;

    use super::super::door::{self, FRAME, HANDSHAKE, PING, PONG};
    use super::super::voice::wire_id;
    use super::super::{
        BAD_SECRET, CHANNEL_GONE, DEVICE_GONE, DiscordLink, DiscordState, OFF_ON_PC, PERSON_GONE,
        session, sign_in,
    };
    use crate::alerts::service::AlertService;
    use crate::apps::docker::CHOOSE_ON_PC;
    use crate::apps::{AppLink, AppName, AppSpec, Does};
    use crate::chats::ChatService;
    use crate::connections::store::ConnectionsStore;
    use crate::macros::{MacroRegistry, MacroService, MacroSettings};

    const SECRET: &str = "fake-secret-0123456789";
    const CLIENT: &str = "12345678901234567";
    /// The person in the pretended channel, and her picture before and after she changes it.
    const SAM: &str = "12345678901234567";
    const AVATAR_OLD: &str = "0123456789abcdef0123456789abcdef";
    const AVATAR_NEW: &str = "fedcba9876543210fedcba9876543210";
    /// Set by a test: the pretended Discord then gives Sam her new picture.
    static NEW_AVATAR: AtomicBool = AtomicBool::new(false);
    const DEVICE: &str = "fake-device";

    /// Everything the pretended Discord got, in order.
    type Log = Arc<Mutex<Vec<String>>>;

    /// A pretended Discord on `path`: answers like the app, with invented data. `refuse_auth`
    /// makes every AUTHENTICATE fail.
    fn pretend_discord(
        path: std::path::PathBuf,
        log: Log,
        refuse_auth: bool,
    ) -> tokio::task::JoinHandle<()> {
        let mood = Mood {
            refuse_auth,
            ..Mood::default()
        };
        pretend_moody(path, log, Arc::new(mood))
    }

    /// How the pretended Discord takes things: with `says_no` the first question is refused, and
    /// with a `gate` each question is answered only when the test lets it.
    #[derive(Default)]
    struct Mood {
        refuse_auth: bool,
        says_no: AtomicBool,
        /// The text of that refusal.
        words: String,
        /// The account's name in READY, when there is one.
        user: Option<&'static str>,
        gate: Option<Arc<Semaphore>>,
        /// This many servers of ten voice channels each, instead of the one server; 0 is the one server.
        servers: u32,
        /// Each answer comes this late.
        late: Duration,
        /// With `servers`: server 3 gives no answer, and server 4's channels have new names.
        silent: AtomicBool,
        renamed: AtomicBool,
    }

    /// With `servers`, those servers and their channels; `None` for every other question.
    fn servers_answer(mood: &Mood, cmd: &str, args: &Value) -> Option<(Value, Value)> {
        if mood.servers == 0 {
            return None;
        }
        match cmd {
            "GET_GUILDS" => Some((
                Value::Null,
                json!({"guilds": (1..=mood.servers).map(|g| json!({"id": g.to_string(), "name": format!("Server {g}")})).collect::<Vec<_>>()}),
            )),
            "GET_CHANNELS" => {
                let guild = args["guild_id"].as_str().unwrap_or_default();
                if guild == "3" && mood.silent.load(Ordering::SeqCst) {
                    return Some((json!("ERROR"), json!({"code": 4005, "message": "fake"})));
                }
                let renamed = guild == "4" && mood.renamed.load(Ordering::SeqCst);
                let channels: Vec<Value> = (1..=10)
                    .map(|c| {
                        let name = if renamed {
                            format!("Renamed {c}")
                        } else {
                            format!("Channel {guild}-{c}")
                        };
                        json!({"id": format!("9{guild:0>2}{c:02}"), "name": name, "type": 2})
                    })
                    .collect();
                Some((Value::Null, json!({"channels": channels})))
            }
            _ => None,
        }
    }

    fn pretend_moody(
        path: std::path::PathBuf,
        log: Log,
        mood: Arc<Mood>,
    ) -> tokio::task::JoinHandle<()> {
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(path).expect("bind");
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    return;
                };
                let (log, mood) = (Arc::clone(&log), Arc::clone(&mood));
                tokio::spawn(async move { serve(stream, log, mood).await });
            }
        })
    }

    async fn serve(stream: tokio::net::UnixStream, log: Log, mood: Arc<Mood>) {
        let (mut read, mut write) = tokio::io::split(stream);
        let hello = door::read_frame(&mut read).await.expect("hello");
        assert_eq!(hello.op, HANDSHAKE);
        let data = match mood.user {
            Some(name) => json!({"v": 1, "user": {"username": name}}),
            None => json!({"v": 1}),
        };
        let ready = door::encode(
            FRAME,
            &json!({"cmd": "DISPATCH", "evt": "READY", "data": data}),
        );
        write.write_all(&ready).await.expect("ready");
        while let Ok(frame) = door::read_frame(&mut read).await {
            if frame.op == PING {
                write
                    .write_all(&door::encode(PONG, &frame.body))
                    .await
                    .expect("pong");
                continue;
            }
            let cmd = frame.body["cmd"].as_str().unwrap_or_default().to_string();
            let args = frame.body["args"].clone();
            let nonce = frame.body["nonce"].clone();
            log.lock().unwrap().push(cmd.clone());
            let asks = cmd == "AUTHORIZE";
            if asks && let Some(gate) = &mood.gate {
                gate.acquire().await.expect("gate").forget();
            }
            let no = asks && mood.says_no.swap(false, Ordering::SeqCst);
            let (evt, mut data) = if no {
                (json!("ERROR"), json!({"code": 5000, "message": mood.words}))
            } else if let Some(found) = servers_answer(&mood, &cmd, &args) {
                found
            } else {
                answer(&cmd, &args, mood.refuse_auth)
            };
            // A channel is empty until the person joins it: a look before that sees nobody there.
            let joined = log
                .lock()
                .unwrap()
                .iter()
                .any(|c| c == "SELECT_VOICE_CHANNEL");
            // The Lounge (no button) has two people in it from the start.
            if cmd == "GET_CHANNEL" && args["channel_id"] == "12" {
                data["voice_states"] = json!([{"nick": "Ann"}, {"nick": "Ben"}]);
            } else if cmd == "GET_CHANNEL" && !joined {
                data["voice_states"] = json!([]);
            }
            let reply = json!({"cmd": cmd, "evt": evt, "data": data, "nonce": nonce});
            write
                .write_all(&door::encode(FRAME, &reply))
                .await
                .expect("reply");
            if !mood.late.is_zero() {
                tokio::time::sleep(mood.late).await;
            }
            // The app's own events after a change it made.
            let after = match cmd.as_str() {
                "SET_VOICE_SETTINGS" => Some(
                    json!({"cmd": "DISPATCH", "evt": "VOICE_SETTINGS_UPDATE", "data": args.clone()}),
                ),
                "SELECT_VOICE_CHANNEL" => Some(
                    json!({"cmd": "DISPATCH", "evt": "VOICE_CHANNEL_SELECT", "data": {"channel_id": args["channel_id"], "guild_id": "1"}}),
                ),
                "SET_USER_VOICE_SETTINGS" => Some(
                    json!({"cmd": "DISPATCH", "evt": "VOICE_STATE_UPDATE", "data": {
                    "user": {"id": args["user_id"]}, "nick": "Sam", "volume": args.get("volume"), "mute": args.get("mute"),
                    "voice_state": {"self_mute": false}}}),
                ),
                _ => None,
            };
            if let Some(event) = after {
                write
                    .write_all(&door::encode(FRAME, &event))
                    .await
                    .expect("event");
            }
        }
    }

    fn answer(cmd: &str, args: &Value, refuse_auth: bool) -> (Value, Value) {
        match cmd {
            "AUTHORIZE" => (Value::Null, json!({"code": "fake-code"})),
            "AUTHENTICATE" if refuse_auth || args["access_token"] != "fake-access" => {
                (json!("ERROR"), json!({"code": 4009, "message": "fake"}))
            }
            "AUTHENTICATE" => (
                Value::Null,
                json!({"user": {"id": "900", "username": "fake-me"}}),
            ),
            "GET_VOICE_SETTINGS" => (
                Value::Null,
                json!({
                    "input": {"volume": 62.0, "device_id": "default", "available_devices": [
                        {"id": "default", "name": "Default"}, {"id": "usb-mic", "name": "USB Mic"}]},
                    "output": {"volume": 120.0, "device_id": "default", "available_devices": [
                        {"id": "default", "name": "Default"}]},
                    "mode": {"type": "VOICE_ACTIVITY"},
                    "mute": false,
                    "deaf": false
                }),
            ),
            "GET_SELECTED_VOICE_CHANNEL" => (Value::Null, Value::Null),
            "GET_GUILDS" => (
                Value::Null,
                json!({"guilds": [{"id": "1", "name": "Fake Server"}]}),
            ),
            "GET_CHANNELS" => (
                Value::Null,
                json!({"channels": [{"id": "10", "name": "Gaming", "type": 2}, {"id": "11", "name": "Text", "type": 0}, {"id": "12", "name": "Lounge", "type": 2}]}),
            ),
            // A direct chat (1), a group of direct chats (3), a server's text channel (0), and one
            // Discord says nothing about.
            "GET_CHANNEL" if args["channel_id"] == "20" => (Value::Null, json!({"type": 1})),
            "GET_CHANNEL" if args["channel_id"] == "21" => (Value::Null, json!({"type": 3})),
            "GET_CHANNEL" if args["channel_id"] == "30" => (Value::Null, json!({"type": 0})),
            "GET_CHANNEL" if args["channel_id"] == "40" => {
                (json!("ERROR"), json!({"code": 4005, "message": "fake"}))
            }
            "GET_CHANNEL" => {
                let avatar = if NEW_AVATAR.load(Ordering::SeqCst) {
                    AVATAR_NEW
                } else {
                    AVATAR_OLD
                };
                (
                    Value::Null,
                    json!({"id": args["channel_id"], "name": "Gaming", "guild_id": "1", "voice_states": [
                        {"nick": "Sam", "user": {"id": SAM, "username": "sam", "avatar": avatar}, "voice_state": {"self_mute": false, "mute": false}}
                    ]}),
                )
            }
            "SET_VOICE_SETTINGS"
            | "SET_USER_VOICE_SETTINGS"
            | "SELECT_VOICE_CHANNEL"
            | "SUBSCRIBE"
            | "UNSUBSCRIBE" => (Value::Null, json!({})),
            _ => (json!("ERROR"), json!({"code": 4002, "message": "fake"})),
        }
    }

    /// A pretended web address: the token calls answer with tokens, the revoke with 200 or 500.
    async fn fake_web(revoke_fails: bool) -> String {
        fake_web_seen(revoke_fails, Log::default(), None).await
    }

    /// The same, noting "token" and "revoke" in `log`; with a `gate` a token call is answered
    /// only when the test lets it.
    async fn fake_web_seen(revoke_fails: bool, log: Log, gate: Option<Arc<Semaphore>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("http://{}", listener.local_addr().expect("addr"));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let mut seen = Vec::new();
                let mut chunk = [0u8; 2048];
                while let Ok(read) = stream.read(&mut chunk).await {
                    seen.extend_from_slice(&chunk[..read]);
                    let text = String::from_utf8_lossy(&seen);
                    if read == 0
                        || text.contains("\r\n\r\n")
                            && text.len()
                                >= text.find("\r\n\r\n").unwrap_or(0) + 4 + content_length(&text)
                    {
                        break;
                    }
                }
                let text = String::from_utf8_lossy(&seen).to_string();
                let (status, body) = if text.starts_with("POST /api/oauth2/token/revoke") {
                    log.lock().unwrap().push("revoke".into());
                    if revoke_fails {
                        ("500 Internal Server Error", "{}")
                    } else {
                        ("200 OK", "{}")
                    }
                } else {
                    log.lock().unwrap().push("token".into());
                    if let Some(gate) = &gate {
                        gate.acquire().await.expect("gate").forget();
                    }
                    (
                        "200 OK",
                        r#"{"access_token":"fake-access","refresh_token":"fake-refresh","expires_in":604800}"#,
                    )
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        base
    }

    fn content_length(text: &str) -> usize {
        text.lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .strip_prefix("content-length: ")
                    .map(str::to_string)
            })
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0)
    }

    /// The services of one test: a link, the connections it reads, and the alerts it raises.
    fn setup(dir: &std::path::Path, web: &str) -> (DiscordLink, AlertService) {
        // Never reached by the tests that do not look at pictures.
        setup_pictures(dir, web, "http://127.0.0.1:1")
    }

    fn setup_pictures(
        dir: &std::path::Path,
        web: &str,
        pictures: &str,
    ) -> (DiscordLink, AlertService) {
        let macros = MacroService::new(
            MacroRegistry::from_toml("").expect("empty"),
            MacroSettings::default(),
        );
        let alerts =
            AlertService::start(macros, ChatService::pretend(), ConnectionsStore::load(None));
        alerts
            .connections_store()
            .update(|connections| {
                let discord = connections.get_mut(AppName::Discord.connection());
                discord.on = true;
                discord.devices.push(DEVICE.into());
            })
            .expect("switch on");
        let link = DiscordLink::with_picture_base(
            alerts.connections_store(),
            dir.to_path_buf(),
            alerts.clone(),
            vec![dir.to_path_buf()],
            web,
            pictures,
            Arc::new(|| None),
        );
        (link, alerts)
    }

    /// A pretended picture server: each picture waits until the test lets one through.
    async fn fake_pictures(gate: Arc<Semaphore>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let base = format!("http://{}/avatars", listener.local_addr().expect("addr"));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    return;
                };
                let gate = Arc::clone(&gate);
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let read = stream.read(&mut buf).await.unwrap_or_default();
                    let asked = String::from_utf8_lossy(&buf[..read]).to_string();
                    let picture = if asked.contains(&format!("/{SAM}/{AVATAR_OLD}.png"))
                        || asked.contains(&format!("/{SAM}/{AVATAR_NEW}.png"))
                    {
                        let _ = gate.acquire().await.map(|permit| permit.forget());
                        png()
                    } else {
                        Vec::new()
                    };
                    let head = if picture.is_empty() {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    } else {
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            picture.len()
                        )
                    };
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&picture).await;
                });
            }
        });
        base
    }

    /// A picture of 128 by 128 as PNG.
    fn png() -> Vec<u8> {
        let picture = image::RgbaImage::from_pixel(128, 128, image::Rgba([30, 90, 200, 255]));
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture)
            .write_to(&mut out, image::ImageFormat::Png)
            .expect("png");
        out.into_inner()
    }

    /// Waits until `done` holds, or fails after 10 s.
    async fn until(what: &str, done: impl Fn() -> bool) {
        for _ in 0..200 {
            if done() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("waited too long for: {what}");
    }

    fn spec(does: Does, target: &str) -> AppSpec {
        AppSpec::new(AppName::Discord, does, target).expect("a Discord action")
    }

    #[tokio::test]
    async fn sign_in_connects_and_lists_the_voice_channels() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        assert_eq!(link.client_id().as_deref(), Some(CLIENT));
        assert!(link.has_secret());
        let voice = link.voice_for_device();
        assert_eq!(voice.channels.len(), 2, "text channels are not listed");
        let gaming = voice
            .channels
            .iter()
            .find(|c| c.name == "Gaming")
            .expect("Gaming");
        assert_eq!(gaming.server, "Fake Server");
        assert!(
            !format!("{voice:?}").contains("\"10\""),
            "Discord's own id is never sent"
        );
        assert_eq!(
            gaming.id,
            wire_id(&sign_in::load(dir.path()).expect("file").salt, "10")
        );
        assert!(!format!("{:?}", link.state()).contains(SECRET));
    }

    #[tokio::test]
    async fn every_server_is_listed_and_a_device_gets_twenty_five() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let mood = Arc::new(Mood {
            servers: 15,
            ..Mood::default()
        });
        let _discord = pretend_moody(dir.path().join("discord-ipc-0"), Arc::clone(&log), mood);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        assert_eq!(link.targets(Does::Join).await.expect("list").len(), 150);
        assert_eq!(link.voice_for_device().channels.len(), 25);
        // Only the channels a device sees, and none without a button, are counted.
        let counted = log
            .lock()
            .unwrap()
            .iter()
            .filter(|c| *c == "GET_CHANNEL")
            .count();
        assert_eq!(counted, 25);
        // A channel of the 14th server, with a button, joins.
        link.value(&spec(Does::Join, "91401"));
        link.run(&spec(Does::Join, "91401"), None)
            .await
            .expect("joins");
    }

    #[tokio::test]
    async fn a_server_that_gives_no_answer_keeps_its_channels() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let mood = Arc::new(Mood {
            servers: 15,
            ..Mood::default()
        });
        let _discord = pretend_moody(
            dir.path().join("discord-ipc-0"),
            Arc::clone(&log),
            Arc::clone(&mood),
        );
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("listed", || link.shared.lock().voice.rows.len() == 150).await;
        mood.silent.store(true, Ordering::SeqCst);
        mood.renamed.store(true, Ordering::SeqCst);
        super::super::session::read_names(&link.shared, Duration::ZERO).await;
        let rows = link.shared.lock().voice.rows.clone();
        assert_eq!(rows.len(), 150);
        assert!(
            rows.iter()
                .filter(|r| r.server == "Server 3")
                .all(|r| r.name.starts_with("Channel"))
        );
        assert_eq!(rows.iter().filter(|r| r.server == "Server 3").count(), 10);
        assert!(
            rows.iter()
                .filter(|r| r.server == "Server 4")
                .all(|r| r.name.starts_with("Renamed"))
        );
    }

    #[tokio::test]
    async fn the_list_counts_the_people_of_the_channel_the_person_is_in() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        link.join("10").await.expect("join");
        until("in channel", || {
            link.voice_for_device().state == deck_protocol::VoiceState::InChannel as i32
        })
        .await;
        let people = link.voice_for_device().people.len();
        until("counted", || {
            let voice = link.voice_for_device();
            let here = voice.channels.iter().find(|c| c.name == voice.channel);
            here.is_some_and(|here| here.inside as usize == people)
        })
        .await;
        assert_eq!(link.value(&spec(Does::Join, "10")).value, "You are in");
    }

    #[tokio::test]
    async fn a_picture_comes_after_the_state_and_a_changed_one_keeps_the_old_until_then() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let gate = Arc::new(Semaphore::new(0));
        let pictures = fake_pictures(Arc::clone(&gate)).await;
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup_pictures(dir.path(), &web, &pictures);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        link.join("10").await.expect("join");
        until("a person", || !link.voice_for_device().people.is_empty()).await;
        // The picture waits at the gate: the state has no id yet, and nothing waits for it.
        assert_eq!(link.voice_for_device().people[0].picture, "");
        gate.add_permits(1);
        until("the picture", || {
            !link.voice_for_device().people[0].picture.is_empty()
        })
        .await;
        let old = link.voice_for_device().people[0].picture.clone();
        assert!(link.picture_for(&old).is_some());
        // A changed picture comes in the 30 s round; the old one shows until the new one is kept.
        NEW_AVATAR.store(true, Ordering::SeqCst);
        session::read_counts(&link.shared).await;
        assert_eq!(link.voice_for_device().people[0].picture, old);
        gate.add_permits(1);
        until("the new picture", || {
            link.voice_for_device().people[0].picture != old
        })
        .await;
        NEW_AVATAR.store(false, Ordering::SeqCst);
        assert!(link.picture_for(&old).is_none());
        assert!(
            link.picture_for(&link.voice_for_device().people[0].picture)
                .is_some()
        );
    }

    #[tokio::test]
    async fn a_voice_channel_without_a_button_counts_its_people_at_the_first_look() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("counted", || {
            link.voice_for_device()
                .channels
                .iter()
                .any(|channel| channel.name == "Lounge" && channel.inside == 2)
        })
        .await;
    }

    #[tokio::test]
    async fn mute_and_join_work_and_an_unknown_channel_is_refused() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;

        assert_eq!(link.join("99").await, Err(CHANNEL_GONE));
        link.run(&spec(Does::Mute, ""), None).await.expect("mute");
        until("muted", || {
            link.value(&spec(Does::Mute, "")).value == "Muted"
        })
        .await;
        link.join("10").await.expect("join");
        until("in channel", || {
            link.voice_for_device().state == deck_protocol::VoiceState::InChannel as i32
        })
        .await;
        assert_eq!(link.voice_for_device().channel, "Gaming");
        assert_eq!(link.voice_for_device().people.len(), 1);
        assert!(
            log.lock()
                .unwrap()
                .iter()
                .any(|cmd| cmd == "SELECT_VOICE_CHANNEL")
        );
    }

    #[tokio::test]
    async fn a_refused_token_is_renewed_once_then_its_tokens_go() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let first = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("signed in", || {
            sign_in::load(dir.path()).is_some_and(|s| s.has_tokens())
        })
        .await;
        first.abort();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), true);
        let _watching = link.watch();
        until("refused", || link.state() == DiscordState::NotConnected).await;
        let stored = sign_in::load(dir.path()).expect("the id and secret stay");
        assert!(!stored.has_tokens());
        assert_eq!(stored.client_id, CLIENT);
    }

    #[tokio::test]
    async fn disconnect_deletes_the_file_even_when_the_revoke_fails() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let web = fake_web(true).await;
        let (link, _alerts) = setup(dir.path(), &web);
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("signed in", || {
            sign_in::load(dir.path()).is_some_and(|s| s.has_tokens())
        })
        .await;
        link.disconnect().await.expect("disconnected");
        assert!(sign_in::load(dir.path()).is_none());
        assert!(!dir.path().join(sign_in::FILE_NAME).exists());
        assert_eq!(link.client_id(), None);
        assert!(!link.has_secret());
    }

    #[tokio::test]
    async fn a_closed_discord_is_closed_and_bad_input_is_refused() {
        let dir = tempfile::tempdir().expect("temp");
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        assert_eq!(
            link.sign_in("123", SECRET),
            Err(crate::apps::discord::BAD_CLIENT_ID)
        );
        assert_eq!(
            link.sign_in(CLIENT, ""),
            Err(crate::apps::discord::BAD_SECRET)
        );
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("closed", || link.state() == DiscordState::Closed).await;
        assert!(link.value(&spec(Does::Mute, "")).dimmed);
    }

    /// A kept file with tokens that end at `ends_ms`.
    fn kept(ends_ms: u64) -> sign_in::Stored {
        sign_in::Stored {
            client_id: CLIENT.into(),
            secret: SECRET.into(),
            access: "fake-access".into(),
            refresh: "fake-refresh".into(),
            ends_ms,
            ..Default::default()
        }
    }

    /// Keeps the file as the sign-in does, so the link knows of it.
    fn keep(link: &DiscordLink, stored: sign_in::Stored) {
        link.shared
            .change_kept(true, |kept| *kept = stored)
            .expect("saved");
    }

    fn in_two_hours() -> u64 {
        crate::alerts::service::unix_ms() + 2 * 60 * 60 * 1000
    }

    /// No answer to the renewal of a token that still has time: the connection goes on with it.
    #[tokio::test]
    async fn no_answer_to_a_renewal_goes_on_with_a_token_still_good() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        keep(&link, kept(in_two_hours()));
        let _watching = link.watch();
        until("connected", || link.state() == DiscordState::Connected).await;
        assert!(sign_in::load(dir.path()).expect("kept").has_tokens());
    }

    /// No answer to the renewal of an ended token: the try waits (looking), the tokens stay.
    #[tokio::test]
    async fn no_answer_to_a_renewal_of_an_ended_token_waits_and_keeps_it() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        keep(&link, kept(0));
        let _watching = link.watch();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(link.state(), DiscordState::LookingForIt);
        assert!(sign_in::load(dir.path()).expect("kept").has_tokens());
    }

    /// Alerts alone connect the link: a listed device watches the alerts, and nothing watches
    /// the deck (the link's own look at the alerts is started here, as `new` starts it).
    #[tokio::test]
    async fn alerts_alone_connect_the_link() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Arc::clone(&log), false);
        let (link, alerts) = setup(dir.path(), "http://127.0.0.1:1");
        keep(&link, kept(in_two_hours()));
        crate::apps::discord::session::watch_alerts(Arc::downgrade(&link.shared));
        let _alerts_watch = alerts.watch(
            DEVICE,
            crate::alerts::service::Rights {
                chats: false,
                buttons: false,
            },
        );
        until("connected", || link.state() == DiscordState::Connected).await;
    }

    /// A sign-in outcome that Discord refused stays on the window until the next sign-in: a
    /// watcher does not start a try over it.
    #[tokio::test]
    async fn a_refused_sign_in_is_not_tried_again_by_a_watcher() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        link.shared.set_phase(super::super::Phase::SaidNo);
        let _watching = link.watch();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(link.state(), DiscordState::SaidNo);
    }

    /// A change that lands after a disconnect (a renewal whose answer came late, a channel
    /// remembered) keeps nothing: the removed file is not made again.
    #[tokio::test]
    async fn a_change_after_a_disconnect_keeps_nothing() {
        let dir = tempfile::tempdir().expect("temp");
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        sign_in::save(dir.path(), &kept(in_two_hours())).expect("saved");
        link.disconnect().await.expect("disconnected");
        let late = link
            .shared
            .change_kept(false, |stored| stored.access = "fake-late".into());
        assert!(!late.expect("no error"));
        assert!(sign_in::load(dir.path()).is_none());
    }

    /// A link that is signed in and connected to the pretended Discord.
    async fn connected(
        dir: &std::path::Path,
        log: &Log,
    ) -> (
        DiscordLink,
        AlertService,
        crate::watchers::WatcherGuard,
        tokio::task::JoinHandle<()>,
    ) {
        let discord = pretend_discord(dir.join("discord-ipc-0"), Arc::clone(log), false);
        let web = fake_web(false).await;
        let (link, alerts) = setup(dir, &web);
        let watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        until("listed", || !link.voice_for_device().channels.is_empty()).await;
        (link, alerts, watching, discord)
    }

    fn choose(alerts: &AlertService, name: &str, on: bool) {
        alerts
            .set_choice(AppName::Discord.connection(), name, on)
            .expect("chosen");
    }

    fn sent(log: &Log, wanted: &str) -> usize {
        log.lock()
            .unwrap()
            .iter()
            .filter(|cmd| *cmd == wanted)
            .count()
    }

    fn off_on_pc(value: &deck_protocol::InfoValue) -> bool {
        value.dimmed && value.value == "Off on the PC"
    }

    #[tokio::test]
    async fn mute_switched_off_refuses_it_and_says_so() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        link.set_voice(Some(true), Some(true), false)
            .await
            .expect("muted");
        until("muted", || link.voice_for_device().muted).await;
        let asked = sent(&log, "SET_VOICE_SETTINGS");

        choose(&alerts, "mute", false);
        let voice = link.voice_for_device();
        assert!(!voice.muted && !voice.deafened);
        assert!(voice.mute_off);
        assert!(!voice.join_off);
        assert_eq!(
            link.set_voice(Some(true), None, false).await,
            Err(OFF_ON_PC)
        );
        assert_eq!(
            link.set_voice(None, Some(true), false).await,
            Err(OFF_ON_PC)
        );
        for does in [Does::Mute, Does::Deafen] {
            assert_eq!(link.run(&spec(does, ""), None).await, Err(OFF_ON_PC));
            assert!(off_on_pc(&link.value(&spec(does, ""))), "{does:?}");
        }
        assert_eq!(sent(&log, "SET_VOICE_SETTINGS"), asked, "nothing asked");
        link.join("10").await.expect("join is another choice");
    }

    #[tokio::test]
    async fn sound_moves_end_at_the_last_value_and_switched_off_refuses() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        for level in 0..60 {
            link.set_sound(Some(level), Some(level * 2), None)
                .expect("asked");
        }
        until("the last mic level", || {
            link.voice_for_device()
                .sound
                .is_some_and(|s| s.mic_level == 59 && s.sound_level == 118)
        })
        .await;
        assert!(
            sent(&log, "SET_VOICE_SETTINGS") < 60,
            "a burst is not sent one by one"
        );
        link.set_sound(None, None, Some(true)).expect("switches");
        until("the switches", || {
            link.voice_for_device()
                .sound
                .is_some_and(|s| s.push_to_talk)
        })
        .await;
        choose(&alerts, "mute", false);
        assert_eq!(link.set_sound(Some(5), None, None), Err(OFF_ON_PC));
        assert!(
            link.voice_for_device().sound.is_none(),
            "not sent while switched off"
        );
    }

    #[tokio::test]
    async fn the_device_buttons_pick_a_device_and_the_switches_and_levels_follow_discord() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, _alerts, _watching, _discord) = connected(dir.path(), &log).await;
        until("the settings", || link.voice_for_device().sound.is_some()).await;
        let devices = AppSpec::new(AppName::Discord, Does::MicDevice, "")
            .expect("spec")
            .with_targets(vec!["Default".into(), "USB Mic".into()])
            .expect("two names");
        assert_eq!(link.chosen(&devices).as_deref(), Some("Default"));
        let listed = link.targets(Does::MicDevice).await.expect("listed");
        assert_eq!(
            listed.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["Default", "USB Mic"]
        );
        assert_eq!(link.run(&devices, Some("Headset")).await, Err(DEVICE_GONE));
        link.run(&devices, Some("USB Mic")).await.expect("picked");
        until("the USB mic", || {
            link.chosen(&devices).as_deref() == Some("USB Mic")
        })
        .await;
        // A device the button does not choose keeps its name here: "Another mic" stands instead.
        assert_eq!(link.value(&devices).value, "USB Mic");
        let other_mic = AppSpec::new(AppName::Discord, Does::MicDevice, "")
            .expect("spec")
            .with_targets(vec!["Default".into(), "Headset".into()])
            .expect("two names");
        assert_eq!(link.value(&other_mic).value, "Another mic");
        let speakers = AppSpec::new(AppName::Discord, Does::SoundDevice, "")
            .expect("spec")
            .with_targets(vec!["Speakers".into(), "Headset".into()])
            .expect("two names");
        assert_eq!(link.value(&speakers).value, "Another headset");

        let push = spec(Does::PushToTalk, "");
        assert_eq!(link.value(&push).value, "Voice Activity");
        assert_eq!(link.value(&spec(Does::Mute, "")).value, "Mic on");
        assert_eq!(link.value(&spec(Does::Deafen, "")).value, "Sound on");

        link.set_level(&spec(Does::MicLevel, ""), 0.5)
            .await
            .expect("level");
        until("mic at 50", || {
            link.level(&spec(Does::MicLevel, "")) == Some(0.5)
        })
        .await;
        assert_eq!(link.value(&spec(Does::MicLevel, "")).value, "50%");
        assert_eq!(link.level(&spec(Does::SoundLevel, "")), Some(0.6));
        assert_eq!(
            link.set_level(&spec(Does::Mute, ""), 0.5).await,
            Err("This button is not a level.")
        );
    }

    #[tokio::test]
    async fn a_person_volume_and_hush_follow_discords_event_and_a_stranger_is_refused() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        link.join("10").await.expect("join");
        until("Sam is in the channel", || {
            link.voice_for_device().people.iter().any(|p| !p.me)
        })
        .await;
        let sam = link
            .voice_for_device()
            .people
            .into_iter()
            .find(|p| !p.me)
            .expect("Sam is in the channel")
            .id;
        assert_eq!(sam.len(), 16, "the device gets the PC's own id");
        assert!(!sam.contains(SAM), "never Discord's id");
        link.set_person(&sam, Some(150), None).expect("asked");
        until("Sam's volume", || {
            link.voice_for_device()
                .people
                .iter()
                .any(|p| !p.me && p.volume == 150)
        })
        .await;
        link.set_person(&sam, None, Some(true)).expect("asked");
        until("Sam hushed", || {
            link.voice_for_device()
                .people
                .iter()
                .any(|p| !p.me && p.hushed)
        })
        .await;
        assert_eq!(
            link.set_person("0000000000000000", Some(1), None),
            Err(PERSON_GONE)
        );
        assert_eq!(
            link.set_person("", Some(1), None),
            Err(PERSON_GONE),
            "never oneself"
        );
        choose(&alerts, "who", false);
        assert_eq!(link.set_person(&sam, Some(1), None), Err(OFF_ON_PC));
    }

    #[tokio::test]
    async fn join_switched_off_refuses_join_and_leave_and_lists_nothing() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;

        choose(&alerts, "join", false);
        assert!(link.voice_for_device().channels.is_empty());
        assert!(link.voice_for_device().join_off);
        assert!(!link.voice_for_device().mute_off);
        assert_eq!(link.join("10").await, Err(OFF_ON_PC));
        assert_eq!(link.set_voice(None, None, true).await, Err(OFF_ON_PC));
        for (does, target) in [(Does::Join, "10"), (Does::Leave, "")] {
            assert_eq!(link.run(&spec(does, target), None).await, Err(OFF_ON_PC));
            assert!(off_on_pc(&link.value(&spec(does, target))), "{does:?}");
        }
        assert_eq!(sent(&log, "SELECT_VOICE_CHANNEL"), 0, "nothing asked");
        link.set_voice(Some(true), None, false)
            .await
            .expect("mute is another choice");
    }

    #[tokio::test]
    async fn who_switched_off_names_and_counts_nobody() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        link.join("10").await.expect("join");
        until("in the channel", || {
            link.voice_for_device().people.len() == 1
        })
        .await;
        until("counted", || {
            link.voice_for_device().channels[0].inside == 1
        })
        .await;
        assert!(!link.voice_for_device().people_hidden);

        let mut changes = link.changed();
        changes.borrow_and_update();
        choose(&alerts, "who", false);
        tokio::time::timeout(Duration::from_secs(2), changes.changed())
            .await
            .expect("the devices are told at once")
            .expect("link");
        let voice = link.voice_for_device();
        assert!(voice.people.is_empty());
        assert!(
            voice.people_hidden,
            "the devices are told nothing is counted"
        );
        assert_eq!(voice.channels[0].inside, 0);
        assert_eq!(voice.channels[0].name, "Gaming");
        assert_eq!(voice.channel, "Gaming");
        let button = link.value(&spec(Does::Join, "10"));
        assert_eq!(
            (button.label.as_str(), button.value.as_str(), button.lit),
            ("", "", true)
        );
    }

    #[tokio::test]
    async fn own_names_are_not_sent_and_join_says_who_is_in() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, _alerts, _watching, _discord) = connected(dir.path(), &log).await;
        for (does, label) in [
            (Does::Mute, "Mute"),
            (Does::Deafen, "Deafen"),
            (Does::Leave, ""),
        ] {
            assert_eq!(link.value(&spec(does, "")).label, label, "{does:?}");
        }
        let before = link.value(&spec(Does::Join, "10"));
        assert_eq!((before.label.as_str(), before.lit), ("", false));
        assert!(before.value.ends_with("inside"), "{}", before.value);

        link.join("10").await.expect("join");
        until("lit", || link.value(&spec(Does::Join, "10")).lit).await;
        let after = link.value(&spec(Does::Join, "10"));
        assert_eq!(
            (after.label.as_str(), after.value.as_str()),
            ("", "You are in")
        );

        assert_eq!(crate::apps::discord::join_word(false, 0), "Nobody inside");
        assert_eq!(crate::apps::discord::join_word(false, 3), "3 inside");
        assert_eq!(crate::apps::discord::join_word(true, 1), "You are in");
        assert_eq!(crate::apps::discord::join_word(true, 4), "You are in");
    }

    /// A message of Sam in this channel.
    fn message(id: u32, channel: &str, content: &str) -> Value {
        json!({"channel_id": channel, "message": {
            "id": id.to_string(), "content": content,
            "author": {"id": "501", "global_name": "Sam"},
        }})
    }

    fn alerts_shown(alerts: &AlertService) -> Vec<String> {
        let rights = crate::alerts::service::Rights {
            chats: false,
            buttons: false,
        };
        let mut names: Vec<String> = alerts
            .visible(DEVICE, rights)
            .into_iter()
            .map(|alert| alert.name)
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn mention_switched_off_brings_no_alert_for_a_mention() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        choose(&alerts, "dm", true);
        choose(&alerts, "mention", false);
        session::notice(&link.shared, &message(1, "30", "hi <@900>")).await;
        session::notice(&link.shared, &message(2, "20", "hi <@!900>")).await;
        assert_eq!(alerts_shown(&alerts), Vec::<String>::new());
        choose(&alerts, "mention", true);
        session::notice(&link.shared, &message(3, "30", "hi <@900>")).await;
        assert_eq!(alerts_shown(&alerts), ["Sam mentioned you"]);
    }

    #[tokio::test]
    async fn only_a_direct_message_is_told_and_only_when_switched_on() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let (link, alerts, _watching, _discord) = connected(dir.path(), &log).await;
        // Off at first.
        session::notice(&link.shared, &message(1, "20", "hi")).await;
        assert_eq!(alerts_shown(&alerts), Vec::<String>::new());

        choose(&alerts, "dm", true);
        // A server's channel, and one Discord says nothing about.
        session::notice(&link.shared, &message(2, "30", "hi")).await;
        session::notice(&link.shared, &message(3, "40", "hi")).await;
        assert_eq!(alerts_shown(&alerts), Vec::<String>::new());
        session::notice(&link.shared, &message(4, "20", "hi")).await;
        session::notice(&link.shared, &message(5, "21", "hi")).await;
        assert_eq!(
            alerts_shown(&alerts),
            ["Message from Sam", "Message from Sam"]
        );
    }

    /// Long enough for an answer that was let go to arrive.
    async fn settle() {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    fn gate() -> Arc<Semaphore> {
        Arc::new(Semaphore::new(0))
    }

    fn no_token(dir: &std::path::Path) -> bool {
        sign_in::load(dir).is_some_and(|stored| !stored.has_tokens())
    }

    /// Discord said no; the person adds themselves as tester and tries again. The window no
    /// longer has the secret: the kept one is used.
    #[tokio::test]
    async fn try_again_signs_in_with_the_kept_secret() {
        let dir = tempfile::tempdir().expect("temp");
        let mood = Mood {
            says_no: AtomicBool::new(true),
            ..Mood::default()
        };
        let _discord = pretend_moody(
            dir.path().join("discord-ipc-0"),
            Log::default(),
            Arc::new(mood),
        );
        let (link, _alerts) = setup(dir.path(), &fake_web(false).await);
        assert_eq!(link.sign_in_again(CLIENT), Err(BAD_SECRET), "none kept");
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("said no", || link.state() == DiscordState::SaidNo).await;
        assert!(link.has_secret() && !link.is_linked());
        link.sign_in_again(CLIENT).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
    }

    /// Signs in against a pretended Discord that refuses the question with `words`, and waits
    /// until the window's state is `want`.
    async fn refused_with(
        dir: &std::path::Path,
        words: &str,
        user: Option<&'static str>,
        want: DiscordState,
    ) -> (DiscordLink, AlertService, tokio::task::JoinHandle<()>) {
        let mood = Mood {
            says_no: AtomicBool::new(true),
            words: words.to_string(),
            user,
            ..Mood::default()
        };
        let discord = pretend_moody(dir.join("discord-ipc-0"), Log::default(), Arc::new(mood));
        let (link, alerts) = setup(dir, &fake_web(false).await);
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("refused", || link.state() == want).await;
        (link, alerts, discord)
    }

    #[tokio::test]
    async fn an_owner_only_refusal_names_the_account_and_says_not_owner() {
        let dir = tempfile::tempdir().expect("temp");
        let words = "OAuth2 Error: invalid_scope: fake";
        let (link, _alerts, _discord) =
            refused_with(dir.path(), words, Some("river"), DiscordState::NotOwner).await;
        assert_eq!(link.account(), "river");
        assert_eq!(link.said(), words);
    }

    #[tokio::test]
    async fn an_owner_only_refusal_without_a_name_keeps_no_account() {
        let dir = tempfile::tempdir().expect("temp");
        let words = "OAuth2 Error: invalid_scope: fake";
        let (link, _alerts, _discord) =
            refused_with(dir.path(), words, None, DiscordState::NotOwner).await;
        assert_eq!(link.account(), "");
        assert_eq!(link.said(), words);
    }

    #[tokio::test]
    async fn another_refusal_keeps_its_words_and_says_no() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts, _discord) = refused_with(
            dir.path(),
            "fake words",
            Some("river"),
            DiscordState::SaidNo,
        )
        .await;
        assert_eq!(link.said(), "fake words");
    }

    #[tokio::test]
    async fn the_words_lose_control_characters_and_stop_at_120() {
        let dir = tempfile::tempdir().expect("temp");
        let words = format!("bad\u{7}\n{}", "a".repeat(500));
        let (link, _alerts, _discord) =
            refused_with(dir.path(), &words, None, DiscordState::SaidNo).await;
        let said = link.said();
        assert_eq!(said.chars().count(), 120);
        assert!(said.starts_with("bad") && !said.chars().any(char::is_control));
    }

    #[tokio::test]
    async fn a_new_try_clears_the_old_reason() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts, _discord) = refused_with(
            dir.path(),
            "fake words",
            Some("river"),
            DiscordState::SaidNo,
        )
        .await;
        link.sign_in(CLIENT, SECRET).expect("starts");
        assert_eq!(link.said(), "");
        assert_eq!(link.account(), "");
    }

    #[tokio::test]
    async fn a_yes_after_cancel_is_dropped() {
        let dir = tempfile::tempdir().expect("temp");
        let (log, web_log, gate) = (Log::default(), Log::default(), gate());
        let mood = Mood {
            gate: Some(Arc::clone(&gate)),
            ..Mood::default()
        };
        let _discord = pretend_moody(
            dir.path().join("discord-ipc-0"),
            Arc::clone(&log),
            Arc::new(mood),
        );
        let web = fake_web_seen(false, Arc::clone(&web_log), None).await;
        let (link, _alerts) = setup(dir.path(), &web);
        link.sign_in(CLIENT, SECRET).expect("starts");
        assert_eq!(link.state(), DiscordState::Asking, "at once");
        until("asked", || sent(&log, "AUTHORIZE") == 1).await;
        link.cancel_sign_in();
        assert_eq!(link.state(), DiscordState::NotConnected);
        gate.add_permits(1);
        settle().await;
        assert_eq!(link.state(), DiscordState::NotConnected);
        assert_eq!(sent(&web_log, "token"), 0, "the code is not exchanged");
        assert!(no_token(dir.path()), "the id and secret stay, no token");
        assert!(link.has_secret());
    }

    #[tokio::test]
    async fn a_token_that_comes_after_cancel_is_revoked() {
        let dir = tempfile::tempdir().expect("temp");
        let (web_log, gate) = (Log::default(), gate());
        let _discord = pretend_discord(dir.path().join("discord-ipc-0"), Log::default(), false);
        let web = fake_web_seen(false, Arc::clone(&web_log), Some(Arc::clone(&gate))).await;
        let (link, _alerts) = setup(dir.path(), &web);
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("exchanging", || sent(&web_log, "token") == 1).await;
        link.cancel_sign_in();
        gate.add_permits(1);
        until("revoked", || sent(&web_log, "revoke") == 1).await;
        assert!(no_token(dir.path()));
        assert!(!link.is_linked());
        assert_eq!(link.state(), DiscordState::NotConnected);
    }

    #[tokio::test]
    async fn a_second_connect_replaces_the_first() {
        let dir = tempfile::tempdir().expect("temp");
        let (log, web_log, gate) = (Log::default(), Log::default(), gate());
        let mood = Mood {
            gate: Some(Arc::clone(&gate)),
            ..Mood::default()
        };
        let _discord = pretend_moody(
            dir.path().join("discord-ipc-0"),
            Arc::clone(&log),
            Arc::new(mood),
        );
        let web = fake_web_seen(false, Arc::clone(&web_log), None).await;
        let (link, _alerts) = setup(dir.path(), &web);
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("asked", || sent(&log, "AUTHORIZE") == 1).await;
        link.sign_in_again(CLIENT).expect("starts");
        until("asked again", || sent(&log, "AUTHORIZE") == 2).await;
        gate.add_permits(2);
        until("signed in", || link.is_linked()).await;
        settle().await;
        assert_eq!(sent(&web_log, "token"), 1);
    }

    /// The window watches the link while its row is open: a sign-in that waits is left alone.
    #[tokio::test]
    async fn a_watcher_leaves_a_waiting_sign_in_alone() {
        let dir = tempfile::tempdir().expect("temp");
        let mood = Mood {
            gate: Some(gate()),
            ..Mood::default()
        };
        let _discord = pretend_moody(
            dir.path().join("discord-ipc-0"),
            Log::default(),
            Arc::new(mood),
        );
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        link.sign_in(CLIENT, SECRET).expect("starts");
        let _watching = link.watch();
        settle().await;
        assert_eq!(link.state(), DiscordState::Asking);
    }

    /// The window asks at every frame: with no sign-in kept nothing starts and nothing changes.
    #[tokio::test]
    async fn without_a_sign_in_a_watcher_starts_nothing() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        let mut changes = link.changed();
        changes.borrow_and_update();
        let _watching = link.watch();
        assert_eq!(link.state(), DiscordState::NotConnected);
        assert_eq!(
            link.voice_for_device().state,
            deck_protocol::VoiceState::NotConnected as i32
        );
        settle().await;
        assert!(!changes.has_changed().expect("link"));
    }

    #[tokio::test]
    async fn the_window_is_answered_without_reading_the_file() {
        let dir = tempfile::tempdir().expect("temp");
        sign_in::save(dir.path(), &kept(in_two_hours())).expect("saved");
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        std::fs::remove_file(dir.path().join(sign_in::FILE_NAME)).expect("removed");
        assert_eq!(link.client_id().as_deref(), Some(CLIENT));
        assert!(link.has_secret() && link.is_linked());
    }

    /// A deck file saved without names leaves the channel's button without its channel.
    #[tokio::test]
    async fn a_join_button_without_its_channel_says_to_choose_it_on_the_pc() {
        let dir = tempfile::tempdir().expect("temp");
        let (link, _alerts) = setup(dir.path(), "http://127.0.0.1:1");
        let button = link.value(&spec(Does::Join, ""));
        assert_eq!(button.line, CHOOSE_ON_PC);
        assert!(button.dimmed);
        assert_eq!(button.kind, deck_protocol::InfoKind::Old as i32);
        assert_eq!(
            link.run(&spec(Does::Join, ""), None).await,
            Err(CHOOSE_ON_PC)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn sixty_slow_servers_are_all_read_and_none_is_asked_twice() {
        let dir = tempfile::tempdir().expect("temp");
        let log: Log = Arc::default();
        let mood = Arc::new(Mood {
            servers: 60,
            late: Duration::from_millis(200),
            ..Mood::default()
        });
        let _discord = pretend_moody(dir.path().join("discord-ipc-0"), Arc::clone(&log), mood);
        let web = fake_web(false).await;
        let (link, _alerts) = setup(dir.path(), &web);
        let _watching = link.watch();
        link.sign_in(CLIENT, SECRET).expect("starts");
        until("connected", || link.state() == DiscordState::Connected).await;
        // The window stops waiting after NAMES_WAIT and gets the channels read so far.
        let started = tokio::time::Instant::now();
        let early = link.targets(Does::Join).await.expect("list");
        assert!(started.elapsed() <= session::NAMES_WAIT);
        assert!(!early.is_empty() && early.len() < 600, "{}", early.len());
        // The reading goes on in its own task and lists all sixty servers.
        until("all read", || link.shared.lock().voice.rows.len() == 600).await;
        let rows = link.shared.lock().voice.rows.clone();
        for server in 1..=60 {
            let name = format!("Server {server}");
            assert_eq!(
                rows.iter().filter(|r| r.server == name).count(),
                10,
                "{name}"
            );
        }
        let asked = |cmd: &str| log.lock().unwrap().iter().filter(|c| *c == cmd).count();
        assert_eq!(asked("GET_GUILDS"), 1);
        assert_eq!(asked("GET_CHANNELS"), 60);
    }
}

/// What Discord's answer to AUTHORIZE says when there is no code.
#[test]
fn an_authorize_answer_says_why_it_failed() {
    use super::Phase;
    use super::door::Lost;
    use super::session::asked_phase;
    let scope = "OAuth2 Error: invalid_scope: x";
    assert_eq!(
        asked_phase(&Ok(Some(Reply::Error(4002, String::new())))),
        Phase::Refused
    );
    assert_eq!(asked_phase(&Ok(None)), Phase::Refused);
    assert_eq!(
        asked_phase(&Ok(Some(Reply::Error(5000, scope.into())))),
        Phase::NotOwner
    );
    assert_eq!(
        asked_phase(&Ok(Some(Reply::Error(5000, "fake".into())))),
        Phase::SaidNo
    );
    assert_eq!(asked_phase(&Err(Lost)), Phase::Closed);
    assert_eq!(
        asked_phase(&Ok(Some(Reply::Data(json!({}))))),
        Phase::NotConnected
    );
}

mod device_names {
    use super::super::{device_name, shown_device, voice};
    use crate::apps::{AppName, AppSpec, Does};

    #[test]
    fn the_device_in_use_is_found_by_its_id_or_else_by_its_name() {
        let device = |id: &str, name: &str| voice::Device {
            id: id.into(),
            name: name.into(),
        };
        let mut voice = voice::Voice {
            sound: Some(voice::Sound {
                sound_device: "Speakers".into(),
                sound_devices: vec![device("out-1", "Speakers")],
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            device_name(&voice, Does::SoundDevice).as_deref(),
            Some("Speakers")
        );
        voice.sound.as_mut().expect("sound").sound_device = "out-1".into();
        assert_eq!(
            device_name(&voice, Does::SoundDevice).as_deref(),
            Some("Speakers")
        );
    }

    #[test]
    fn a_device_in_use_that_discord_does_not_list_shows_no_name_and_no_choice_is_lit() {
        let mut voice = voice::Voice {
            sound: Some(voice::Sound {
                mic_device: "gone".into(),
                mic_devices: vec![voice::Device {
                    id: "usb-mic".into(),
                    name: "USB Mic".into(),
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let spec = AppSpec::new(AppName::Discord, Does::MicDevice, "USB Mic").expect("spec");
        assert_eq!(device_name(&voice, Does::MicDevice), None);
        assert_eq!(shown_device(&voice, &spec).as_deref(), Some(""));
        voice.sound = None;
        assert_eq!(
            shown_device(&voice, &spec),
            None,
            "no settings known: greyed"
        );
    }
}
