//! The deck that follows a program: which one is in front, and the front stream over the wire.
//! The programs are named as the programs list writes them; the pretended PC has one in front.
mod common;

use std::time::Duration;

use common::{
    DeviceCreds, HostOptions, PrePairedDevice, TestClient, authenticate_client, start_harness,
};
use deck_host::follow::{self, Front};
use deck_protocol::{DeckProgram, Event, MacroList, Scope, Stream, WatchRequest, event, request};

const OBS: &str = "OBS Studio";

fn follows() -> Vec<DeckProgram> {
    vec![DeckProgram {
        deck: "obs".into(),
        program: OBS.into(),
    }]
}

fn obs_followed() -> Front {
    Front::Followed(DeckProgram {
        deck: "obs".into(),
        program: OBS.into(),
    })
}

async fn paired(harness: &common::Harness, creds: &DeviceCreds) -> TestClient {
    let device_id = harness
        .pre_paired
        .as_ref()
        .expect("pre-paired device")
        .device_id
        .clone();
    let mut client = harness.connect().await;
    let auth = authenticate_client(&mut client, creds, &device_id).await;
    assert!(auth.ok, "auth failed: {}", auth.reason);
    client
}

fn harness_for(
    creds: &DeviceCreds,
) -> impl std::future::Future<Output = common::Harness> + use<'_> {
    start_harness(HostOptions {
        pre_paired: Some(PrePairedDevice {
            name: "Front Phone".to_string(),
            public_key_der: creds.public_key_der.clone(),
            scopes: vec![Scope::MacrosRead],
        }),
        ..HostOptions::default()
    })
}

/// The first macro list of a connection that carries a deck, within a few seconds, if any.
async fn deck_programs_seen(client: &mut TestClient) -> Vec<DeckProgram> {
    for _ in 0..10 {
        if let Some(Event {
            body: Some(event::Body::MacroList(MacroList { deck_programs, .. })),
        }) = client.event_within(Duration::from_millis(500)).await
            && !deck_programs.is_empty()
        {
            return deck_programs;
        }
    }
    Vec::new()
}

async fn the_pretended_front_program_is_found_by_its_name() {
    follow::pretend_front(Some(OBS.to_string()));
    assert!(follow::front_known());
    assert_eq!(follow::front_now(&follows()).await, obs_followed());

    follow::pretend_front(Some("Firefox".to_string()));
    assert_eq!(follow::front_now(&follows()).await, Front::Other);

    follow::pretend_front(None);
    assert_eq!(follow::front_now(&[]).await, Front::Other);
}

async fn the_front_stream_sends_the_deck_and_its_program_name() {
    follow::pretend_front(Some(OBS.to_string()));
    let creds = DeviceCreds::generate();
    let harness = harness_for(&creds).await;
    harness.layout.set_follow("obs", OBS).expect("saved");
    let mut client = paired(&harness, &creds).await;
    let ack = client
        .send_request(
            1,
            request::Body::Watch(WatchRequest {
                stream: Stream::Front as i32,
            }),
        )
        .await;
    assert!(ack.ok, "{ack:?}");
    match client.recv_event().await.body {
        Some(event::Body::Front(front)) => {
            assert_eq!(front.deck, "obs");
            assert_eq!(front.program, OBS);
        }
        other => panic!("expected the front deck, got {other:?}"),
    }
    follow::pretend_front(None);
}

async fn the_macro_list_carries_the_decks_only_to_a_watcher_of_the_front_stream() {
    follow::pretend_front(None);
    let creds = DeviceCreds::generate();
    let harness = harness_for(&creds).await;
    harness.layout.set_follow("obs", OBS).expect("saved");
    let watch = |stream: Stream| {
        request::Body::Watch(WatchRequest {
            stream: stream as i32,
        })
    };

    let mut watcher = paired(&harness, &creds).await;
    assert!(watcher.send_request(1, watch(Stream::Macros)).await.ok);
    assert!(watcher.send_request(2, watch(Stream::Front)).await.ok);
    let seen = deck_programs_seen(&mut watcher).await;
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(
        (seen[0].deck.as_str(), seen[0].program.as_str()),
        ("obs", OBS)
    );

    let mut plain = paired(&harness, &creds).await;
    assert!(plain.send_request(1, watch(Stream::Macros)).await.ok);
    assert!(deck_programs_seen(&mut plain).await.is_empty());
}

/// One test, so that the pretended front program is never changed by two tests at once.
#[tokio::test]
async fn the_front_deck_is_found_and_watched_in_order() {
    the_pretended_front_program_is_found_by_its_name().await;
    the_front_stream_sends_the_deck_and_its_program_name().await;
    the_macro_list_carries_the_decks_only_to_a_watcher_of_the_front_stream().await;
}
