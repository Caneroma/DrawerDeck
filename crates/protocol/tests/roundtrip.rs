use deck_protocol::*;
use prost::Message;

#[test]
fn server_hello_roundtrip() {
    let original = ServerHello {
        protocol_version: PROTOCOL_VERSION,
        host_id: "host-123".into(),
        host_name: "cane-desktop".into(),
        server_nonce: vec![1, 2, 3, 4],
        server_time_ms: 1_700_000_000_000,
    };
    let bytes = original.encode_to_vec();
    let decoded = ServerHello::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.protocol_version, 1);
    assert_eq!(decoded.host_id, "host-123");
    assert_eq!(decoded.host_name, "cane-desktop");
    assert_eq!(decoded.server_nonce, vec![1, 2, 3, 4]);
    assert_eq!(decoded.server_time_ms, 1_700_000_000_000);
}

#[test]
fn request_with_ping_roundtrip() {
    let original = Request {
        id: 42,
        body: Some(request::Body::Ping(PingRequest {
            client_time_ms: 1_700_000_123_456,
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = Request::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.id, 42);
    match decoded.body {
        Some(request::Body::Ping(ping)) => {
            assert_eq!(ping.client_time_ms, 1_700_000_123_456);
        }
        other => panic!("unexpected request body: {other:?}"),
    }
}

#[test]
fn input_event_with_text_input_roundtrip() {
    let original = InputEvent {
        body: Some(input_event::Body::TextInput(TextInput {
            text: "hello deck".into(),
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = InputEvent::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(input_event::Body::TextInput(text)) => assert_eq!(text.text, "hello deck"),
        other => panic!("unexpected input event body: {other:?}"),
    }
}

#[test]
fn event_with_macro_list_roundtrip() {
    let macro_item = Macro {
        icon_hash: String::new(),
        id: "macro-1".into(),
        label: "Lock screen".into(),
        description: "Lock the workstation".into(),
        group: "System".into(),
        icon: "lock".into(),
        color: "#ff8800".into(),
        confirm: true,
        ..Macro::default()
    };
    let run = MacroRun {
        run_id: "run-1".into(),
        macro_id: "macro-1".into(),
        macro_label: "Lock screen".into(),
        state: MacroRunState::Running as i32,
        exit_code: Some(0),
        started_at_ms: 1000,
        finished_at_ms: 2000,
        output_tail: "done".into(),
        error: String::new(),
        stopped: false,
        steps: Vec::new(),
        fault: RunFault::NoInterpreter as i32,
        needs: "Python".into(),
    };
    let original = Event {
        body: Some(event::Body::MacroList(MacroList {
            deck_programs: Vec::new(),
            macros: vec![macro_item],
            runs: vec![run],
            states: Vec::new(),
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = Event::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(event::Body::MacroList(list)) => {
            assert_eq!(list.macros.len(), 1);
            let m = &list.macros[0];
            assert_eq!(m.id, "macro-1");
            assert_eq!(m.label, "Lock screen");
            assert_eq!(m.description, "Lock the workstation");
            assert_eq!(m.group, "System");
            assert_eq!(m.icon, "lock");
            assert_eq!(m.color, "#ff8800");
            assert!(m.confirm);
            assert_eq!(list.runs.len(), 1);
            let r = &list.runs[0];
            assert_eq!(r.run_id, "run-1");
            assert_eq!(r.macro_id, "macro-1");
            assert_eq!(r.macro_label, "Lock screen");
            assert_eq!(r.state, MacroRunState::Running as i32);
            assert_eq!(r.exit_code, Some(0));
            assert_eq!(r.started_at_ms, 1000);
            assert_eq!(r.finished_at_ms, 2000);
            assert_eq!(r.output_tail, "done");
            assert_eq!(r.error, "");
        }
        other => panic!("unexpected event body: {other:?}"),
    }
}

#[test]
fn event_with_host_config_roundtrip() {
    let original = Event {
        body: Some(event::Body::HostConfig(HostConfig {
            revision: 3,
            chat_programs: vec![],
            pages: vec![
                PageConfig {
                    id: "macros".into(),
                    enabled: true,
                },
                PageConfig {
                    id: "media".into(),
                    enabled: false,
                },
            ],
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = Event::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(event::Body::HostConfig(config)) => {
            assert_eq!(config.revision, 3);
            assert_eq!(config.pages.len(), 2);
            assert_eq!(config.pages[0].id, "macros");
            assert!(config.pages[0].enabled);
            assert_eq!(config.pages[1].id, "media");
            assert!(!config.pages[1].enabled);
        }
        other => panic!("unexpected event body: {other:?}"),
    }
}

#[test]
fn protocol_version_is_one() {
    assert_eq!(PROTOCOL_VERSION, 1);
}

#[test]
fn enum_values_match_wire_contract() {
    assert_eq!(Scope::Unspecified as i32, 0);
    assert_eq!(Scope::UsageRead as i32, 1);
    assert_eq!(Scope::SystemRead as i32, 2);
    assert_eq!(Scope::MacrosRead as i32, 3);
    assert_eq!(Scope::MacrosRun as i32, 4);
    assert_eq!(Scope::InputControl as i32, 5);
    assert_eq!(Scope::SystemPower as i32, 6);

    assert_eq!(PowerAction::Unspecified as i32, 0);
    assert_eq!(PowerAction::PowerOff as i32, 1);
    assert_eq!(PowerAction::Suspend as i32, 2);
    assert_eq!(PowerAction::Restart as i32, 3);
    assert_eq!(PowerAction::Lock as i32, 4);

    assert_eq!(Stream::Unspecified as i32, 0);
    assert_eq!(Stream::Usage as i32, 1);
    assert_eq!(Stream::System as i32, 2);
    assert_eq!(Stream::Macros as i32, 3);
    assert_eq!(Stream::Media as i32, 4);
    assert_eq!(Stream::Config as i32, 5);

    assert_eq!(UsageState::Unspecified as i32, 0);
    assert_eq!(UsageState::Ok as i32, 1);
    assert_eq!(UsageState::Stale as i32, 2);
    assert_eq!(UsageState::AuthRequired as i32, 3);
    assert_eq!(UsageState::Unavailable as i32, 4);
    assert_eq!(UsageState::Error as i32, 5);

    assert_eq!(WindowKind::Unspecified as i32, 0);
    assert_eq!(WindowKind::FiveHour as i32, 1);
    assert_eq!(WindowKind::Weekly as i32, 2);
    assert_eq!(WindowKind::Monthly as i32, 3);
    assert_eq!(WindowKind::Other as i32, 4);

    assert_eq!(WindowStatus::Unspecified as i32, 0);
    assert_eq!(WindowStatus::Ok as i32, 1);
    assert_eq!(WindowStatus::LimitReached as i32, 2);
    assert_eq!(WindowStatus::Unknown as i32, 3);

    assert_eq!(SensorKind::Unspecified as i32, 0);
    assert_eq!(SensorKind::TemperatureC as i32, 1);
    assert_eq!(SensorKind::FanRpm as i32, 2);
    assert_eq!(SensorKind::PowerW as i32, 3);
    assert_eq!(SensorKind::Percent as i32, 4);
    assert_eq!(SensorKind::VoltageV as i32, 5);
    assert_eq!(SensorKind::ClockMhz as i32, 6);

    assert_eq!(MacroRunState::Unspecified as i32, 0);
    assert_eq!(MacroRunState::Running as i32, 1);
    assert_eq!(MacroRunState::Succeeded as i32, 2);
    assert_eq!(MacroRunState::Failed as i32, 3);
    assert_eq!(MacroRunState::TimedOut as i32, 4);

    assert_eq!(MouseButton::Unspecified as i32, 0);
    assert_eq!(MouseButton::Left as i32, 1);
    assert_eq!(MouseButton::Right as i32, 2);
    assert_eq!(MouseButton::Middle as i32, 3);

    assert_eq!(Modifier::Unspecified as i32, 0);
    assert_eq!(Modifier::Ctrl as i32, 1);
    assert_eq!(Modifier::Alt as i32, 2);
    assert_eq!(Modifier::Shift as i32, 3);
    assert_eq!(Modifier::Meta as i32, 4);

    assert_eq!(PlaybackState::Unspecified as i32, 0);
    assert_eq!(PlaybackState::Playing as i32, 1);
    assert_eq!(PlaybackState::Paused as i32, 2);
    assert_eq!(PlaybackState::Stopped as i32, 3);

    assert_eq!(RepeatMode::Unspecified as i32, 0);
    assert_eq!(RepeatMode::Off as i32, 1);
    assert_eq!(RepeatMode::Track as i32, 2);
    assert_eq!(RepeatMode::All as i32, 3);

    assert_eq!(MediaAction::Unspecified as i32, 0);
    assert_eq!(MediaAction::Play as i32, 1);
    assert_eq!(MediaAction::Pause as i32, 2);
    assert_eq!(MediaAction::PlayPause as i32, 3);
    assert_eq!(MediaAction::Stop as i32, 4);
    assert_eq!(MediaAction::Next as i32, 5);
    assert_eq!(MediaAction::Previous as i32, 6);
    assert_eq!(MediaAction::SeekBy as i32, 7);
    assert_eq!(MediaAction::SeekTo as i32, 8);
    assert_eq!(MediaAction::SetShuffle as i32, 9);
    assert_eq!(MediaAction::SetRepeat as i32, 10);
    assert_eq!(MediaAction::SetVolume as i32, 11);
    assert_eq!(MediaAction::SetMute as i32, 12);
    assert_eq!(MediaAction::SelectPlayer as i32, 13);
}

#[test]
fn media_snapshot_roundtrip_keeps_every_field() {
    let original = MediaSnapshot {
        timestamp_ms: 1_700_000_000_001,
        available: true,
        unavailable_reason: String::new(),
        players: vec![
            MediaPlayer {
                id: "spotify".into(),
                name: "Spotify".into(),
                state: PlaybackState::Playing as i32,
            },
            MediaPlayer {
                id: "browser".into(),
                name: "Browser".into(),
                state: PlaybackState::Paused as i32,
            },
        ],
        active_player_id: "spotify".into(),
        title: "Song".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        artwork_id: "0123456789abcdef".into(),
        state: PlaybackState::Playing as i32,
        position_ms: 61_000,
        duration_ms: 214_000,
        position_updated_at_ms: 1_700_000_000_000,
        can_control: true,
        can_seek: true,
        can_next: true,
        can_previous: false,
        can_shuffle: true,
        can_repeat: true,
        shuffle: true,
        repeat: RepeatMode::All as i32,
        volume: Some(0.5),
        muted: Some(false),
        sources: vec![MediaSource {
            id: "spotify".into(),
            name: "YouTube".into(),
            app: "Firefox".into(),
            state: PlaybackState::Playing as i32,
            title: "Song".into(),
            artist: "Artist".into(),
            artwork_id: "0123456789abcdef".into(),
            logo_id: "fedcba9876543210".into(),
            position_ms: 61_000,
            position_updated_at_ms: 1_700_000_000_000,
            duration_ms: 214_000,
            can_control: true,
            can_seek: true,
            can_next: true,
            can_previous: true,
            can_shuffle: true,
            can_repeat: true,
            shuffle: true,
            repeat: RepeatMode::All as i32,
        }],
    };
    let bytes = original.encode_to_vec();
    let decoded = MediaSnapshot::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.players.len(), 2);
    assert_eq!(decoded.volume, Some(0.5));
    assert_eq!(decoded.muted, Some(false));
}

#[test]
fn media_snapshot_unknown_volume_and_mute_stay_absent() {
    let original = MediaSnapshot {
        available: false,
        unavailable_reason: "Media control is not set up on this PC yet.".into(),
        ..MediaSnapshot::default()
    };
    let decoded = MediaSnapshot::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.volume, None);
    assert_eq!(decoded.muted, None);
    assert!(!decoded.available);
}

#[test]
fn media_control_request_roundtrip() {
    let original = Request {
        id: 7,
        body: Some(request::Body::MediaControl(MediaControlRequest {
            action: MediaAction::SeekBy as i32,
            player_id: "spotify".into(),
            seek_offset_ms: -15_000,
            position_ms: 42_000,
            flag: true,
            repeat: RepeatMode::Track as i32,
            volume: 0.25,
        })),
    };
    let decoded = Request::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(request::Body::MediaControl(control)) => {
            assert_eq!(control.action, MediaAction::SeekBy as i32);
            assert_eq!(control.seek_offset_ms, -15_000);
            assert_eq!(control.repeat, RepeatMode::Track as i32);
            assert!(control.flag);
            assert_eq!(control.volume, 0.25);
        }
        other => panic!("unexpected request body: {other:?}"),
    }
}

#[test]
fn get_media_artwork_request_and_response_roundtrip() {
    let request = Request {
        id: 8,
        body: Some(request::Body::GetMediaArtwork(GetMediaArtworkRequest {
            artwork_id: "0123456789abcdef".into(),
        })),
    };
    let decoded = Request::decode(request.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, request);

    let response = Response {
        id: 8,
        ok: true,
        error: None,
        result: Some(response::Result::MediaArtwork(MediaArtwork {
            artwork_id: "0123456789abcdef".into(),
            mime_type: "image/png".into(),
            data: vec![0x89, 0x50, 0x4e, 0x47],
        })),
    };
    let decoded = Response::decode(response.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, response);
    match decoded.result {
        Some(response::Result::MediaArtwork(artwork)) => {
            assert_eq!(artwork.mime_type, "image/png");
            assert_eq!(artwork.data.len(), 4);
        }
        other => panic!("unexpected response result: {other:?}"),
    }
}

#[test]
fn get_macro_icon_request_and_response_roundtrip() {
    let request = Request {
        id: 9,
        body: Some(request::Body::GetMacroIcon(GetMacroIconRequest {
            macro_id: "open-docs".into(),
        })),
    };
    let decoded = Request::decode(request.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, request);

    let response = Response {
        id: 9,
        ok: true,
        error: None,
        result: Some(response::Result::MacroIcon(MacroIcon {
            mime_type: "image/png".into(),
            data: vec![0x89, 0x50, 0x4e, 0x47],
        })),
    };
    let decoded = Response::decode(response.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, response);
    match decoded.result {
        Some(response::Result::MacroIcon(icon)) => {
            assert_eq!(icon.mime_type, "image/png");
            assert_eq!(icon.data.len(), 4);
        }
        other => panic!("unexpected response result: {other:?}"),
    }
}

#[test]
fn macro_metadata_carries_icon_hash_field_eight() {
    let item = Macro {
        id: "open-docs".into(),
        icon_hash: "0123456789abcdef".into(),
        ..Macro::default()
    };
    let bytes = item.encode_to_vec();
    // Field 8, wire type 2 (length delimited): tag 0x42.
    assert!(bytes.windows(2).any(|pair| pair == [0x42, 16]));
    assert_eq!(Macro::decode(bytes.as_slice()).unwrap(), item);
}

/// A button and a button list as an app from before the states has them.
#[derive(Clone, PartialEq, ::prost::Message)]
struct EarlierMacro {
    #[prost(string, tag = "1")]
    id: String,
    #[prost(string, tag = "2")]
    label: String,
    #[prost(string, tag = "8")]
    icon_hash: String,
}

#[derive(Clone, PartialEq, ::prost::Message)]
struct EarlierMacroList {
    #[prost(message, repeated, tag = "1")]
    macros: Vec<EarlierMacro>,
    #[prost(message, repeated, tag = "2")]
    runs: Vec<MacroRun>,
}

#[test]
fn an_earlier_app_reads_a_list_with_states_and_skips_what_it_does_not_know() {
    let list = MacroList {
        deck_programs: Vec::new(),
        macros: vec![Macro {
            id: "mic".into(),
            label: "Mic".into(),
            is_switch: true,
            on_word: "On".into(),
            off_word: "Muted".into(),
            warn_when_off: true,
            ..Macro::default()
        }],
        runs: Vec::new(),
        states: vec![MacroState {
            macro_id: "mic".into(),
            state: SwitchState::On as i32,
            since_ms: 5,
            closed_at_ms: 0,
            opening: false,
            value: None,
            chosen: None,
            gone: Vec::new(),
            closed_by_link: false,
            info: None,
        }],
    };
    let earlier = EarlierMacroList::decode(list.encode_to_vec().as_slice()).unwrap();
    assert_eq!(earlier.macros.len(), 1);
    assert_eq!(earlier.macros[0].label, "Mic");
    assert!(earlier.runs.is_empty());
}

#[test]
fn a_list_from_an_earlier_app_has_no_switch_and_no_state() {
    let earlier = EarlierMacroList {
        macros: vec![EarlierMacro {
            id: "mic".into(),
            label: "Mic".into(),
            icon_hash: String::new(),
        }],
        runs: Vec::new(),
    };
    let list = MacroList::decode(earlier.encode_to_vec().as_slice()).unwrap();
    assert!(!list.macros[0].is_switch);
    assert_eq!(list.macros[0].on_word, "");
    assert!(list.states.is_empty());
}

#[test]
fn system_power_request_and_result_roundtrip() {
    for action in [
        PowerAction::PowerOff,
        PowerAction::Suspend,
        PowerAction::Restart,
        PowerAction::Lock,
    ] {
        let request = Request {
            id: 11,
            body: Some(request::Body::SystemPower(SystemPowerRequest {
                action: action as i32,
            })),
        };
        let bytes = request.encode_to_vec();
        // Request body field 18, wire type 2 (length delimited): tag varint 146.
        assert!(
            bytes.windows(2).any(|pair| pair == [0x92, 0x01]),
            "expected field 18 tag in {bytes:?}"
        );
        let decoded = Request::decode(bytes.as_slice()).unwrap();
        assert_eq!(decoded, request);
        match decoded.body {
            Some(request::Body::SystemPower(power)) => {
                assert_eq!(power.action, action as i32);
            }
            other => panic!("unexpected request body: {other:?}"),
        }

        let response = Response {
            id: 11,
            ok: true,
            error: None,
            result: Some(response::Result::SystemPowerResult(SystemPowerResult {
                action: action as i32,
            })),
        };
        let bytes = response.encode_to_vec();
        // Response result field 15, wire type 2 (length delimited): tag 0x7a.
        assert!(
            bytes.windows(1).any(|pair| pair == [0x7a]),
            "expected field 15 tag in {bytes:?}"
        );
        let decoded = Response::decode(bytes.as_slice()).unwrap();
        assert_eq!(decoded, response);
        match decoded.result {
            Some(response::Result::SystemPowerResult(result)) => {
                assert_eq!(result.action, action as i32);
            }
            other => panic!("unexpected response result: {other:?}"),
        }
    }
}

#[test]
fn event_with_media_snapshot_roundtrip() {
    let original = Event {
        body: Some(event::Body::Media(MediaSnapshot {
            available: true,
            title: "Episode".into(),
            ..MediaSnapshot::default()
        })),
    };
    let decoded = Event::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(event::Body::Media(snapshot)) => assert_eq!(snapshot.title, "Episode"),
        other => panic!("unexpected event body: {other:?}"),
    }
}

/// A program that is opening says so in its state; a device that is told of it
/// gets the flag back, and one that is not told gets none.
#[test]
fn an_opening_program_state_keeps_its_flag_on_the_wire() {
    let state = MacroState {
        macro_id: "app".into(),
        state: SwitchState::On as i32,
        since_ms: 7,
        closed_at_ms: 0,
        opening: true,
        value: None,
        chosen: None,
        gone: Vec::new(),
        closed_by_link: false,
        info: None,
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, state);
    assert!(decoded.opening);
    let older = MacroState::decode(
        MacroState {
            opening: false,
            value: None,
            chosen: None,
            gone: Vec::new(),
            ..state
        }
        .encode_to_vec()
        .as_slice(),
    )
    .unwrap();
    assert!(!older.opening);
}

/// The outputs of a one-of-a-few button that are not there now travel as their
/// choice ids. A device that does not know the field reads the state without it.
#[test]
fn a_one_of_a_few_state_keeps_its_chosen_output_and_the_outputs_not_there() {
    let state = MacroState {
        macro_id: "outputs".into(),
        state: SwitchState::On as i32,
        since_ms: 0,
        closed_at_ms: 0,
        opening: false,
        value: None,
        chosen: Some(2),
        gone: vec![3, 4],
        closed_by_link: false,
        info: None,
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, state);
    assert_eq!(decoded.gone, [3, 4]);
    let older = MacroState::decode(
        MacroState {
            gone: Vec::new(),
            ..state
        }
        .encode_to_vec()
        .as_slice(),
    )
    .unwrap();
    assert!(older.gone.is_empty());
}

/// A PC with a battery and a graphics card of its own keeps every power reading on the wire.
#[test]
fn system_snapshot_power_readings_roundtrip() {
    let power = PowerReadings {
        processor_watts: Some(14.5),
        graphics_watts: Some(0.0),
        graphics_asleep: false,
        battery: Some(BatteryReading {
            percent: 62.0,
            state: BatteryState::Discharging as i32,
            watts: Some(18.25),
            seconds_left: Some(4_800),
            health_percent: Some(88.0),
        }),
    };
    let original = SystemSnapshot {
        power: Some(power),
        ..SystemSnapshot::default()
    };
    let decoded = SystemSnapshot::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.power, Some(power));
}

/// A desktop has no battery: the battery is absent on the wire, and a sleeping card says so
/// without a watt figure.
#[test]
fn a_desktop_snapshot_has_no_battery_and_an_asleep_card_has_no_watts() {
    let original = SystemSnapshot {
        power: Some(PowerReadings {
            processor_watts: Some(42.0),
            graphics_watts: None,
            graphics_asleep: true,
            battery: None,
        }),
        ..SystemSnapshot::default()
    };
    let decoded = SystemSnapshot::decode(original.encode_to_vec().as_slice()).unwrap();
    let power = decoded.power.expect("power readings are sent");
    assert!(power.battery.is_none());
    assert!(power.graphics_asleep);
    assert_eq!(power.graphics_watts, None);
}

/// A host of the earlier version sends no power field at all, and a page reads that as "no power".
#[test]
fn a_snapshot_from_an_earlier_host_has_no_power() {
    let earlier = SystemSnapshot {
        hostname: "studio-pc".into(),
        ..SystemSnapshot::default()
    };
    let decoded = SystemSnapshot::decode(earlier.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.power, None);
}

#[test]
fn battery_state_values_match_wire_contract() {
    assert_eq!(BatteryState::Unspecified as i32, 0);
    assert_eq!(BatteryState::Charging as i32, 1);
    assert_eq!(BatteryState::Discharging as i32, 2);
    assert_eq!(BatteryState::Full as i32, 3);
    assert_eq!(BatteryState::Idle as i32, 4);
}

#[test]
fn talk_and_info_kinds_match_wire_contract() {
    assert_eq!(Control::Talk as i32, 7);
    assert_eq!(Control::Info as i32, 8);

    assert_eq!(InfoKind::Unspecified as i32, 0);
    assert_eq!(InfoKind::Ok as i32, 1);
    assert_eq!(InfoKind::Old as i32, 2);
    assert_eq!(InfoKind::NoAnswer as i32, 3);

    assert_eq!(RunStepState::Unspecified as i32, 0);
    assert_eq!(RunStepState::Waiting as i32, 1);
    assert_eq!(RunStepState::Running as i32, 2);
    assert_eq!(RunStepState::Done as i32, 3);
    assert_eq!(RunStepState::Failed as i32, 4);
    assert_eq!(RunStepState::Skipped as i32, 5);
}

/// The info tile's value, line, meter, warning, time, kind and time zone all come back
/// as they were sent.
#[test]
fn an_info_state_keeps_every_field_on_the_wire() {
    let state = MacroState {
        macro_id: "disk".into(),
        info: Some(InfoValue {
            value: "94%".into(),
            line: "Disk 94% full".into(),
            meter: Some(0.94),
            warn: true,
            at_ms: 1_234_567,
            kind: InfoKind::Old as i32,
            zone: "Europe/Berlin".into(),
            ..InfoValue::default()
        }),
        ..MacroState::default()
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, state);
    let info = decoded.info.expect("info is sent");
    assert_eq!(info.meter, Some(0.94));
    assert_eq!(info.kind, InfoKind::Old as i32);
}

/// A state without an info value says nothing about one: a device shows no value.
#[test]
fn a_state_without_info_has_no_info_value() {
    let state = MacroState {
        macro_id: "switch".into(),
        ..MacroState::default()
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.info, None);
}

/// A talk button's mic state is the switch state (on while open), and a state that the
/// PC closed because the connection ended says so.
#[test]
fn a_talk_state_keeps_closed_by_link() {
    let state = MacroState {
        macro_id: "talk".into(),
        state: SwitchState::Off as i32,
        closed_by_link: true,
        ..MacroState::default()
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert!(decoded.closed_by_link);
    assert_eq!(decoded.state, SwitchState::Off as i32);
    let older = MacroState::decode(
        MacroState {
            closed_by_link: false,
            ..state
        }
        .encode_to_vec()
        .as_slice(),
    )
    .unwrap();
    assert!(!older.closed_by_link);
}

/// A release with `keep` keeps the mic in its held state; without it the mic goes back.
#[test]
fn release_keys_keep_roundtrips_and_defaults_to_let_go() {
    let kept = ReleaseKeysRequest {
        macro_id: "talk".into(),
        keep: true,
    };
    let decoded = ReleaseKeysRequest::decode(kept.encode_to_vec().as_slice()).unwrap();
    assert!(decoded.keep);
    let plain = ReleaseKeysRequest::decode(
        ReleaseKeysRequest {
            macro_id: "talk".into(),
            keep: false,
        }
        .encode_to_vec()
        .as_slice(),
    )
    .unwrap();
    assert!(!plain.keep);
}

/// A run of a several-steps button keeps its steps in order, each with its state and reason.
#[test]
fn a_run_keeps_its_steps_in_order() {
    let run = MacroRun {
        run_id: "run-1".into(),
        macro_id: "work".into(),
        macro_label: "Start work".into(),
        state: MacroRunState::Failed as i32,
        steps: vec![
            RunStep {
                name: "Open OBS".into(),
                state: RunStepState::Done as i32,
                reason: String::new(),
            },
            RunStep {
                name: "Press keys".into(),
                state: RunStepState::Running as i32,
                reason: String::new(),
            },
            RunStep {
                name: "Wait".into(),
                state: RunStepState::Failed as i32,
                reason: "Not ready: OBS is not on this PC.".into(),
            },
            RunStep {
                name: "Run a script".into(),
                state: RunStepState::Skipped as i32,
                reason: String::new(),
            },
        ],
        ..MacroRun::default()
    };
    let decoded = MacroRun::decode(run.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, run);
    let names: Vec<&str> = decoded
        .steps
        .iter()
        .map(|step| step.name.as_str())
        .collect();
    assert_eq!(names, ["Open OBS", "Press keys", "Wait", "Run a script"]);
    assert_eq!(decoded.steps[2].reason, "Not ready: OBS is not on this PC.");
}

/// A run request names the step it starts at; a request without it starts at the first step.
#[test]
fn run_macro_from_step_roundtrips_and_defaults_to_the_start() {
    let request = RunMacroRequest {
        macro_id: "work".into(),
        confirm_acknowledged: false,
        from_step: 3,
        ..Default::default()
    };
    let decoded = RunMacroRequest::decode(request.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.from_step, 3);
    let earlier = RunMacroRequest::decode(
        RunMacroRequest {
            macro_id: "work".into(),
            confirm_acknowledged: true,
            from_step: 0,
            ..Default::default()
        }
        .encode_to_vec()
        .as_slice(),
    )
    .unwrap();
    assert_eq!(earlier.from_step, 0);
}

/// The ready-made value an info tile shows, and the talk and info kinds, are in the metadata.
#[test]
fn macro_metadata_carries_info_of_for_an_info_tile() {
    let item = Macro {
        id: "disk".into(),
        control: Control::Info as i32,
        info_of: "disk".into(),
        warn_when_off: false,
        ..Macro::default()
    };
    let decoded = Macro::decode(item.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.info_of, "disk");
    assert_eq!(decoded.control, Control::Info as i32);
    assert!(!decoded.warn_when_off);
}

/// The names of a button's steps are in the metadata, in order, as field 26.
#[test]
fn macro_metadata_carries_the_step_names_in_order() {
    let item = Macro {
        id: "work-start".into(),
        control: Control::Button as i32,
        step_names: vec![
            "Open OBS".into(),
            "Press Ctrl + 1".into(),
            "Wait 3 s".into(),
        ],
        ..Macro::default()
    };
    let bytes = item.encode_to_vec();
    // Field 26 with a length: key (26 << 3) | 2 = 210, as two bytes.
    assert!(bytes.windows(2).any(|pair| pair == [0xd2, 0x01]));
    let decoded = Macro::decode(bytes.as_slice()).unwrap();
    assert_eq!(
        decoded.step_names,
        ["Open OBS", "Press Ctrl + 1", "Wait 3 s"]
    );
    assert!(Macro::default().step_names.is_empty());
}

/// An info tile's tone, rows, title, hint and the PC's "can open" keep their values on the wire.
#[test]
fn an_info_value_keeps_its_tone_rows_and_opens_on_the_wire() {
    let state = MacroState {
        macro_id: "pulls".into(),
        info: Some(InfoValue {
            value: "2".into(),
            line: "2 open".into(),
            kind: InfoKind::Ok as i32,
            tone: InfoTone::Waits as i32,
            rows: vec![
                InfoRow {
                    title: "owner/notes #3".into(),
                    line: "Checks pass".into(),
                    tone: InfoTone::Good as i32,
                    id: "row".into(),
                    can: RowCan::Start as i32,
                    ask: String::new(),
                },
                InfoRow {
                    title: "owner/notes #4".into(),
                    line: "Failed: sign".into(),
                    tone: InfoTone::Failed as i32,
                    id: "row".into(),
                    can: RowCan::Start as i32,
                    ask: String::new(),
                },
            ],
            rows_title: "Pull requests".into(),
            rows_hint: "Tap to open on the PC".into(),
            opens: true,
            ..InfoValue::default()
        }),
        ..MacroState::default()
    };
    let decoded = MacroState::decode(state.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, state);
    let info = decoded.info.expect("info is sent");
    assert_eq!(info.tone, InfoTone::Waits as i32);
    assert_eq!(info.rows.len(), 2);
    assert_eq!(info.rows[1].tone, InfoTone::Failed as i32);
    assert_eq!(info.rows_title, "Pull requests");
    assert!(info.opens);
}

/// The tone and rows of an info value from an earlier PC are simply absent.
#[test]
fn an_info_value_from_an_earlier_pc_has_no_rows_and_no_tone() {
    let old = InfoValue {
        value: "94%".into(),
        line: "2 min ago".into(),
        kind: InfoKind::Ok as i32,
        ..InfoValue::default()
    };
    let decoded = InfoValue::decode(old.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded.tone, InfoTone::Unspecified as i32);
    assert!(decoded.rows.is_empty());
    assert!(decoded.rows_title.is_empty());
    assert!(!decoded.opens);
}

/// The info tone values keep their numbers on the wire.
#[test]
fn info_tone_values_match_wire_contract() {
    assert_eq!(InfoTone::Unspecified as i32, 0);
    assert_eq!(InfoTone::Good as i32, 1);
    assert_eq!(InfoTone::Waits as i32, 2);
    assert_eq!(InfoTone::Failed as i32, 3);
    assert_eq!(InfoTone::Running as i32, 4);
    assert_eq!(InfoTone::Later as i32, 5);
}

/// `OpenInfo` is request field 30 and carries the button's id, nothing more.
#[test]
fn open_info_request_roundtrip() {
    let original = Request {
        id: 7,
        body: Some(request::Body::OpenInfo(OpenInfoRequest {
            macro_id: "tile-pulls".into(),
        })),
    };
    let bytes = original.encode_to_vec();
    let decoded = Request::decode(bytes.as_slice()).unwrap();
    assert_eq!(decoded, original);
    match decoded.body {
        Some(request::Body::OpenInfo(open)) => assert_eq!(open.macro_id, "tile-pulls"),
        other => panic!("not OpenInfo: {other:?}"),
    }
    // Field 30, wire type 2 (length delimited): tag (30 << 3) | 2 = 242, as two bytes.
    assert!(bytes.windows(2).any(|pair| pair == [0xF2, 0x01]));
}

#[test]
fn run_requests_carry_the_question_the_person_saw_roundtrip() {
    let macro_run = RunMacroRequest {
        macro_id: "live".into(),
        confirm_acknowledged: true,
        from_step: 0,
        asked: "Go live now?".into(),
    };
    let bytes = macro_run.encode_to_vec();
    assert_eq!(
        RunMacroRequest::decode(bytes.as_slice()).unwrap(),
        macro_run
    );

    let row_run = RunRowRequest {
        macro_id: "obs".into(),
        row_id: "row-4".into(),
        confirm_acknowledged: true,
        asked: "Stop it now?".into(),
        can: RowCan::Stop as i32,
    };
    let bytes = row_run.encode_to_vec();
    assert_eq!(RunRowRequest::decode(bytes.as_slice()).unwrap(), row_run);
}

#[test]
fn voice_person_and_sound_roundtrip() {
    let original = Voice {
        people: vec![voice::Person {
            name: "Sam".into(),
            id: "p-1".into(),
            volume: 150,
            hushed: true,
            ..Default::default()
        }],
        sound: Some(VoiceSound {
            mic_level: 62,
            sound_level: 120,
            push_to_talk: true,
        }),
        ..Default::default()
    };
    let decoded = Voice::decode(original.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, original);
    assert_eq!(decoded.people[0].volume, 150);
    assert_eq!(decoded.sound.unwrap().sound_level, 120);
}

#[test]
fn set_voice_person_and_set_voice_levels_roundtrip() {
    let person = SetVoicePersonRequest {
        person: "p-1".into(),
        volume: Some(0),
        hushed: Some(true),
    };
    let decoded = SetVoicePersonRequest::decode(person.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, person);
    assert_eq!(
        decoded.volume,
        Some(0),
        "an explicit 0 is kept, not read as absent"
    );

    let set = SetVoiceRequest {
        mic_level: Some(0),
        push_to_talk: Some(false),
        ..Default::default()
    };
    let decoded = SetVoiceRequest::decode(set.encode_to_vec().as_slice()).unwrap();
    assert_eq!(decoded, set);
    assert_eq!(decoded.muted, None);
}
