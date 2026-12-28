//! OpenCode's asks over the wire: a paired device with both rights watches the asks; a request
//! that OpenCode lists for a working chat is shown to it; its allow is sent once to a pretended
//! `opencode`, and a second answer finds the ask gone. Switched off, nothing is shown.

#![cfg(unix)]

mod common;

use std::fs;
use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_host::chats::Locations;
use deck_protocol::{
    AllowAnswer, AnswerChatRequest, ChatAskList, DenyAnswer, Event, Scope, Stream, WatchRequest,
    answer_chat_request, chat_ask, event, request,
};
use rusqlite::Connection;

/// A pretended `opencode` in its own folder: one working chat, one shell request waiting, and a
/// log of its calls. The real program is never started.
struct Fake {
    dir: tempfile::TempDir,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp folder");
        fs::create_dir_all(dir.path().join("bin")).expect("bin");
        fs::create_dir_all(dir.path().join("home")).expect("home");
        let data = dir.path().display().to_string();
        let script = format!(
            "#!/bin/sh\n\
             D='{data}'\n\
             echo \"$*\" >> \"$D/calls.txt\"\n\
             case \"$1\" in\n\
             service) echo 'listening at http://127.0.0.1:9' ;;\n\
             api)\n\
             case \"$*\" in\n\
             *POST*) exit 0 ;;\n\
             *\"/api/event?\"*) exec sleep 30 ;;\n\
             *\"/api/permission/request?\"*) cat \"$D/permissions.json\" ;;\n\
             *\"/api/form?\"*) echo '{{\"data\":[]}}' ;;\n\
             *\"/message/\"*) cat \"$D/message.json\" ;;\n\
             *\"/permission\"*) cat \"$D/permissions.json\" ;;\n\
             *) exit 1 ;;\n\
             esac ;;\n\
             esac\n\
             exit 0\n"
        );
        let path = dir.path().join("bin").join("opencode");
        fs::write(&path, script).expect("command");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("mode");
        fs::write(
            dir.path().join("permissions.json"),
            "{\"data\":[{\"id\":\"per_1\",\"sessionID\":\"ses-0\",\"action\":\"shell\",\"resources\":[\"cargo test\"],\"source\":{\"type\":\"tool\",\"messageID\":\"msg_1\",\"id\":\"prt_1\"}}]}",
        )
        .expect("list");
        fs::write(
            dir.path().join("message.json"),
            "{\"data\":{\"content\":[{\"type\":\"tool\",\"id\":\"prt_1\",\"name\":\"shell\",\"state\":{\"input\":{\"command\":\"cargo test --workspace\",\"description\":\"Run the tests\"}}}]}}",
        )
        .expect("message");
        let db = dir.path().join("opencode.db");
        let connection = Connection::open(&db).expect("db");
        connection
            .execute_batch(
                "CREATE TABLE session_v2 (id TEXT, title TEXT, time_busy INTEGER, time_idle INTEGER, idle_outcome TEXT, parent_id TEXT, time_archived INTEGER, directory TEXT NOT NULL);
                 INSERT INTO session_v2 VALUES ('ses-0', 'Build', 20, 10, NULL, NULL, NULL, '/work/site');",
            )
            .expect("table");
        Self { dir }
    }

    fn locations(&self) -> Locations {
        Locations {
            command_dirs: vec![self.dir.path().join("bin")],
            home: Some(self.dir.path().join("home")),
            opencode_db: Some(self.dir.path().join("opencode.db").into_os_string()),
            xdg_data_home: None,
        }
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.dir.path().join("calls.txt")).unwrap_or_default()
    }
}

async fn start(scopes: Vec<Scope>) -> (Harness, DeviceCreds, String) {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes,
        }),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    (harness, creds, device)
}

async fn connect(harness: &Harness, creds: &DeviceCreds, device: &str) -> TestClient {
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, device).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

fn watch_asks() -> request::Body {
    request::Body::Watch(WatchRequest {
        stream: Stream::ChatAsks as i32,
    })
}

/// The first list within 10 seconds that has a waiting ask.
async fn until_waiting(client: &mut TestClient) -> Option<ChatAskList> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let event: Event = tokio::time::timeout(remaining, client.recv_event())
            .await
            .ok()?;
        if let Some(event::Body::ChatAsks(list)) = event.body
            && list
                .asks
                .iter()
                .any(|ask| !matches!(ask.kind, Some(chat_ask::Kind::Ended(_))))
        {
            return Some(list);
        }
    }
}

fn error_code(response: &deck_protocol::Response) -> String {
    response
        .error
        .as_ref()
        .map(|e| e.code.clone())
        .unwrap_or_default()
}

fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

#[tokio::test]
async fn a_device_allows_an_opencode_ask_once_and_a_second_answer_finds_it_gone() {
    let fake = Fake::new();
    let (harness, creds, device) = start(vec![Scope::ChatsRead, Scope::ChatsAnswer]).await;
    harness.asks.bind_opencode(fake.locations());
    harness.asks.set_opencode(true);
    let mut client = connect(&harness, &creds, &device).await;
    let ack = client.send_request(1, watch_asks()).await;
    assert!(ack.ok, "watch accepted: {ack:?}");

    let list = until_waiting(&mut client)
        .await
        .expect("the OpenCode ask is shown to the phone");
    let ask = list
        .asks
        .iter()
        .find(|ask| !matches!(ask.kind, Some(chat_ask::Kind::Ended(_))))
        .expect("a waiting ask");
    assert_eq!(ask.source, "OpenCode");
    assert_eq!(ask.title, "Build");
    let Some(chat_ask::Kind::Command(command)) = &ask.kind else {
        panic!("a command ask")
    };
    assert_eq!(command.command, "cargo test --workspace");
    assert!(!ask.deny_only);

    let answered = client
        .send_request(
            2,
            request::Body::AnswerChat(AnswerChatRequest {
                ask_id: ask.id.clone(),
                answer: Some(answer_chat_request::Answer::Allow(AllowAnswer {})),
            }),
        )
        .await;
    assert!(answered.ok, "answer accepted: {answered:?}");
    let calls = fake.calls();
    assert_eq!(count(&calls, "POST"), 1, "calls: {calls}");
    assert!(calls.contains("{\"decision\":\"once\"}"), "calls: {calls}");
    assert!(!calls.contains("always"));

    let again = client
        .send_request(
            3,
            request::Body::AnswerChat(AnswerChatRequest {
                ask_id: ask.id.clone(),
                answer: Some(answer_chat_request::Answer::Deny(DenyAnswer {})),
            }),
        )
        .await;
    assert!(!again.ok);
    assert_eq!(error_code(&again), "ASK_GONE");
    assert_eq!(count(&fake.calls(), "POST"), 1, "nothing is sent twice");
}

#[tokio::test]
async fn with_the_switch_off_no_opencode_ask_is_shown_and_nothing_is_run() {
    let fake = Fake::new();
    let (harness, creds, device) = start(vec![Scope::ChatsRead, Scope::ChatsAnswer]).await;
    harness.asks.bind_opencode(fake.locations());
    let mut client = connect(&harness, &creds, &device).await;
    let ack = client.send_request(1, watch_asks()).await;
    assert!(ack.ok, "watch accepted: {ack:?}");
    // The list is sent at once when a device watches: nothing waits in it.
    let first = client.recv_event().await;
    let Some(event::Body::ChatAsks(list)) = first.body else {
        panic!("the asks list comes first")
    };
    assert!(list.asks.is_empty(), "switched off: nothing waits");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(fake.calls(), "", "no command is run while it is off");
}
