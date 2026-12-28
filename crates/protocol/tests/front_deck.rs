//! The deck that follows a program: the stream, the event, the list of programs and the refused flag.

use deck_protocol::*;
use prost::Message;

#[test]
fn the_front_stream_is_fourteen_and_its_event_body_is_fourteen() {
    assert_eq!(Stream::Front as i32, 14);
    let front = Event {
        body: Some(event::Body::Front(FrontDeck::default())),
    };
    assert_eq!(front.encode_to_vec(), [0x72, 0x00]);
}

#[test]
fn a_front_deck_roundtrips_with_its_deck_and_program() {
    let original = Event {
        body: Some(event::Body::Front(FrontDeck {
            deck: "obs".into(),
            program: "OBS Studio".into(),
        })),
    };
    let decoded = Event::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn the_deck_programs_are_field_four_of_the_macro_list() {
    let list = MacroList {
        macros: vec![],
        runs: vec![],
        states: vec![],
        deck_programs: vec![DeckProgram {
            deck: "obs".into(),
            program: "OBS Studio".into(),
        }],
    };
    let decoded = MacroList::decode(list.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, list);
    // Field 4, wire type 2 (length delimited), then the length of the one message.
    let bytes = list.encode_to_vec();
    assert_eq!(bytes[0], 0x22);
}

#[test]
fn a_macro_not_allowed_is_field_twenty_eight() {
    let button = Macro {
        not_allowed: true,
        ..Default::default()
    };
    assert_eq!(button.encode_to_vec(), [0xe0, 0x01, 0x01]);
}
