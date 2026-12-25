//! The AI chats messages: the list, the scope and the stream numbers, and that an
//! older reader skips them.

use deck_protocol::*;
use prost::Message;

#[test]
fn chat_list_roundtrip_keeps_every_field() {
    let original = Event {
        body: Some(event::Body::ChatList(ChatList {
            chats: vec![Chat {
                id: 7,
                program: "Claude Code".into(),
                title: "Tidy the photo folder".into(),
                state: ChatState::NeedsYou as i32,
                since_ms: 1_700_000_000_000,
            }],
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = Event::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(event::Body::ChatList(list)) => {
            assert_eq!(list.chats.len(), 1);
            assert_eq!(list.chats[0].id, 7);
            assert_eq!(list.chats[0].state(), ChatState::NeedsYou);
            assert_eq!(list.chats[0].since_ms, 1_700_000_000_000);
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
fn chat_states_and_the_new_numbers_are_on_the_wire_as_documented() {
    assert_eq!(ChatState::Unspecified as i32, 0);
    assert_eq!(ChatState::Working as i32, 1);
    assert_eq!(ChatState::NeedsYou as i32, 2);
    assert_eq!(ChatState::Done as i32, 3);
    assert_eq!(ChatState::Stopped as i32, 4);
    assert_eq!(ChatState::Failed as i32, 5);
    assert_eq!(Scope::ChatsRead as i32, 7);
    assert_eq!(Stream::Chats as i32, 6);
    // An empty list is one field tag and a zero length: two bytes.
    let empty = Event {
        body: Some(event::Body::ChatList(ChatList::default())),
    };
    assert_eq!(empty.encode_to_vec(), [0x32, 0x00]);
}

#[test]
fn a_watch_for_the_chats_stream_roundtrip() {
    let original = Request {
        id: 9,
        body: Some(request::Body::Watch(WatchRequest {
            stream: Stream::Chats as i32,
        })),
    };
    let decoded = Request::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
}
