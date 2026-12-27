//! A device asks the PC's window to show the Connections place (`ShowOnPc`). The window is told
//! once in three seconds per device, with the program that waits; a device without the chats
//! right, an unknown place, or a PC without a window gets an error or nothing. Nothing else changes.

mod common;

use std::sync::mpsc::{TryRecvError, channel};

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use common::{DeviceCreds, HostOptions, PrePairedDevice, authenticate_client, start_harness};
use deck_host::chats::{ChatService, ChatSource, Seen};
use deck_host::show_on_pc::ShowOnPc;
use deck_protocol::{ChatState, PcPlace, PingRequest, Scope, ShowOnPcRequest, request, response};

/// A chat program that answers one list per read, the last one again after the list ends.
struct Reads {
    program: &'static str,
    rounds: Vec<Vec<(&'static str, ChatState)>>,
    round: Mutex<usize>,
}

#[async_trait]
impl ChatSource for Reads {
    fn program(&self) -> &'static str {
        self.program
    }

    fn installed(&self) -> bool {
        true
    }

    async fn read(&self) -> Option<Vec<Seen>> {
        let mut round = self.round.lock().unwrap_or_else(PoisonError::into_inner);
        let index = (*round).min(self.rounds.len().saturating_sub(1));
        *round += 1;
        self.rounds.get(index).map(|chats| {
            chats
                .iter()
                .map(|(key, state)| Seen {
                    key: key.to_string(),
                    title: format!("Chat {key}"),
                    state: Some(*state),
                })
                .collect()
        })
    }

    fn reads_this_pc(&self) -> bool {
        false
    }
}

fn reads(program: &'static str, rounds: Vec<Vec<(&'static str, ChatState)>>) -> Reads {
    Reads {
        program,
        rounds,
        round: Mutex::new(0),
    }
}

/// A PC with the given chats, and a phone with the chats right only.
async fn chats_phone(
    sources: Vec<Reads>,
) -> (
    common::Harness,
    common::TestClient,
    String,
    std::sync::mpsc::Receiver<ShowOnPc>,
) {
    let creds = DeviceCreds::generate();
    let (window, wishes) = channel();
    let sources: Vec<std::sync::Arc<dyn ChatSource>> = sources
        .into_iter()
        .map(|source| std::sync::Arc::new(source) as std::sync::Arc<dyn ChatSource>)
        .collect();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
        }),
        window: Some(window),
        chats: Some(ChatService::new(sources)),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);
    (harness, client, device, wishes)
}

fn show(place: i32) -> request::Body {
    request::Body::ShowOnPc(ShowOnPcRequest { place })
}

#[tokio::test]
async fn a_wish_is_acked_and_the_window_is_told_with_the_program_of_the_chats() {
    let creds = DeviceCreds::generate();
    let (window, wishes) = channel();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
        }),
        window: Some(window),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    let response = client
        .send_request(1, show(PcPlace::ChatsAnswer as i32))
        .await;
    assert!(response.ok, "a wish is acked");
    assert!(matches!(response.result, Some(response::Result::Ack(_))));
    assert_eq!(
        wishes.try_recv().expect("the window is told"),
        ShowOnPc {
            device_id: device,
            place: PcPlace::ChatsAnswer,
            program: "Claude Code",
        }
    );
}

#[tokio::test]
async fn a_device_without_the_chats_right_is_refused_and_the_window_is_not_told() {
    let creds = DeviceCreds::generate();
    let (window, wishes) = channel();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::UsageRead],
        }),
        window: Some(window),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    let response = client
        .send_request(1, show(PcPlace::ChatsAnswer as i32))
        .await;
    assert!(!response.ok);
    assert_eq!(response.error.expect("error").code, "PERMISSION_DENIED");
    assert!(matches!(wishes.try_recv(), Err(TryRecvError::Empty)));
}

#[tokio::test]
async fn a_pc_without_a_window_says_it_cannot_show_one() {
    let creds = DeviceCreds::generate();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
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
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    let response = client
        .send_request(1, show(PcPlace::ChatsAnswer as i32))
        .await;
    assert!(!response.ok);
    let error = response.error.expect("error");
    assert_eq!(error.code, "INTERNAL");
    assert_eq!(error.message, "The PC cannot show its window.");
    assert!(!error.retryable);
}

#[tokio::test]
async fn an_unknown_or_unspecified_place_is_invalid() {
    let creds = DeviceCreds::generate();
    let (window, wishes) = channel();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
        }),
        window: Some(window),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    for place in [PcPlace::Unspecified as i32, 99] {
        let response = client.send_request(1, show(place)).await;
        assert!(!response.ok);
        assert_eq!(response.error.expect("error").code, "INVALID_ARGUMENT");
    }
    assert!(matches!(wishes.try_recv(), Err(TryRecvError::Empty)));
}

#[tokio::test]
async fn a_second_wish_within_three_seconds_is_acked_and_opens_nothing() {
    let creds = DeviceCreds::generate();
    let (window, wishes) = channel();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
        }),
        window: Some(window),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    let first = client
        .send_request(1, show(PcPlace::ChatsAnswer as i32))
        .await;
    let second = client
        .send_request(2, show(PcPlace::ChatsAnswer as i32))
        .await;
    assert!(first.ok && second.ok, "both are acked");
    assert!(matches!(second.result, Some(response::Result::Ack(_))));
    assert!(wishes.try_recv().is_ok(), "the first wish is told");
    assert!(matches!(wishes.try_recv(), Err(TryRecvError::Empty)));
}

#[tokio::test]
async fn an_older_request_is_untouched_by_a_wish() {
    let creds = DeviceCreds::generate();
    let (window, _wishes) = channel();
    let harness = start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::ChatsRead],
        }),
        window: Some(window),
        ..HostOptions::default()
    })
    .await;
    let device = harness
        .pre_paired
        .as_ref()
        .expect("phone")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    assert!(authenticate_client(&mut client, &creds, &device).await.ok);

    assert!(
        client
            .send_request(1, show(PcPlace::ChatsAnswer as i32))
            .await
            .ok
    );
    let pong = client
        .send_request(2, request::Body::Ping(PingRequest { client_time_ms: 7 }))
        .await;
    assert!(pong.ok);
    assert!(matches!(pong.result, Some(response::Result::Pong(_))));
}

#[tokio::test]
async fn a_waiting_opencode_chat_is_the_program_and_working_or_antigravity_chats_do_not_count() {
    let (_harness, mut client, device, wishes) = chats_phone(vec![
        reads("Claude Code", vec![vec![("claude-1", ChatState::Working)]]),
        reads("OpenCode", vec![vec![("open-1", ChatState::NeedsYou)]]),
        reads("Antigravity", vec![vec![("ag-1", ChatState::NeedsYou)]]),
    ])
    .await;

    let response = client
        .send_request(1, show(PcPlace::ChatsAnswer as i32))
        .await;
    assert!(response.ok, "a wish is acked");
    assert_eq!(
        wishes
            .recv_timeout(Duration::from_secs(5))
            .expect("the window is told"),
        ShowOnPc {
            device_id: device,
            place: PcPlace::ChatsAnswer,
            program: "OpenCode",
        }
    );
}

#[tokio::test]
async fn the_chat_that_waited_longest_is_the_program_not_one_that_came_later() {
    let (_harness, mut client, device, wishes) = chats_phone(vec![
        reads(
            "Claude Code",
            vec![
                vec![("claude-1", ChatState::NeedsYou)],
                vec![("claude-1", ChatState::NeedsYou)],
            ],
        ),
        reads(
            "OpenCode",
            vec![vec![], vec![("open-1", ChatState::NeedsYou)]],
        ),
    ])
    .await;

    // Claude Code waits from the first read; OpenCode starts waiting only at the second.
    assert!(
        client
            .send_request(1, show(PcPlace::ChatsAnswer as i32))
            .await
            .ok
    );
    assert!(wishes.recv_timeout(Duration::from_secs(5)).is_ok());
    tokio::time::sleep(deck_host::show_on_pc::WISH_GAP).await;
    assert!(
        client
            .send_request(2, show(PcPlace::ChatsAnswer as i32))
            .await
            .ok
    );
    assert_eq!(
        wishes
            .recv_timeout(Duration::from_secs(5))
            .expect("the window is told"),
        ShowOnPc {
            device_id: device,
            place: PcPlace::ChatsAnswer,
            program: "Claude Code",
        }
    );
}
