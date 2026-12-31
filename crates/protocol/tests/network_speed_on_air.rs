//! The network, speed test and On air messages: the numbers on the wire and the round trips.

use deck_protocol::*;
use prost::Message;

#[test]
fn the_new_stream_and_request_numbers_are_as_documented() {
    assert_eq!(Stream::SpeedTest as i32, 11);
    assert_eq!(Stream::OnAir as i32, 12);
    let start = Request {
        id: 1,
        body: Some(request::Body::StartSpeedTest(StartSpeedTestRequest {})),
    };
    // Field 31 with a wire type of 2 and a zero length: two bytes after the id.
    let bytes = start.encode_to_vec();
    assert_eq!(&bytes[bytes.len() - 3..], [0xfa, 0x01, 0x00]);
    let stop = Request {
        id: 1,
        body: Some(request::Body::StopSpeedTest(StopSpeedTestRequest {})),
    };
    let bytes = stop.encode_to_vec();
    assert_eq!(&bytes[bytes.len() - 3..], [0x82, 0x02, 0x00]);
    let mute = Request {
        id: 1,
        body: Some(request::Body::MuteMic(MuteMicRequest { muted: true })),
    };
    let bytes = mute.encode_to_vec();
    // Field 33 (0x8a 0x02), a length of 2, then field 1 of the message set to true.
    assert_eq!(&bytes[bytes.len() - 5..], [0x8a, 0x02, 0x02, 0x08, 0x01]);
}

#[test]
fn the_speed_and_on_air_events_are_event_bodies_eleven_and_twelve() {
    let speed = Event {
        body: Some(event::Body::SpeedTest(SpeedTest::default())),
    };
    assert_eq!(speed.encode_to_vec(), [0x5a, 0x00]);
    let on_air = Event {
        body: Some(event::Body::OnAir(OnAir::default())),
    };
    assert_eq!(on_air.encode_to_vec(), [0x62, 0x00]);
}

#[test]
fn the_network_stream_is_thirteen_and_its_reading_is_event_body_thirteen() {
    assert_eq!(Stream::Network as i32, 13);
    let empty = Event {
        body: Some(event::Body::Network(NetworkReading::default())),
    };
    // Field 13 with a wire type of 2 is 0x6a, and an empty message is a zero length.
    assert_eq!(empty.encode_to_vec(), [0x6a, 0x00]);
    let reading = NetworkReading {
        link: LinkKind::Wifi as i32,
        state: NetworkState::Slow as i32,
        answer_ms: Some(240.5),
        offline_since_ms: 0,
    };
    let event = Event {
        body: Some(event::Body::Network(reading)),
    };
    let decoded = Event::decode(event.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, event);
}

#[test]
fn the_network_enums_have_the_documented_numbers() {
    assert_eq!(LinkKind::Cable as i32, 1);
    assert_eq!(LinkKind::Wifi as i32, 2);
    assert_eq!(LinkKind::Other as i32, 3);
    assert_eq!(NetworkState::Works as i32, 1);
    assert_eq!(NetworkState::Slow as i32, 2);
    assert_eq!(NetworkState::Offline as i32, 3);
}

#[test]
fn a_speed_test_with_its_last_results_roundtrips() {
    let original = Event {
        body: Some(event::Body::SpeedTest(SpeedTest {
            phase: SpeedPhase::Done as i32,
            down_mbit: 512.25,
            up_mbit: 48.5,
            answer_ms: 12.0,
            progress: 1.0,
            words: "Good for video in HD.".into(),
            last: vec![SpeedResult {
                at_ms: 1_700_000_000_000,
                down_mbit: 500.0,
                up_mbit: 40.0,
                answer_ms: 11.0,
            }],
            metered: false,
        })),
    };
    let decoded = Event::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(event::Body::SpeedTest(test)) => {
            assert_eq!(test.phase(), SpeedPhase::Done);
            assert_eq!(test.last.len(), 1);
            assert_eq!(test.last[0].at_ms, 1_700_000_000_000);
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

#[test]
fn the_speed_phases_have_the_documented_numbers() {
    assert_eq!(SpeedPhase::Idle as i32, 1);
    assert_eq!(SpeedPhase::Down as i32, 2);
    assert_eq!(SpeedPhase::Up as i32, 3);
    assert_eq!(SpeedPhase::Done as i32, 4);
    assert_eq!(SpeedPhase::Failed as i32, 5);
}

#[test]
fn an_on_air_list_roundtrips_with_the_mute() {
    let original = Event {
        body: Some(event::Body::OnAir(OnAir {
            mic: vec![OnAirUse {
                program: "Discord".into(),
                since_ms: 1_700_000_000_000,
            }],
            camera: vec![OnAirUse {
                program: "Chrome".into(),
                since_ms: 1_700_000_100_000,
            }],
            mic_muted: true,
            mic_unknown: false,
            camera_unknown: true,
        })),
    };
    let decoded = Event::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn a_mute_request_roundtrips() {
    let original = Request {
        id: 5,
        body: Some(request::Body::MuteMic(MuteMicRequest { muted: false })),
    };
    let decoded = Request::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
}
