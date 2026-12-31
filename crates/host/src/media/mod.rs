//! Media session state, controls, and artwork for the PC's current playback.
//!
//! Backends read the operating system's media session and apply controls.
//! `MediaService` samples a backend only while a phone watches the stream.

pub mod artwork;
pub mod kwin;
pub mod kwin_script;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod logos;
pub mod mock;
pub mod mpris;
pub mod mute;
pub mod service;
pub mod volume;
#[cfg(windows)]
pub mod windows;
pub mod windows_model;

use std::sync::Arc;

use async_trait::async_trait;
use deck_protocol::{
    MediaAction, MediaArtwork, MediaControlRequest, MediaPlayer, MediaSnapshot, MediaSource,
    PlaybackState, RepeatMode,
};
use thiserror::Error;

use crate::input::InputController;

pub use artwork::{ArtworkFetcher, ArtworkRoots, MAX_ARTWORK_BYTES, load_artwork_url};
pub use mock::MockMediaBackend;
pub use service::{MEDIA_RESAMPLE_DELAY, MEDIA_SAMPLE_INTERVAL, MediaService, MediaSettings};

/// Reason shown on the phone when the PC has no media backend yet.
pub const UNSUPPORTED_REASON: &str = "Media control is not set up on this PC yet.";
/// Reason shown when the Linux session bus cannot be reached.
pub const SESSION_REASON: &str =
    "Media control needs a desktop session. Start DrawerDeck from your desktop.";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MediaError {
    /// The backend cannot perform this action.
    #[error("media action is not supported")]
    Unsupported,

    /// Unknown player or artwork id.
    #[error("media item not found")]
    NotFound,

    /// Malformed control arguments.
    #[error("invalid media argument")]
    InvalidArgument,

    /// The operating system media session cannot be reached or failed.
    #[error("media unavailable: {0}")]
    Unavailable(String),
}

#[async_trait]
pub trait MediaBackend: Send + Sync {
    async fn snapshot(&self) -> MediaSnapshotData;
    /// The same as `snapshot`, with the PC's volume and mute read now, not from a short cache.
    async fn snapshot_now(&self) -> MediaSnapshotData {
        self.snapshot().await
    }
    async fn control(&self, request: MediaCommand) -> Result<(), MediaError>;
    async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPlayerData {
    pub id: String,
    pub name: String,
    pub state: PlaybackState,
}

/// Most sources one snapshot describes.
pub const MAX_SOURCES: usize = 8;
/// The most characters of a source's name, title and artist: a website chooses them.
const TEXT_CHARS: usize = 300;

pub(crate) fn cut(text: &str) -> String {
    text.chars().take(TEXT_CHARS).collect()
}

/// The places of the sources that get a card, in order: the first `MAX_SOURCES`, and
/// the active one in place of the last when it stands further down.
pub(crate) fn source_places(len: usize, active: Option<usize>) -> Vec<usize> {
    let mut places: Vec<usize> = (0..len.min(MAX_SOURCES)).collect();
    if let Some(active) = active.filter(|active| (MAX_SOURCES..len).contains(active)) {
        places[MAX_SOURCES - 1] = active;
    }
    places
}

/// Plain mirror of `MediaSnapshot`. Enums are the prost types, so unknown wire
/// values read back as `Unspecified`.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSnapshotData {
    pub timestamp_ms: u64,
    pub available: bool,
    pub unavailable_reason: String,
    pub players: Vec<MediaPlayerData>,
    pub active_player_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_id: String,
    pub state: PlaybackState,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub position_updated_at_ms: u64,
    pub can_control: bool,
    pub can_seek: bool,
    pub can_next: bool,
    pub can_previous: bool,
    pub can_shuffle: bool,
    pub can_repeat: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub volume: Option<f64>,
    pub muted: Option<bool>,
    /// The sources that have a card, the active one among them.
    pub sources: Vec<MediaSource>,
}

impl MediaSnapshotData {
    /// A snapshot for a PC with no usable media session. Every capability is off.
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            timestamp_ms: 0,
            available: false,
            unavailable_reason: reason.into(),
            players: Vec::new(),
            active_player_id: String::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            artwork_id: String::new(),
            state: PlaybackState::Stopped,
            position_ms: 0,
            duration_ms: 0,
            position_updated_at_ms: 0,
            can_control: false,
            can_seek: false,
            can_next: false,
            can_previous: false,
            can_shuffle: false,
            can_repeat: false,
            shuffle: false,
            repeat: RepeatMode::Off,
            volume: None,
            muted: None,
            sources: Vec::new(),
        }
    }

    /// Fills the top fields from the active source, so that the two never disagree.
    pub(crate) fn show(&mut self, source: &MediaSource) {
        self.active_player_id = source.id.clone();
        self.title = source.title.clone();
        self.artist = source.artist.clone();
        self.artwork_id = source.artwork_id.clone();
        self.state = source.state();
        self.position_ms = source.position_ms;
        self.position_updated_at_ms = source.position_updated_at_ms;
        self.duration_ms = source.duration_ms;
        self.can_control = source.can_control;
        self.can_seek = source.can_seek;
        self.can_next = source.can_next;
        self.can_previous = source.can_previous;
        self.can_shuffle = source.can_shuffle;
        self.can_repeat = source.can_repeat;
        self.shuffle = source.shuffle;
        self.repeat = source.repeat();
    }

    pub fn to_proto(&self) -> MediaSnapshot {
        MediaSnapshot {
            timestamp_ms: self.timestamp_ms,
            available: self.available,
            unavailable_reason: self.unavailable_reason.clone(),
            players: self
                .players
                .iter()
                .map(|player| MediaPlayer {
                    id: player.id.clone(),
                    name: player.name.clone(),
                    state: player.state as i32,
                })
                .collect(),
            active_player_id: self.active_player_id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            artwork_id: self.artwork_id.clone(),
            state: self.state as i32,
            position_ms: self.position_ms,
            duration_ms: self.duration_ms,
            position_updated_at_ms: self.position_updated_at_ms,
            can_control: self.can_control,
            can_seek: self.can_seek,
            can_next: self.can_next,
            can_previous: self.can_previous,
            can_shuffle: self.can_shuffle,
            can_repeat: self.can_repeat,
            shuffle: self.shuffle,
            repeat: self.repeat as i32,
            volume: self.volume,
            muted: self.muted,
            sources: self.sources.clone(),
        }
    }

    pub fn from_proto(proto: &MediaSnapshot) -> Self {
        Self {
            timestamp_ms: proto.timestamp_ms,
            available: proto.available,
            unavailable_reason: proto.unavailable_reason.clone(),
            players: proto
                .players
                .iter()
                .map(|player| MediaPlayerData {
                    id: player.id.clone(),
                    name: player.name.clone(),
                    state: enum_or_unspecified(player.state),
                })
                .collect(),
            active_player_id: proto.active_player_id.clone(),
            title: proto.title.clone(),
            artist: proto.artist.clone(),
            album: proto.album.clone(),
            artwork_id: proto.artwork_id.clone(),
            state: enum_or_unspecified(proto.state),
            position_ms: proto.position_ms,
            duration_ms: proto.duration_ms,
            position_updated_at_ms: proto.position_updated_at_ms,
            can_control: proto.can_control,
            can_seek: proto.can_seek,
            can_next: proto.can_next,
            can_previous: proto.can_previous,
            can_shuffle: proto.can_shuffle,
            can_repeat: proto.can_repeat,
            shuffle: proto.shuffle,
            repeat: RepeatMode::try_from(proto.repeat).unwrap_or(RepeatMode::Unspecified),
            volume: proto.volume,
            muted: proto.muted,
            sources: proto.sources.clone(),
        }
    }
}

/// Whether a source is an active media channel. Playing needs a title or an
/// artist. Paused needs a title. Stopped is never active, and neither is a
/// source with no text at all (a browser can keep such an entry after its tab
/// closes).
pub fn is_active_source(state: PlaybackState, title: &str, artist: &str) -> bool {
    let has_title = !title.trim().is_empty();
    let has_artist = !artist.trim().is_empty();
    match state {
        PlaybackState::Playing => has_title || has_artist,
        PlaybackState::Paused => has_title,
        _ => false,
    }
}

fn enum_or_unspecified(value: i32) -> PlaybackState {
    PlaybackState::try_from(value).unwrap_or(PlaybackState::Unspecified)
}

/// A validated control request. Built from the wire request with
/// `from_proto`, so backends never see unspecified actions or bad numbers.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaCommand {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    SeekBy {
        offset_ms: i64,
    },
    SeekTo {
        position_ms: u64,
    },
    SetShuffle(bool),
    SetRepeat(RepeatMode),
    /// Volume from 0.0 to 1.0. Values outside the range are clamped.
    SetVolume(f64),
    SetMute(bool),
    SelectPlayer(String),
}

impl MediaCommand {
    pub fn from_proto(request: &MediaControlRequest) -> Result<Self, MediaError> {
        let action =
            MediaAction::try_from(request.action).map_err(|_| MediaError::InvalidArgument)?;
        match action {
            MediaAction::Unspecified => Err(MediaError::InvalidArgument),
            MediaAction::Play => Ok(Self::Play),
            MediaAction::Pause => Ok(Self::Pause),
            MediaAction::PlayPause => Ok(Self::PlayPause),
            MediaAction::Stop => Ok(Self::Stop),
            MediaAction::Next => Ok(Self::Next),
            MediaAction::Previous => Ok(Self::Previous),
            MediaAction::SeekBy => Ok(Self::SeekBy {
                offset_ms: request.seek_offset_ms,
            }),
            MediaAction::SeekTo => Ok(Self::SeekTo {
                position_ms: request.position_ms,
            }),
            MediaAction::SetShuffle => Ok(Self::SetShuffle(request.flag)),
            MediaAction::SetRepeat => match RepeatMode::try_from(request.repeat) {
                Ok(RepeatMode::Unspecified) | Err(_) => Err(MediaError::InvalidArgument),
                Ok(mode) => Ok(Self::SetRepeat(mode)),
            },
            MediaAction::SetVolume => {
                if !request.volume.is_finite() {
                    return Err(MediaError::InvalidArgument);
                }
                Ok(Self::SetVolume(request.volume.clamp(0.0, 1.0)))
            }
            MediaAction::SetMute => Ok(Self::SetMute(request.flag)),
            MediaAction::SelectPlayer => {
                if request.player_id.trim().is_empty() {
                    return Err(MediaError::InvalidArgument);
                }
                Ok(Self::SelectPlayer(request.player_id.clone()))
            }
        }
    }

    pub fn to_proto(&self) -> MediaControlRequest {
        let mut request = MediaControlRequest::default();
        match self {
            Self::Play => request.action = MediaAction::Play as i32,
            Self::Pause => request.action = MediaAction::Pause as i32,
            Self::PlayPause => request.action = MediaAction::PlayPause as i32,
            Self::Stop => request.action = MediaAction::Stop as i32,
            Self::Next => request.action = MediaAction::Next as i32,
            Self::Previous => request.action = MediaAction::Previous as i32,
            Self::SeekBy { offset_ms } => {
                request.action = MediaAction::SeekBy as i32;
                request.seek_offset_ms = *offset_ms;
            }
            Self::SeekTo { position_ms } => {
                request.action = MediaAction::SeekTo as i32;
                request.position_ms = *position_ms;
            }
            Self::SetShuffle(on) => {
                request.action = MediaAction::SetShuffle as i32;
                request.flag = *on;
            }
            Self::SetRepeat(mode) => {
                request.action = MediaAction::SetRepeat as i32;
                request.repeat = *mode as i32;
            }
            Self::SetVolume(volume) => {
                request.action = MediaAction::SetVolume as i32;
                request.volume = *volume;
            }
            Self::SetMute(muted) => {
                request.action = MediaAction::SetMute as i32;
                request.flag = *muted;
            }
            Self::SelectPlayer(player_id) => {
                request.action = MediaAction::SelectPlayer as i32;
                request.player_id = player_id.clone();
            }
        }
        request
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artwork {
    pub artwork_id: String,
    pub mime_type: String,
    pub data: Vec<u8>,
}

impl Artwork {
    pub fn to_proto(&self) -> MediaArtwork {
        MediaArtwork {
            artwork_id: self.artwork_id.clone(),
            mime_type: self.mime_type.clone(),
            data: self.data.clone(),
        }
    }
}

/// Backend for a PC without media support. It reports the reason and refuses
/// every control.
pub struct UnsupportedMediaBackend {
    reason: String,
}

impl UnsupportedMediaBackend {
    pub fn new() -> Self {
        Self::with_reason(UNSUPPORTED_REASON)
    }

    pub fn with_reason(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl Default for UnsupportedMediaBackend {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MediaBackend for UnsupportedMediaBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
        MediaSnapshotData::unavailable(self.reason.clone())
    }

    async fn control(&self, _request: MediaCommand) -> Result<(), MediaError> {
        Err(MediaError::Unavailable(self.reason.clone()))
    }

    async fn artwork(&self, _artwork_id: &str) -> Result<Artwork, MediaError> {
        Err(MediaError::NotFound)
    }
}

/// Backend for a real (non-dev) host on this platform. On Linux it reads the
/// session bus, connecting lazily: while the bus is down the phone sees the
/// session reason, and the backend retries on later snapshots. On Windows it
/// reads the media sessions and Core Audio, and falls back to media keys for
/// volume. Other platforms report the media backend as not set up.
pub async fn platform_backend(input: InputController) -> Arc<dyn MediaBackend> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(linux::LinuxMediaBackend::session(input))
    }
    #[cfg(windows)]
    {
        match windows::system_backend(input) {
            Ok(backend) => Arc::new(backend),
            Err(_) => Arc::new(UnsupportedMediaBackend::with_reason(
                windows_model::UNAVAILABLE_REASON,
            )),
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = input;
        Arc::new(UnsupportedMediaBackend::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_reason_names_the_product() {
        assert_eq!(
            SESSION_REASON,
            "Media control needs a desktop session. Start DrawerDeck from your desktop."
        );
    }

    fn control(action: MediaAction) -> MediaControlRequest {
        MediaControlRequest {
            action: action as i32,
            ..MediaControlRequest::default()
        }
    }

    #[test]
    fn at_most_eight_sources_and_the_active_one_is_among_them() {
        assert_eq!(source_places(2, Some(1)), [0, 1]);
        assert_eq!(source_places(10, None), [0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(source_places(10, Some(9)), [0, 1, 2, 3, 4, 5, 6, 9]);
        assert_eq!(cut(&"ä".repeat(400)).chars().count(), 300);
    }

    #[test]
    fn every_command_survives_proto_conversion() {
        let commands = vec![
            MediaCommand::Play,
            MediaCommand::Pause,
            MediaCommand::PlayPause,
            MediaCommand::Stop,
            MediaCommand::Next,
            MediaCommand::Previous,
            MediaCommand::SeekBy { offset_ms: -15_000 },
            MediaCommand::SeekTo {
                position_ms: 42_000,
            },
            MediaCommand::SetShuffle(true),
            MediaCommand::SetRepeat(RepeatMode::All),
            MediaCommand::SetVolume(0.25),
            MediaCommand::SetMute(true),
            MediaCommand::SelectPlayer("browser".into()),
        ];
        for command in commands {
            let proto = command.to_proto();
            assert_eq!(MediaCommand::from_proto(&proto), Ok(command));
        }
    }

    #[test]
    fn unspecified_action_is_invalid() {
        assert_eq!(
            MediaCommand::from_proto(&MediaControlRequest::default()),
            Err(MediaError::InvalidArgument)
        );
        assert_eq!(
            MediaCommand::from_proto(&MediaControlRequest {
                action: 99,
                ..MediaControlRequest::default()
            }),
            Err(MediaError::InvalidArgument)
        );
    }

    #[test]
    fn volume_is_clamped_and_non_finite_rejected() {
        let high = MediaControlRequest {
            volume: 3.5,
            ..control(MediaAction::SetVolume)
        };
        assert_eq!(
            MediaCommand::from_proto(&high),
            Ok(MediaCommand::SetVolume(1.0))
        );
        let low = MediaControlRequest {
            volume: -0.4,
            ..control(MediaAction::SetVolume)
        };
        assert_eq!(
            MediaCommand::from_proto(&low),
            Ok(MediaCommand::SetVolume(0.0))
        );
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let request = MediaControlRequest {
                volume: bad,
                ..control(MediaAction::SetVolume)
            };
            assert_eq!(
                MediaCommand::from_proto(&request),
                Err(MediaError::InvalidArgument)
            );
        }
    }

    #[test]
    fn set_repeat_needs_a_real_mode() {
        assert_eq!(
            MediaCommand::from_proto(&control(MediaAction::SetRepeat)),
            Err(MediaError::InvalidArgument)
        );
        let bogus = MediaControlRequest {
            repeat: 42,
            ..control(MediaAction::SetRepeat)
        };
        assert_eq!(
            MediaCommand::from_proto(&bogus),
            Err(MediaError::InvalidArgument)
        );
    }

    #[test]
    fn select_player_needs_an_id() {
        assert_eq!(
            MediaCommand::from_proto(&control(MediaAction::SelectPlayer)),
            Err(MediaError::InvalidArgument)
        );
        let blank = MediaControlRequest {
            player_id: "   ".into(),
            ..control(MediaAction::SelectPlayer)
        };
        assert_eq!(
            MediaCommand::from_proto(&blank),
            Err(MediaError::InvalidArgument)
        );
    }

    #[test]
    fn snapshot_survives_proto_conversion() {
        let data = MediaSnapshotData {
            timestamp_ms: 1,
            available: true,
            unavailable_reason: String::new(),
            players: vec![MediaPlayerData {
                id: "spotify".into(),
                name: "Spotify".into(),
                state: PlaybackState::Playing,
            }],
            active_player_id: "spotify".into(),
            title: "Title".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            artwork_id: "0123456789abcdef".into(),
            state: PlaybackState::Playing,
            position_ms: 5,
            duration_ms: 9,
            position_updated_at_ms: 1,
            can_control: true,
            can_seek: true,
            can_next: true,
            can_previous: true,
            can_shuffle: true,
            can_repeat: true,
            shuffle: false,
            repeat: RepeatMode::Track,
            volume: Some(0.4),
            muted: None,
            sources: vec![MediaSource {
                id: "spotify".into(),
                logo_id: "0123456789abcdef".into(),
                ..MediaSource::default()
            }],
        };
        assert_eq!(MediaSnapshotData::from_proto(&data.to_proto()), data);
    }

    #[test]
    fn unknown_wire_enum_values_read_back_as_unspecified() {
        let proto = MediaSnapshot {
            state: 77,
            repeat: 77,
            players: vec![MediaPlayer {
                id: "x".into(),
                name: "X".into(),
                state: 77,
            }],
            ..MediaSnapshot::default()
        };
        let data = MediaSnapshotData::from_proto(&proto);
        assert_eq!(data.state, PlaybackState::Unspecified);
        assert_eq!(data.repeat, RepeatMode::Unspecified);
        assert_eq!(data.players[0].state, PlaybackState::Unspecified);
    }

    #[test]
    fn unavailable_snapshot_has_no_capabilities() {
        let data = MediaSnapshotData::unavailable("reason");
        let proto = data.to_proto();
        assert!(!proto.available);
        assert_eq!(proto.unavailable_reason, "reason");
        assert!(!proto.can_control);
        assert_eq!(proto.volume, None);
        assert_eq!(proto.muted, None);
    }

    #[tokio::test]
    async fn unsupported_backend_reports_the_reason_and_refuses_controls() {
        let backend = UnsupportedMediaBackend::new();
        let snapshot = backend.snapshot().await;
        assert!(!snapshot.available);
        assert_eq!(snapshot.unavailable_reason, UNSUPPORTED_REASON);
        assert!(matches!(
            backend.control(MediaCommand::Play).await,
            Err(MediaError::Unavailable(_))
        ));
        assert_eq!(
            backend.artwork("0123456789abcdef").await,
            Err(MediaError::NotFound)
        );
    }
}

#[cfg(test)]
mod active_source_tests {
    use super::*;

    #[test]
    fn stopped_is_never_active_even_with_a_title() {
        assert!(!is_active_source(PlaybackState::Stopped, "", ""));
        assert!(!is_active_source(PlaybackState::Stopped, "Song", ""));
        assert!(!is_active_source(PlaybackState::Stopped, "", "Artist"));
        assert!(!is_active_source(PlaybackState::Stopped, "Song", "Artist"));
    }

    #[test]
    fn playing_needs_a_title_or_an_artist() {
        assert!(is_active_source(PlaybackState::Playing, "Song", ""));
        assert!(is_active_source(PlaybackState::Playing, "", "Artist"));
        assert!(!is_active_source(PlaybackState::Playing, "", ""));
        assert!(!is_active_source(PlaybackState::Playing, "  ", "\t"));
    }

    #[test]
    fn paused_needs_a_title() {
        assert!(is_active_source(PlaybackState::Paused, "Song", ""));
        assert!(is_active_source(PlaybackState::Paused, "Song", "Artist"));
        assert!(!is_active_source(PlaybackState::Paused, "", ""));
        assert!(!is_active_source(PlaybackState::Paused, "", "Artist"));
    }
}
