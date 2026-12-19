//! Pure MPRIS mapping: property values to player records, the active player
//! rule, command planning, and snapshot assembly. No D-Bus types appear here,
//! so every rule is testable without a bus.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::collections::{HashMap, HashSet};

use deck_protocol::{PlaybackState, RepeatMode};

use super::artwork::artwork_id;
use super::{MediaCommand, MediaError, MediaPlayerData, MediaSnapshotData};

pub const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
pub const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
/// `playerctld` republishes the other players, so listing it would duplicate them.
const PROXY_NAMES: [&str; 1] = ["org.mpris.MediaPlayer2.playerctld"];

/// A D-Bus property value, with the wire types this backend reads.
#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    String(String),
    Strings(Vec<String>),
    I64(i64),
    U64(u64),
    F64(f64),
    Bool(bool),
    ObjectPath(String),
    Map(PropMap),
}

pub type PropMap = HashMap<String, PropValue>;

impl PropValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::I64(value) => Some(*value),
            Self::U64(value) => i64::try_from(*value).ok(),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_object_path(&self) -> Option<&str> {
        match self {
            Self::ObjectPath(path) => Some(path),
            _ => None,
        }
    }
}

fn prop_str<'a>(map: &'a PropMap, key: &str) -> Option<&'a str> {
    map.get(key).and_then(PropValue::as_str)
}

fn prop_bool(map: &PropMap, key: &str) -> bool {
    map.get(key).and_then(PropValue::as_bool).unwrap_or(false)
}

/// Whether a bus name is a player that this backend should list.
pub fn is_player_bus_name(bus_name: &str) -> bool {
    bus_name.len() > MPRIS_PREFIX.len()
        && bus_name.starts_with(MPRIS_PREFIX)
        && !PROXY_NAMES.contains(&bus_name)
}

/// Display name used when the player does not publish `Identity`: the bus name
/// suffix without `.instanceNNN`, with the first letter capitalised.
pub fn fallback_name(bus_name: &str) -> String {
    let suffix = bus_name.strip_prefix(MPRIS_PREFIX).unwrap_or(bus_name);
    let base = match suffix.rfind(".instance") {
        Some(index) => {
            let digits = &suffix[index + ".instance".len()..];
            if !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
                &suffix[..index]
            } else {
                suffix
            }
        }
        None => suffix,
    };
    let mut chars = base.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Media player".to_string(),
    }
}

/// Identity from the root interface, else the fallback name.
pub fn display_name(bus_name: &str, root: &PropMap) -> String {
    match prop_str(root, "Identity").map(str::trim) {
        Some(identity) if !identity.is_empty() => identity.to_string(),
        _ => fallback_name(bus_name),
    }
}

/// Player capabilities. A missing `Can*` property counts as not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub can_control: bool,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
}

/// One player as read from its MPRIS properties. `Position` is not here: it is
/// read only for the active player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    pub bus_name: String,
    pub name: String,
    pub state: PlaybackState,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art_url: String,
    /// `None` when the player publishes no track or the NoTrack placeholder.
    pub track_id: Option<String>,
    pub duration_ms: u64,
    pub caps: Capabilities,
    pub shuffle: bool,
    pub repeat: RepeatMode,
}

/// Build a player record from the root and player interface properties.
/// Missing properties fall back to empty or off values.
pub fn parse_player(bus_name: &str, root: &PropMap, player: &PropMap) -> PlayerInfo {
    let empty = PropMap::new();
    let metadata = match player.get("Metadata") {
        Some(PropValue::Map(map)) => map,
        _ => &empty,
    };
    let track_id = metadata
        .get("mpris:trackid")
        .and_then(PropValue::as_object_path)
        .filter(|path| !path.is_empty() && *path != NO_TRACK)
        .map(str::to_string);
    let length_us = metadata
        .get("mpris:length")
        .and_then(PropValue::as_i64)
        .unwrap_or(0);

    PlayerInfo {
        bus_name: bus_name.to_string(),
        name: display_name(bus_name, root),
        state: playback_state(prop_str(player, "PlaybackStatus").unwrap_or("")),
        title: prop_str(metadata, "xesam:title")
            .unwrap_or("")
            .trim()
            .to_string(),
        artist: metadata
            .get("xesam:artist")
            .map(artist_text)
            .unwrap_or_default(),
        album: prop_str(metadata, "xesam:album")
            .unwrap_or("")
            .trim()
            .to_string(),
        art_url: prop_str(metadata, "mpris:artUrl")
            .unwrap_or("")
            .trim()
            .to_string(),
        track_id,
        duration_ms: duration_ms_from_us(length_us),
        caps: Capabilities {
            can_control: prop_bool(player, "CanControl"),
            can_play: prop_bool(player, "CanPlay"),
            can_pause: prop_bool(player, "CanPause"),
            can_seek: prop_bool(player, "CanSeek"),
            can_next: prop_bool(player, "CanGoNext"),
            can_previous: prop_bool(player, "CanGoPrevious"),
        },
        shuffle: prop_bool(player, "Shuffle"),
        repeat: repeat_from_loop(prop_str(player, "LoopStatus").unwrap_or("None")),
    }
}

/// `xesam:artist` is a string array in MPRIS. Some players send one string.
fn artist_text(value: &PropValue) -> String {
    match value {
        PropValue::String(text) => text.trim().to_string(),
        PropValue::Strings(names) => names
            .iter()
            .map(|name| name.trim())
            .filter(|name| !name.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

pub fn playback_state(status: &str) -> PlaybackState {
    match status {
        "Playing" => PlaybackState::Playing,
        "Paused" => PlaybackState::Paused,
        _ => PlaybackState::Stopped,
    }
}

pub fn repeat_from_loop(status: &str) -> RepeatMode {
    match status {
        "Track" => RepeatMode::Track,
        "Playlist" => RepeatMode::All,
        _ => RepeatMode::Off,
    }
}

pub fn loop_status(mode: RepeatMode) -> &'static str {
    match mode {
        RepeatMode::Track => "Track",
        RepeatMode::All => "Playlist",
        RepeatMode::Off | RepeatMode::Unspecified => "None",
    }
}

/// MPRIS lengths are microseconds. Zero or negative means unknown.
pub fn duration_ms_from_us(length_us: i64) -> u64 {
    u64::try_from(length_us / 1000).unwrap_or(0)
}

/// Artwork id and URL for the player, when the URL is one this backend loads.
pub fn artwork_source(player: &PlayerInfo) -> Option<(String, String)> {
    let url = player.art_url.as_str();
    if url.starts_with("file://") || url.starts_with("https://") {
        Some((artwork_id(url), url.to_string()))
    } else {
        None
    }
}

/// Remembers which players were playing when, so the active player rule can
/// pick the one that started most recently. Updated once per snapshot.
#[derive(Debug, Default)]
pub struct ActiveTracker {
    tick: u64,
    last_playing: Option<String>,
    /// Tick at which each player last changed to Playing. Removed when it stops.
    playing_since: HashMap<String, u64>,
    /// Tick of the most recent sample in which each player was Playing.
    last_active: HashMap<String, u64>,
}

impl ActiveTracker {
    pub fn observe(&mut self, players: &[PlayerInfo]) {
        self.tick += 1;
        let present: HashSet<&str> = players.iter().map(|p| p.bus_name.as_str()).collect();
        self.playing_since
            .retain(|name, _| present.contains(name.as_str()));
        self.last_active
            .retain(|name, _| present.contains(name.as_str()));
        if self
            .last_playing
            .as_deref()
            .is_some_and(|name| !present.contains(name))
        {
            self.last_playing = None;
        }
        for player in players {
            if player.state == PlaybackState::Playing {
                if !self.playing_since.contains_key(&player.bus_name) {
                    self.playing_since
                        .insert(player.bus_name.clone(), self.tick);
                    self.last_playing = Some(player.bus_name.clone());
                }
                self.last_active.insert(player.bus_name.clone(), self.tick);
            } else {
                self.playing_since.remove(&player.bus_name);
            }
        }
    }

    /// Index of the active player. Order: the selection while it exists, the
    /// playing player that started most recently, the last player that started
    /// playing, the most recently active one, then the first by name.
    pub fn choose_active(&self, players: &[PlayerInfo], selected: Option<&str>) -> Option<usize> {
        if let Some(index) =
            selected.and_then(|name| players.iter().position(|p| p.bus_name == name))
        {
            return Some(index);
        }
        let playing = (0..players.len()).filter(|&i| players[i].state == PlaybackState::Playing);
        if let Some(index) = best_by(players, playing, |name| {
            self.playing_since.get(name).copied().unwrap_or(0)
        }) {
            return Some(index);
        }
        if let Some(index) = self
            .last_playing
            .as_deref()
            .and_then(|name| players.iter().position(|p| p.bus_name == name))
        {
            return Some(index);
        }
        best_by(players, 0..players.len(), |name| {
            self.last_active.get(name).copied().unwrap_or(0)
        })
    }
}

/// Index with the largest key. Ties go to the smaller bus name.
fn best_by(
    players: &[PlayerInfo],
    candidates: impl Iterator<Item = usize>,
    key: impl Fn(&str) -> u64,
) -> Option<usize> {
    candidates.min_by(|&a, &b| {
        key(&players[b].bus_name)
            .cmp(&key(&players[a].bus_name))
            .then_with(|| players[a].bus_name.cmp(&players[b].bus_name))
    })
}

/// A D-Bus call that carries out one control on one player.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCall {
    /// A method on `org.mpris.MediaPlayer2.Player` without arguments.
    Method(&'static str),
    /// `Seek`, offset in microseconds.
    Seek(i64),
    /// `SetPosition` with the current track id, position in microseconds.
    SetPosition { track_id: String, position_us: i64 },
    /// Absolute target without a track id. The backend reads `Position` and
    /// sends `Seek` with the difference.
    SeekToAbsolute(i64),
    /// `Set` on `org.mpris.MediaPlayer2.Player`.
    SetProperty {
        name: &'static str,
        value: PropValue,
    },
}

/// Map a player control to its MPRIS call. Volume, mute and player selection
/// are not player calls and return `Unsupported` here.
pub fn plan_player_call(
    command: &MediaCommand,
    player: &PlayerInfo,
) -> Result<PlayerCall, MediaError> {
    let caps = player.caps;
    let allowed = |allowed: bool| {
        if allowed {
            Ok(())
        } else {
            Err(MediaError::Unsupported)
        }
    };
    match command {
        MediaCommand::Play => {
            allowed(caps.can_play)?;
            Ok(PlayerCall::Method("Play"))
        }
        MediaCommand::Pause => {
            allowed(caps.can_pause)?;
            Ok(PlayerCall::Method("Pause"))
        }
        MediaCommand::PlayPause => {
            allowed(caps.can_play || caps.can_pause)?;
            Ok(PlayerCall::Method("PlayPause"))
        }
        MediaCommand::Stop => {
            allowed(caps.can_control)?;
            Ok(PlayerCall::Method("Stop"))
        }
        MediaCommand::Next => {
            allowed(caps.can_next)?;
            Ok(PlayerCall::Method("Next"))
        }
        MediaCommand::Previous => {
            allowed(caps.can_previous)?;
            Ok(PlayerCall::Method("Previous"))
        }
        MediaCommand::SeekBy { offset_ms } => {
            allowed(caps.can_seek)?;
            Ok(PlayerCall::Seek(offset_ms.saturating_mul(1000)))
        }
        MediaCommand::SeekTo { position_ms } => {
            allowed(caps.can_seek)?;
            let position_us = i64::try_from(position_ms.saturating_mul(1000)).unwrap_or(i64::MAX);
            Ok(match &player.track_id {
                Some(track_id) => PlayerCall::SetPosition {
                    track_id: track_id.clone(),
                    position_us,
                },
                None => PlayerCall::SeekToAbsolute(position_us),
            })
        }
        MediaCommand::SetShuffle(on) => {
            allowed(caps.can_control)?;
            Ok(PlayerCall::SetProperty {
                name: "Shuffle",
                value: PropValue::Bool(*on),
            })
        }
        MediaCommand::SetRepeat(mode) => {
            allowed(caps.can_control)?;
            Ok(PlayerCall::SetProperty {
                name: "LoopStatus",
                value: PropValue::String(loop_status(*mode).to_string()),
            })
        }
        MediaCommand::SetVolume(_) | MediaCommand::SetMute(_) | MediaCommand::SelectPlayer(_) => {
            Err(MediaError::Unsupported)
        }
    }
}

/// Inputs for one snapshot. The caller has already read the players.
pub struct SnapshotInput<'a> {
    pub players: &'a [PlayerInfo],
    pub active: Option<usize>,
    /// Microseconds, read for the active player only.
    pub position_us: Option<i64>,
    pub volume: Option<f64>,
    pub muted: Option<bool>,
    pub now_ms: u64,
}

pub fn build_snapshot(input: SnapshotInput<'_>) -> MediaSnapshotData {
    let players = input
        .players
        .iter()
        .map(|player| MediaPlayerData {
            id: player.bus_name.clone(),
            name: player.name.clone(),
            state: player.state,
        })
        .collect();
    let mut data = MediaSnapshotData {
        players,
        volume: input.volume,
        muted: input.muted,
        position_updated_at_ms: input.now_ms,
        ..MediaSnapshotData::unavailable("")
    };
    data.available = true;
    data.unavailable_reason.clear();

    let Some(player) = input.active.and_then(|index| input.players.get(index)) else {
        return data;
    };
    data.active_player_id = player.bus_name.clone();
    data.title = player.title.clone();
    data.artist = player.artist.clone();
    data.album = player.album.clone();
    data.artwork_id = artwork_source(player).map(|(id, _)| id).unwrap_or_default();
    data.state = player.state;
    data.duration_ms = player.duration_ms;
    let position_ms = input
        .position_us
        .map(|us| u64::try_from(us.max(0) / 1000).unwrap_or(0))
        .unwrap_or(0);
    data.position_ms = if player.duration_ms > 0 {
        position_ms.min(player.duration_ms)
    } else {
        position_ms
    };
    data.can_control = player.caps.can_control;
    data.can_seek = player.caps.can_seek;
    data.can_next = player.caps.can_next;
    data.can_previous = player.caps.can_previous;
    data.can_shuffle = player.caps.can_control;
    data.can_repeat = player.caps.can_control;
    data.shuffle = player.shuffle;
    data.repeat = player.repeat;
    data
}
