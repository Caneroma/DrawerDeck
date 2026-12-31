//! Table tests for the pure MPRIS mapping, using player property maps shaped
//! like Spotify, Firefox (YouTube) and Chromium (Netflix) publish them.

use deck_host::media::artwork::artwork_id;
use deck_host::media::mpris::{
    ActiveTracker, NO_TRACK, PlayerCall, PlayerInfo, PropMap, PropValue, SnapshotInput,
    build_snapshot, fallback_name, is_bare_browser_name, is_player_bus_name,
    merge_duplicate_sources, parse_player, plan_on_group, plan_player_call, site_name,
    strip_notification_counter,
};
use deck_host::media::{MediaCommand, MediaError};
use deck_protocol::{PlaybackState, RepeatMode};
use serde_json::Value as Json;

const SPOTIFY: &str = include_str!("fixtures/mpris/spotify.json");
const FIREFOX: &str = include_str!("fixtures/mpris/firefox_youtube.json");
const CHROMIUM: &str = include_str!("fixtures/mpris/chromium_netflix.json");
/// One YouTube tab as KDE's browser integration and Chromium publish it (dummy values).
const YOUTUBE_PLASMA: &str = include_str!("fixtures/mpris/plasma_youtube.json");
const YOUTUBE_CHROME: &str = include_str!("fixtures/mpris/chromium_youtube.json");

fn json_to_prop(value: &Json) -> PropValue {
    match value {
        Json::String(text) => PropValue::String(text.clone()),
        Json::Bool(flag) => PropValue::Bool(*flag),
        Json::Number(number) => {
            if let Some(signed) = number.as_i64() {
                PropValue::I64(signed)
            } else if let Some(unsigned) = number.as_u64() {
                PropValue::U64(unsigned)
            } else {
                PropValue::F64(number.as_f64().expect("finite number"))
            }
        }
        Json::Array(items) => PropValue::Strings(
            items
                .iter()
                .map(|item| item.as_str().expect("string array").to_string())
                .collect(),
        ),
        Json::Object(map) => match map.get("object_path").and_then(Json::as_str) {
            Some(path) => PropValue::ObjectPath(path.to_string()),
            None => PropValue::Map(json_to_map(map)),
        },
        Json::Null => panic!("null is not a D-Bus value"),
    }
}

fn json_to_map(map: &serde_json::Map<String, Json>) -> PropMap {
    map.iter()
        .map(|(key, value)| (key.clone(), json_to_prop(value)))
        .collect()
}

struct Fixture {
    bus_name: String,
    root: PropMap,
    player: PropMap,
}

fn load(text: &str) -> Fixture {
    let json: Json = serde_json::from_str(text).expect("valid fixture json");
    let object = json.as_object().expect("fixture object");
    Fixture {
        bus_name: object["bus_name"].as_str().expect("bus name").to_string(),
        root: json_to_map(object["root"].as_object().expect("root")),
        player: json_to_map(object["player"].as_object().expect("player")),
    }
}

fn parse(text: &str) -> PlayerInfo {
    let fixture = load(text);
    parse_player(&fixture.bus_name, &fixture.root, &fixture.player)
}

fn named(bus_name: &str, state: PlaybackState) -> PlayerInfo {
    PlayerInfo {
        app: String::new(),
        desktop_entry: String::new(),
        bus_name: bus_name.to_string(),
        name: fallback_name(bus_name),
        state,
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        art_url: String::new(),
        track_id: None,
        duration_ms: 0,
        caps: Default::default(),
        shuffle: false,
        repeat: RepeatMode::Off,
        url: String::new(),
        pid: None,
        alternates: Vec::new(),
    }
}

const SPOTIFY_NAME: &str = "org.mpris.MediaPlayer2.spotify";
const FIREFOX_NAME: &str = "org.mpris.MediaPlayer2.firefox.instance123";
const CHROMIUM_NAME: &str = "org.mpris.MediaPlayer2.chromium.instance456";

#[test]
fn spotify_maps_metadata_capabilities_and_length() {
    let player = parse(SPOTIFY);
    assert_eq!(player.bus_name, SPOTIFY_NAME);
    assert_eq!(player.name, "Spotify");
    assert_eq!(player.state, PlaybackState::Playing);
    assert_eq!(player.title, "Sample Song");
    assert_eq!(player.artist, "Sample Artist");
    assert_eq!(player.album, "Sample Album");
    assert!(player.art_url.starts_with("https://i.scdn.co/image/"));
    assert_eq!(
        player.track_id.as_deref(),
        Some("/com/spotify/track/sampletrack0000000001")
    );
    assert_eq!(player.duration_ms, 214_026);
    assert!(player.caps.can_control && player.caps.can_seek);
    assert!(player.caps.can_next && player.caps.can_previous);
    assert!(player.shuffle);
    assert_eq!(player.repeat, RepeatMode::All);
}

#[test]
fn firefox_youtube_uses_the_channel_as_artist_and_has_no_album_or_length() {
    let player = parse(FIREFOX);
    assert_eq!(player.name, "Mozilla Firefox");
    assert_eq!(player.title, "Sample video title");
    assert_eq!(player.artist, "Sample Channel");
    assert_eq!(player.album, "");
    assert_eq!(player.art_url, "file:///tmp/firefox_mpris_thumb12345.png");
    assert_eq!(player.duration_ms, 0, "a missing length means unknown");
    assert!(player.caps.can_seek);
    assert_eq!(player.repeat, RepeatMode::Off);
}

#[test]
fn chromium_netflix_has_empty_artist_and_album_and_no_track_id() {
    let player = parse(CHROMIUM);
    assert_eq!(player.name, "Chromium");
    assert_eq!(player.title, "Sample Show: Episode 1");
    assert_eq!(player.artist, "");
    assert_eq!(player.album, "");
    assert_eq!(player.art_url, "");
    assert_eq!(player.track_id, None, "NoTrack is treated as no track");
    assert!(!player.caps.can_next);
    assert!(!player.caps.can_previous);
}

#[test]
fn missing_identity_falls_back_to_the_bus_suffix() {
    let mut fixture = load(FIREFOX);
    fixture.root.remove("Identity");
    let player = parse_player(&fixture.bus_name, &fixture.root, &fixture.player);
    assert_eq!(player.name, "Firefox");
}

#[test]
fn fallback_names_drop_the_instance_part_and_capitalise() {
    assert_eq!(
        fallback_name("org.mpris.MediaPlayer2.firefox.instance123"),
        "Firefox"
    );
    assert_eq!(
        fallback_name("org.mpris.MediaPlayer2.chromium.instance456"),
        "Chromium"
    );
    assert_eq!(fallback_name("org.mpris.MediaPlayer2.vlc"), "Vlc");
    assert_eq!(
        fallback_name("org.mpris.MediaPlayer2.mpv.instance"),
        "Mpv.instance"
    );
}

#[test]
fn only_player_bus_names_are_listed() {
    assert!(is_player_bus_name(SPOTIFY_NAME));
    assert!(is_player_bus_name(FIREFOX_NAME));
    assert!(!is_player_bus_name("org.mpris.MediaPlayer2.playerctld"));
    assert!(!is_player_bus_name("org.freedesktop.DBus"));
    assert!(!is_player_bus_name("org.mpris.MediaPlayer2."));
}

#[test]
fn missing_properties_map_to_stopped_and_no_capabilities() {
    let player = parse_player(SPOTIFY_NAME, &PropMap::new(), &PropMap::new());
    assert_eq!(player.state, PlaybackState::Stopped);
    assert_eq!(player.title, "");
    assert_eq!(player.duration_ms, 0);
    assert_eq!(player.track_id, None);
    assert_eq!(player.repeat, RepeatMode::Off);
    assert_eq!(player.caps, Default::default());
}

#[test]
fn artist_as_a_plain_string_and_multi_artist_arrays_are_joined() {
    let mut player = PropMap::new();
    let mut metadata = PropMap::new();
    metadata.insert("xesam:artist".into(), PropValue::String(" Solo ".into()));
    player.insert("Metadata".into(), PropValue::Map(metadata));
    assert_eq!(
        parse_player(SPOTIFY_NAME, &PropMap::new(), &player).artist,
        "Solo"
    );

    let mut metadata = PropMap::new();
    metadata.insert(
        "xesam:artist".into(),
        PropValue::Strings(vec!["One".into(), "".into(), "Two".into()]),
    );
    let mut player = PropMap::new();
    player.insert("Metadata".into(), PropValue::Map(metadata));
    assert_eq!(
        parse_player(SPOTIFY_NAME, &PropMap::new(), &player).artist,
        "One, Two"
    );
}

#[test]
fn active_player_prefers_the_one_that_started_most_recently() {
    let mut tracker = ActiveTracker::default();
    let first = vec![
        named(CHROMIUM_NAME, PlaybackState::Paused),
        named(SPOTIFY_NAME, PlaybackState::Playing),
    ];
    tracker.observe(&first);
    assert_eq!(tracker.choose_active(&first, None), Some(1));

    let second = vec![
        named(CHROMIUM_NAME, PlaybackState::Playing),
        named(SPOTIFY_NAME, PlaybackState::Playing),
    ];
    tracker.observe(&second);
    assert_eq!(
        tracker.choose_active(&second, None),
        Some(0),
        "chromium started after spotify was already playing"
    );
}

#[test]
fn active_player_keeps_a_selection_while_it_exists() {
    let players = vec![
        named(CHROMIUM_NAME, PlaybackState::Playing),
        named(SPOTIFY_NAME, PlaybackState::Paused),
    ];
    let mut tracker = ActiveTracker::default();
    tracker.observe(&players);
    assert_eq!(tracker.choose_active(&players, Some(SPOTIFY_NAME)), Some(1));
    assert_eq!(
        tracker.choose_active(&players, Some("org.mpris.MediaPlayer2.gone")),
        Some(0),
        "a selection that vanished is ignored"
    );
}

#[test]
fn with_nothing_playing_the_last_player_that_played_wins() {
    let mut tracker = ActiveTracker::default();
    tracker.observe(&[
        named(CHROMIUM_NAME, PlaybackState::Playing),
        named(SPOTIFY_NAME, PlaybackState::Stopped),
    ]);
    tracker.observe(&[
        named(CHROMIUM_NAME, PlaybackState::Paused),
        named(SPOTIFY_NAME, PlaybackState::Stopped),
    ]);
    tracker.observe(&[
        named(CHROMIUM_NAME, PlaybackState::Paused),
        named(SPOTIFY_NAME, PlaybackState::Playing),
    ]);
    tracker.observe(&[
        named(CHROMIUM_NAME, PlaybackState::Paused),
        named(SPOTIFY_NAME, PlaybackState::Paused),
    ]);
    let players = vec![
        named(CHROMIUM_NAME, PlaybackState::Paused),
        named(SPOTIFY_NAME, PlaybackState::Paused),
    ];
    assert_eq!(
        tracker.choose_active(&players, None),
        Some(1),
        "spotify played last even though chromium sorts first"
    );
}

#[test]
fn with_no_history_the_first_player_by_name_wins() {
    let players = vec![
        named(CHROMIUM_NAME, PlaybackState::Stopped),
        named(SPOTIFY_NAME, PlaybackState::Stopped),
    ];
    let tracker = ActiveTracker::default();
    assert_eq!(tracker.choose_active(&players, None), Some(0));
    assert_eq!(tracker.choose_active(&[], None), None);
}

#[test]
fn a_vanished_player_is_forgotten_by_the_rule() {
    let mut tracker = ActiveTracker::default();
    tracker.observe(&[named(SPOTIFY_NAME, PlaybackState::Playing)]);
    tracker.observe(&[named(CHROMIUM_NAME, PlaybackState::Stopped)]);
    let players = vec![named(CHROMIUM_NAME, PlaybackState::Stopped)];
    assert_eq!(tracker.choose_active(&players, None), Some(0));
}

#[test]
fn snapshot_describes_the_active_spotify_player() {
    let spotify = parse(SPOTIFY);
    let firefox = parse(FIREFOX);
    let players = vec![firefox, spotify];
    let snapshot = build_snapshot(SnapshotInput {
        players: &players,
        active: Some(1),
        positions_us: &[None, Some(42_315_000)],
        window_keys: false,
        volume: Some(0.45),
        muted: Some(false),
        now_ms: 1_000,
    });
    assert!(snapshot.available);
    assert_eq!(snapshot.active_player_id, SPOTIFY_NAME);
    assert_eq!(snapshot.title, "Sample Song");
    assert_eq!(snapshot.artist, "Sample Artist");
    assert_eq!(snapshot.state, PlaybackState::Playing);
    assert_eq!(snapshot.position_ms, 42_315);
    assert_eq!(snapshot.position_updated_at_ms, 1_000);
    assert_eq!(snapshot.duration_ms, 214_026);
    assert_eq!(snapshot.artwork_id, artwork_id(&players[1].art_url));
    assert_eq!(snapshot.players.len(), 2);
    assert_eq!(snapshot.players[0].name, "Mozilla Firefox");
    assert_eq!(snapshot.volume, Some(0.45));
    assert_eq!(snapshot.muted, Some(false));
    assert!(snapshot.can_control && snapshot.can_shuffle && snapshot.can_repeat);
}

#[test]
fn snapshot_for_netflix_has_no_artwork_and_unknown_duration() {
    let chromium = parse(CHROMIUM);
    let players = vec![chromium];
    let snapshot = build_snapshot(SnapshotInput {
        players: &players,
        active: Some(0),
        positions_us: &[Some(305_000_000)],
        window_keys: false,
        volume: None,
        muted: None,
        now_ms: 5,
    });
    assert_eq!(snapshot.title, "Sample Show: Episode 1");
    assert_eq!(snapshot.artwork_id, "");
    assert_eq!(snapshot.duration_ms, 0);
    assert_eq!(snapshot.position_ms, 305_000);
    assert!(!snapshot.can_next);
    assert_eq!(snapshot.volume, None, "unknown volume stays absent");
}

#[test]
fn snapshot_with_no_players_is_available_and_empty() {
    let snapshot = build_snapshot(SnapshotInput {
        players: &[],
        active: None,
        positions_us: &[None],
        window_keys: false,
        volume: None,
        muted: None,
        now_ms: 9,
    });
    assert!(snapshot.available);
    assert!(snapshot.players.is_empty());
    assert_eq!(snapshot.title, "");
    assert_eq!(snapshot.state, PlaybackState::Stopped);
    assert!(!snapshot.can_control);
}

#[test]
fn position_is_clamped_to_the_known_duration_and_never_negative() {
    let spotify = parse(SPOTIFY);
    let players = vec![spotify];
    let past_end = build_snapshot(SnapshotInput {
        players: &players,
        active: Some(0),
        positions_us: &[Some(999_000_000_000)],
        window_keys: false,
        volume: None,
        muted: None,
        now_ms: 1,
    });
    assert_eq!(past_end.position_ms, 214_026);
    let negative = build_snapshot(SnapshotInput {
        players: &players,
        active: Some(0),
        positions_us: &[Some(-5)],
        window_keys: false,
        volume: None,
        muted: None,
        now_ms: 1,
    });
    assert_eq!(negative.position_ms, 0);
}

#[test]
fn play_pause_and_navigation_map_to_mpris_methods() {
    let spotify = parse(SPOTIFY);
    assert_eq!(
        plan_player_call(&MediaCommand::Play, &spotify),
        Ok(PlayerCall::Method("Play"))
    );
    assert_eq!(
        plan_player_call(&MediaCommand::PlayPause, &spotify),
        Ok(PlayerCall::Method("PlayPause"))
    );
    assert_eq!(
        plan_player_call(&MediaCommand::Next, &spotify),
        Ok(PlayerCall::Method("Next"))
    );
    assert_eq!(
        plan_player_call(&MediaCommand::Previous, &spotify),
        Ok(PlayerCall::Method("Previous"))
    );
    assert_eq!(
        plan_player_call(&MediaCommand::Stop, &spotify),
        Ok(PlayerCall::Method("Stop"))
    );
}

#[test]
fn actions_the_player_disallows_are_unsupported_before_any_call() {
    let netflix = parse(CHROMIUM);
    assert_eq!(
        plan_player_call(&MediaCommand::Next, &netflix),
        Err(MediaError::Unsupported)
    );
    assert_eq!(
        plan_player_call(&MediaCommand::Previous, &netflix),
        Err(MediaError::Unsupported)
    );
    let mut silent = netflix.clone();
    silent.caps.can_seek = false;
    assert_eq!(
        plan_player_call(&MediaCommand::SeekBy { offset_ms: 1 }, &silent),
        Err(MediaError::Unsupported)
    );
}

#[test]
fn seeking_uses_the_track_id_or_falls_back_without_one() {
    let spotify = parse(SPOTIFY);
    assert_eq!(
        plan_player_call(&MediaCommand::SeekBy { offset_ms: -15_000 }, &spotify),
        Ok(PlayerCall::Seek(-15_000_000))
    );
    assert_eq!(
        plan_player_call(
            &MediaCommand::SeekTo {
                position_ms: 90_000
            },
            &spotify
        ),
        Ok(PlayerCall::SetPosition {
            track_id: "/com/spotify/track/sampletrack0000000001".into(),
            position_us: 90_000_000,
        })
    );
    let netflix = parse(CHROMIUM);
    assert_eq!(netflix.track_id, None);
    assert_eq!(
        plan_player_call(
            &MediaCommand::SeekTo {
                position_ms: 90_000
            },
            &netflix
        ),
        Ok(PlayerCall::SeekToAbsolute(90_000_000))
    );
}

#[test]
fn shuffle_and_repeat_become_property_writes() {
    let spotify = parse(SPOTIFY);
    assert_eq!(
        plan_player_call(&MediaCommand::SetShuffle(false), &spotify),
        Ok(PlayerCall::SetProperty {
            name: "Shuffle",
            value: PropValue::Bool(false),
        })
    );
    assert_eq!(
        plan_player_call(&MediaCommand::SetRepeat(RepeatMode::Track), &spotify),
        Ok(PlayerCall::SetProperty {
            name: "LoopStatus",
            value: PropValue::String("Track".into()),
        })
    );
    assert_eq!(
        plan_player_call(&MediaCommand::SetRepeat(RepeatMode::All), &spotify),
        Ok(PlayerCall::SetProperty {
            name: "LoopStatus",
            value: PropValue::String("Playlist".into()),
        })
    );
}

#[test]
fn system_commands_are_not_player_calls() {
    let spotify = parse(SPOTIFY);
    for command in [
        MediaCommand::SetVolume(0.5),
        MediaCommand::SetMute(true),
        MediaCommand::SelectPlayer(SPOTIFY_NAME.into()),
    ] {
        assert_eq!(
            plan_player_call(&command, &spotify),
            Err(MediaError::Unsupported)
        );
    }
}

#[test]
fn the_notrack_placeholder_constant_matches_the_fixture() {
    let fixture = load(CHROMIUM);
    let track = fixture.player["Metadata"].clone();
    let PropValue::Map(metadata) = track else {
        panic!("metadata is a map");
    };
    assert_eq!(
        metadata["mpris:trackid"],
        PropValue::ObjectPath(NO_TRACK.to_string())
    );
}

const PLASMA_NAME: &str = "org.mpris.MediaPlayer2.plasma-browser-integration";
const SPOTIFY_SOURCE: &str = "org.mpris.MediaPlayer2.spotify";

fn with_metadata(
    bus_name: &str,
    state: PlaybackState,
    title: &str,
    pairs: &[(&str, PropValue)],
) -> PlayerInfo {
    let mut info = named(bus_name, state);
    info.title = title.to_string();
    info.caps = deck_host::media::mpris::Capabilities {
        can_control: true,
        can_play: true,
        can_pause: true,
        can_seek: true,
        can_next: true,
        can_previous: true,
        can_shuffle: true,
        can_repeat: true,
        can_raise: false,
    };
    for (key, value) in pairs {
        match *key {
            "xesam:artist" => info.artist = value.as_str().unwrap_or("").to_string(),
            "xesam:url" => info.url = value.as_str().unwrap_or("").to_string(),
            "kde:pid" => info.pid = value.as_i64().map(|pid| pid as u64),
            _ => {}
        }
    }
    info
}

#[test]
fn a_leading_notification_counter_is_removed_and_other_parentheses_stay() {
    assert_eq!(
        strip_notification_counter("(3524) My First Ever - YouTube"),
        "My First Ever - YouTube"
    );
    assert_eq!(strip_notification_counter("(Live) Mix"), "(Live) Mix");
    assert_eq!(strip_notification_counter("Song (2020)"), "Song (2020)");
    assert_eq!(strip_notification_counter("(12)"), "(12)");
}

#[test]
fn the_site_names_a_bare_browser_source() {
    assert_eq!(
        site_name("https://www.youtube.com/watch?v=abc").as_deref(),
        Some("YouTube")
    );
    assert_eq!(
        site_name("https://music.youtube.com/x").as_deref(),
        Some("YouTube Music")
    );
    assert_eq!(
        site_name("https://www.example.com/a").as_deref(),
        Some("Example")
    );
    assert_eq!(site_name("file:///home/user/a.mp4"), None);
    assert_eq!(site_name(""), None);
    assert!(is_bare_browser_name("Chrome"));
    assert!(is_bare_browser_name("Mozilla Firefox"));
    assert!(!is_bare_browser_name("Spotify"));
}

#[test]
fn one_youtube_tab_seen_by_chromium_and_plasma_is_one_source() {
    let chromium = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance3524",
        PlaybackState::Playing,
        "(3524) My First Ever GTA VI Speedrun - YouTube",
        &[],
    );
    let plasma = with_metadata(
        PLASMA_NAME,
        PlaybackState::Playing,
        "My First Ever GTA VI Speedrun",
        &[
            ("xesam:artist", PropValue::String("DarkViperAU".into())),
            (
                "xesam:url",
                PropValue::String("https://www.youtube.com/watch?v=abc".into()),
            ),
            ("kde:pid", PropValue::I64(3524)),
        ],
    );
    let merged = merge_duplicate_sources(vec![chromium, plasma]);
    assert_eq!(merged.len(), 1);
    let source = &merged[0];
    assert_eq!(
        source.bus_name, PLASMA_NAME,
        "the richer member is the source"
    );
    assert_eq!(source.name, "YouTube");
    assert_eq!(source.title, "My First Ever GTA VI Speedrun");
    assert_eq!(source.artist, "DarkViperAU");
    assert_eq!(source.alternates.len(), 1);
    assert_eq!(
        source.alternates[0].bus_name,
        "org.mpris.MediaPlayer2.chromium.instance3524"
    );
}

#[test]
fn the_same_title_from_two_browser_players_is_one_source_without_a_pid() {
    let chromium = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance9",
        PlaybackState::Paused,
        "Lecture 4 - YouTube",
        &[],
    );
    let plasma = with_metadata(PLASMA_NAME, PlaybackState::Paused, "Lecture 4", &[]);
    assert_eq!(merge_duplicate_sources(vec![chromium, plasma]).len(), 1);
}

#[test]
fn different_tabs_and_different_apps_stay_separate() {
    let tab_one = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance1",
        PlaybackState::Playing,
        "First video",
        &[],
    );
    let tab_two = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance2",
        PlaybackState::Playing,
        "Second video",
        &[],
    );
    let spotify = with_metadata(SPOTIFY_SOURCE, PlaybackState::Playing, "First video", &[]);
    let merged = merge_duplicate_sources(vec![tab_one, tab_two, spotify]);
    assert_eq!(merged.len(), 3);
    assert!(merged.iter().all(|source| source.alternates.is_empty()));
}

#[test]
fn a_lone_browser_source_takes_its_site_name_when_it_has_a_url() {
    let mut chromium = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance5",
        PlaybackState::Playing,
        "Clip",
        &[(
            "xesam:url",
            PropValue::String("https://www.youtube.com/watch?v=q".into()),
        )],
    );
    chromium.name = "Chrome".into();
    let merged = merge_duplicate_sources(vec![chromium]);
    assert_eq!(merged[0].name, "YouTube");
}

#[test]
fn control_falls_back_to_the_alternate_that_accepts_the_command() {
    let chromium = with_metadata(
        "org.mpris.MediaPlayer2.chromium.instance7",
        PlaybackState::Playing,
        "Clip",
        &[],
    );
    let mut plasma = with_metadata(
        PLASMA_NAME,
        PlaybackState::Playing,
        "Clip",
        &[("xesam:artist", PropValue::String("Someone".into()))],
    );
    plasma.caps.can_pause = false;
    let merged = merge_duplicate_sources(vec![chromium, plasma]);
    let (member, call) =
        plan_on_group(&MediaCommand::Pause, &merged[0]).expect("a member accepts pause");
    assert_eq!(member.bus_name, "org.mpris.MediaPlayer2.chromium.instance7");
    assert_eq!(call, PlayerCall::Method("Pause"));
}

const CHROME_TAB_NAME: &str = "org.mpris.MediaPlayer2.chromium.instance3524";

fn snapshot_of(players: &[PlayerInfo]) -> deck_host::media::MediaSnapshotData {
    build_snapshot(SnapshotInput {
        players,
        active: Some(0),
        positions_us: &[Some(61_000_000)],
        window_keys: false,
        volume: None,
        muted: None,
        now_ms: 1,
    })
}

#[test]
fn plasma_entry_offers_seek_and_repeat_but_not_shuffle_or_next() {
    let player = parse(YOUTUBE_PLASMA);
    assert!(player.caps.can_control && player.caps.can_seek);
    assert!(player.caps.can_play && player.caps.can_pause);
    assert!(!player.caps.can_next && !player.caps.can_previous);
    assert!(
        !player.caps.can_shuffle,
        "no Shuffle property, so no shuffle"
    );
    assert!(player.caps.can_repeat, "LoopStatus is published");
}

#[test]
fn chromium_alone_for_the_youtube_tab_has_seek_but_no_shuffle_or_repeat() {
    let player = parse(YOUTUBE_CHROME);
    assert!(player.caps.can_control && player.caps.can_seek);
    assert!(!player.caps.can_next && !player.caps.can_previous);
    assert!(!player.caps.can_shuffle && !player.caps.can_repeat);
    let snapshot = snapshot_of(&[player]);
    assert!(snapshot.can_seek && snapshot.can_control);
    assert!(!snapshot.can_shuffle && !snapshot.can_repeat);
}

#[test]
fn two_entries_of_one_tab_offer_seek_and_repeat_but_not_shuffle_or_next() {
    let merged = merge_duplicate_sources(vec![parse(YOUTUBE_PLASMA), parse(YOUTUBE_CHROME)]);
    assert_eq!(merged.len(), 1, "one tab is one source");
    let snapshot = snapshot_of(&merged);
    assert!(snapshot.can_control && snapshot.can_seek);
    assert!(!snapshot.can_next && !snapshot.can_previous);
    assert!(!snapshot.can_shuffle, "shuffle would do nothing");
    assert!(snapshot.can_repeat);
    assert!(!snapshot.shuffle);
    assert_eq!(snapshot.repeat, RepeatMode::Off);
}

#[test]
fn spotify_alone_offers_every_control_in_the_snapshot() {
    let snapshot = snapshot_of(&[parse(SPOTIFY)]);
    assert!(snapshot.can_control && snapshot.can_seek);
    assert!(snapshot.can_next && snapshot.can_previous);
    assert!(snapshot.can_shuffle && snapshot.can_repeat);
    assert!(snapshot.shuffle);
    assert_eq!(snapshot.repeat, RepeatMode::All);
}

#[test]
fn next_that_only_an_alternate_can_do_is_offered_and_sent_to_it() {
    let mut chrome = parse(YOUTUBE_CHROME);
    chrome.caps.can_next = true;
    let merged = merge_duplicate_sources(vec![parse(YOUTUBE_PLASMA), chrome]);
    assert_eq!(merged.len(), 1);
    assert!(!merged[0].caps.can_next, "the primary still refuses");
    assert!(snapshot_of(&merged).can_next, "an alternate accepts it");
    let (member, call) =
        plan_on_group(&MediaCommand::Next, &merged[0]).expect("an alternate accepts next");
    assert_eq!(member.bus_name, CHROME_TAB_NAME);
    assert_eq!(call, PlayerCall::Method("Next"));
}

#[test]
fn shuffle_state_comes_from_the_member_that_would_set_it() {
    // the primary cannot shuffle; the alternate can and is on: that member's state is shown
    let mut chrome = parse(YOUTUBE_CHROME);
    chrome.caps.can_shuffle = true;
    chrome.shuffle = true;
    let merged = merge_duplicate_sources(vec![parse(YOUTUBE_PLASMA), chrome]);
    let snapshot = snapshot_of(&merged);
    assert!(snapshot.can_shuffle);
    assert!(snapshot.shuffle, "the alternate is the one that shuffles");
    let (member, _) = plan_on_group(&MediaCommand::SetShuffle(false), &merged[0])
        .expect("the alternate accepts SetShuffle");
    assert_eq!(member.bus_name, CHROME_TAB_NAME);
}

#[test]
fn shuffle_state_of_the_primary_wins_when_the_primary_can_shuffle() {
    let mut plasma = parse(YOUTUBE_PLASMA);
    plasma.caps.can_shuffle = true;
    plasma.shuffle = false;
    let mut chrome = parse(YOUTUBE_CHROME);
    chrome.caps.can_shuffle = true;
    chrome.shuffle = true;
    let merged = merge_duplicate_sources(vec![plasma, chrome]);
    let snapshot = snapshot_of(&merged);
    assert!(snapshot.can_shuffle);
    assert!(!snapshot.shuffle, "the primary is the member that is used");
}

#[test]
fn repeat_state_comes_from_the_member_that_would_set_it() {
    // the primary publishes no LoopStatus; the alternate does and is on Track
    let mut plasma = parse(YOUTUBE_PLASMA);
    plasma.caps.can_repeat = false;
    let mut chrome = parse(YOUTUBE_CHROME);
    chrome.caps.can_repeat = true;
    chrome.repeat = RepeatMode::Track;
    let merged = merge_duplicate_sources(vec![plasma, chrome]);
    let snapshot = snapshot_of(&merged);
    assert!(snapshot.can_repeat);
    assert_eq!(snapshot.repeat, RepeatMode::Track);
}

#[test]
fn set_shuffle_is_refused_for_a_player_without_shuffle() {
    let plasma = parse(YOUTUBE_PLASMA);
    assert_eq!(
        plan_player_call(&MediaCommand::SetShuffle(true), &plasma),
        Err(MediaError::Unsupported)
    );
    let chrome = parse(YOUTUBE_CHROME);
    assert_eq!(
        plan_player_call(&MediaCommand::SetShuffle(true), &chrome),
        Err(MediaError::Unsupported)
    );
    let merged = merge_duplicate_sources(vec![plasma, chrome]);
    assert_eq!(
        plan_on_group(&MediaCommand::SetShuffle(true), &merged[0]).map(|(_, call)| call),
        Err(MediaError::Unsupported)
    );
}

#[test]
fn set_repeat_works_where_loop_status_is_published() {
    let plasma = parse(YOUTUBE_PLASMA);
    assert_eq!(
        plan_player_call(&MediaCommand::SetRepeat(RepeatMode::Track), &plasma),
        Ok(PlayerCall::SetProperty {
            name: "LoopStatus",
            value: PropValue::String("Track".into()),
        })
    );
    let chrome = parse(YOUTUBE_CHROME);
    assert_eq!(
        plan_player_call(&MediaCommand::SetRepeat(RepeatMode::Track), &chrome),
        Err(MediaError::Unsupported)
    );
}

#[test]
fn can_raise_is_read_from_the_root_interface() {
    // the plasma entry reports CanRaise true; the Chromium entry does too
    assert!(parse(YOUTUBE_PLASMA).caps.can_raise);
    assert!(parse(YOUTUBE_CHROME).caps.can_raise);
}

#[test]
fn youtube_video_offers_the_window_keys() {
    use deck_host::media::kwin::offers_window_keys;
    assert!(offers_window_keys(&parse(YOUTUBE_PLASMA)));
    let merged = merge_duplicate_sources(vec![parse(YOUTUBE_PLASMA), parse(YOUTUBE_CHROME)]);
    assert!(
        offers_window_keys(&merged[0]),
        "the merged tab is the same video"
    );
}

#[test]
fn shorts_music_and_other_sites_do_not_offer_the_window_keys() {
    use deck_host::media::kwin::offers_window_keys;
    for url in [
        "https://www.youtube.com/shorts/sample",
        "https://music.youtube.com/watch?v=sample",
        "https://example.com/watch?v=sample",
    ] {
        let mut player = parse(YOUTUBE_PLASMA);
        player.url = url.to_string();
        assert!(!offers_window_keys(&player), "{url}");
    }
}

#[test]
fn a_website_names_the_browser_as_the_browser_calls_itself() {
    for (identity, app) in [
        ("Chrome", "Chrome"),
        ("Brave", "Brave"),
        ("Google Chrome", "Chrome"),
        ("Brave Browser", "Brave"),
        ("Something else", "Chromium"),
    ] {
        let mut chrome = parse(YOUTUBE_CHROME);
        chrome.name = identity.to_string();
        let merged = merge_duplicate_sources(vec![parse(YOUTUBE_PLASMA), chrome]);
        let told = (merged[0].name.as_str(), merged[0].app.as_str());
        assert_eq!(told, ("YouTube", app));
    }
}
