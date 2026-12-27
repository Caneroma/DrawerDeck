//! The asks over the wire: a paired device with both rights watches the asks; the hook of a
//! permission request is shown to it; its allow comes back to the hook. Without the rights, or
//! with a wrong id, a device gets an error and nothing is allowed.

mod common;

use std::time::Duration;

use common::{
    DeviceCreds, Harness, HostOptions, PrePairedDevice, TestClient, authenticate_client,
    start_harness,
};
use deck_protocol::{
    AllowAnswer, AnswerChatRequest, ChatAskList, Event, Scope, Stream, WatchRequest,
    answer_chat_request, chat_ask, event, request,
};

const BODY: &str = r#"{"hook_event_name":"PermissionRequest","tool_name":"Bash","cwd":"/home/u/site","tool_input":{"command":"cargo test","description":"Run the tests"}}"#;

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

/// The first list within `limit` that has a waiting ask.
async fn until_waiting(client: &mut TestClient) -> Option<ChatAskList> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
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

#[tokio::test]
async fn a_device_with_both_rights_answers_an_ask_and_the_hook_gets_the_allow() {
    let (harness, creds, device) = start(vec![Scope::ChatsRead, Scope::ChatsAnswer]).await;
    let mut client = connect(&harness, &creds, &device).await;
    let ack = client.send_request(1, watch_asks()).await;
    assert!(ack.ok, "watch accepted: {ack:?}");

    let (_closed_tx, closed) = tokio::sync::oneshot::channel::<()>();
    let asks = harness.asks.clone();
    let hook = tokio::spawn(async move { asks.ask(BODY.as_bytes().to_vec(), closed).await });

    let list = until_waiting(&mut client)
        .await
        .expect("the ask is shown to the phone");
    let ask = list
        .asks
        .iter()
        .find(|ask| !matches!(ask.kind, Some(chat_ask::Kind::Ended(_))))
        .expect("a waiting ask");
    let Some(chat_ask::Kind::Command(command)) = &ask.kind else {
        panic!("a command ask")
    };
    assert_eq!(command.command, "cargo test");
    assert_eq!(command.says, "Run the tests");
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

    let reply = hook
        .await
        .expect("joined")
        .expect("the hook gets a decision");
    assert!(reply.contains(r#""behavior":"allow""#), "{reply}");
}

#[tokio::test]
async fn watching_the_asks_needs_both_rights() {
    let (harness, creds, device) = start(vec![Scope::ChatsAnswer]).await;
    let mut client = connect(&harness, &creds, &device).await;
    let refused = client.send_request(1, watch_asks()).await;
    assert!(!refused.ok, "{refused:?}");
    assert_eq!(error_code(&refused), "PERMISSION_DENIED");
}

#[tokio::test]
async fn answering_without_the_answer_right_or_with_a_wrong_id_is_refused_and_allows_nothing() {
    let (harness, creds, device) = start(vec![Scope::ChatsRead]).await;
    let mut client = connect(&harness, &creds, &device).await;
    let refused = client
        .send_request(
            1,
            request::Body::AnswerChat(AnswerChatRequest {
                ask_id: "anything".to_string(),
                answer: Some(answer_chat_request::Answer::Allow(AllowAnswer {})),
            }),
        )
        .await;
    assert!(!refused.ok);
    assert_eq!(error_code(&refused), "PERMISSION_DENIED");
}

#[tokio::test]
async fn a_wrong_id_is_an_ask_that_is_gone() {
    let (harness, creds, device) = start(vec![Scope::ChatsRead, Scope::ChatsAnswer]).await;
    let mut client = connect(&harness, &creds, &device).await;
    let gone = client
        .send_request(
            1,
            request::Body::AnswerChat(AnswerChatRequest {
                ask_id: "not-an-ask".to_string(),
                answer: Some(answer_chat_request::Answer::Allow(AllowAnswer {})),
            }),
        )
        .await;
    assert!(!gone.ok);
    assert_eq!(error_code(&gone), "ASK_GONE");
}
