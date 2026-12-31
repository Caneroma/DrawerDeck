//! Simulated media backend for `--dev` and tests. Three sources (music that
//! plays, a wide video and a podcast that are paused), positions that move with
//! wall time, and generated PNG covers and logos.

use std::sync::Mutex;

use async_trait::async_trait;
use deck_protocol::{MediaSource, PlaybackState, RepeatMode};
use tokio::time::Instant;

use super::artwork::artwork_id;
use super::{Artwork, MediaBackend, MediaCommand, MediaError, MediaPlayerData, MediaSnapshotData};

pub const SPOTIFY_PLAYER_ID: &str = "spotify";
pub const BROWSER_PLAYER_ID: &str = "browser";
pub const PODCAST_PLAYER_ID: &str = "podcast";
const ARTWORK_SIDE: u32 = 64;
/// The video's cover is 16:9.
const VIDEO_SIZE: (u32, u32) = (128, 72);
const LOGO_SIDE: u32 = 32;

/// One source: its id, name, the browser behind a website's name, its logo's
/// colour, its tracks and where it starts.
struct MockSource {
    id: &'static str,
    name: &'static str,
    app: &'static str,
    logo: [u8; 3],
    tracks: &'static [MockTrack],
    cover: (u32, u32),
    playback: PlaybackState,
    position_ms: u64,
}

const SOURCES: [MockSource; 3] = [
    MockSource {
        id: SPOTIFY_PLAYER_ID,
        name: "Spotify (simulated)",
        app: "",
        logo: [0x1D, 0xB9, 0x54],
        tracks: &TRACKS,
        cover: (ARTWORK_SIDE, ARTWORK_SIDE),
        playback: PlaybackState::Playing,
        position_ms: 42_000,
    },
    MockSource {
        id: BROWSER_PLAYER_ID,
        name: "YouTube (simulated)",
        app: "Browser (simulated)",
        logo: [0xE6, 0x21, 0x17],
        tracks: &VIDEOS,
        cover: VIDEO_SIZE,
        playback: PlaybackState::Paused,
        position_ms: 305_000,
    },
    MockSource {
        id: PODCAST_PLAYER_ID,
        name: "Podcasts (simulated)",
        app: "",
        logo: [0x8B, 0x5C, 0xF6],
        tracks: &EPISODES,
        cover: (ARTWORK_SIDE, ARTWORK_SIDE),
        playback: PlaybackState::Paused,
        position_ms: 1_260_000,
    },
];

struct MockTrack {
    title: &'static str,
    artist: &'static str,
    album: &'static str,
    duration_ms: u64,
    colour: [u8; 3],
}

const TRACKS: [MockTrack; 3] = [
    MockTrack {
        title: "Simulated Track One",
        artist: "Deck Simulator",
        album: "Test Tones",
        duration_ms: 214_000,
        colour: [0x3B, 0x82, 0xF6],
    },
    MockTrack {
        title: "Simulated Track Two",
        artist: "Deck Simulator",
        album: "Test Tones",
        duration_ms: 187_000,
        colour: [0x22, 0xC5, 0x5E],
    },
    MockTrack {
        title: "Simulated Track Three",
        artist: "Deck Simulator",
        album: "Loop Set",
        duration_ms: 242_000,
        colour: [0xF9, 0x73, 0x16],
    },
];

const VIDEOS: [MockTrack; 1] = [MockTrack {
    title: "Simulated Video, a long one with a wide picture",
    artist: "Deck Channel",
    album: "",
    duration_ms: 754_000,
    colour: [0x0E, 0x74, 0x90],
}];

const EPISODES: [MockTrack; 1] = [MockTrack {
    title: "Simulated Episode 12",
    artist: "The Deck Podcast",
    album: "",
    duration_ms: 2_700_000,
    colour: [0x7C, 0x2D, 0x12],
}];

struct MockPlayer {
    track: usize,
    playback: PlaybackState,
    /// Position at `anchor`. While playing, the position grows with time since `anchor`.
    base_position_ms: u64,
    anchor: Instant,
    shuffle: bool,
    repeat: RepeatMode,
}

impl MockPlayer {
    fn position_at(&self, duration_ms: u64, now: Instant) -> u64 {
        let position = if self.playback == PlaybackState::Playing {
            let elapsed = now.saturating_duration_since(self.anchor).as_millis();
            self.base_position_ms
                .saturating_add(elapsed.min(u64::MAX as u128) as u64)
        } else {
            self.base_position_ms
        };
        position.min(duration_ms)
    }

    /// Fix the current position, then change the playback state from `now` on.
    fn set_playback(&mut self, playback: PlaybackState, duration_ms: u64, now: Instant) {
        self.base_position_ms = self.position_at(duration_ms, now);
        self.anchor = now;
        self.playback = playback;
    }

    fn jump_to(&mut self, position_ms: u64, duration_ms: u64, now: Instant) {
        self.base_position_ms = position_ms.min(duration_ms);
        self.anchor = now;
    }
}

struct MockState {
    active: usize,
    /// In the order of `SOURCES`.
    players: Vec<MockPlayer>,
    volume: f64,
    muted: bool,
}

pub struct MockMediaBackend {
    state: Mutex<MockState>,
}

impl MockMediaBackend {
    pub fn new() -> Self {
        let players = SOURCES
            .iter()
            .map(|source| MockPlayer {
                track: 0,
                playback: source.playback,
                base_position_ms: source.position_ms,
                anchor: Instant::now(),
                shuffle: false,
                repeat: RepeatMode::Off,
            })
            .collect();
        Self {
            state: Mutex::new(MockState {
                active: 0,
                players,
                volume: 0.6,
                muted: false,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MockState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Default for MockMediaBackend {
    fn default() -> Self {
        Self::new()
    }
}

fn logo_id(source: &MockSource) -> String {
    artwork_id(&format!("logo of {}", source.id))
}

#[async_trait]
impl MediaBackend for MockMediaBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
        let now = Instant::now();
        let state = self.lock();
        let mut data = MediaSnapshotData {
            available: true,
            volume: Some(state.volume),
            muted: Some(state.muted),
            ..MediaSnapshotData::unavailable("")
        };
        let updated = wall_clock_ms();
        for (index, (source, player)) in SOURCES.iter().zip(&state.players).enumerate() {
            let track = &source.tracks[player.track];
            data.players.push(MediaPlayerData {
                id: source.id.to_string(),
                name: source.name.to_string(),
                state: player.playback,
            });
            let card = MediaSource {
                id: source.id.to_string(),
                name: source.name.to_string(),
                app: source.app.to_string(),
                state: player.playback as i32,
                title: track.title.to_string(),
                artist: track.artist.to_string(),
                artwork_id: artwork_id(track.title),
                logo_id: logo_id(source),
                position_ms: player.position_at(track.duration_ms, now),
                position_updated_at_ms: updated,
                duration_ms: track.duration_ms,
                can_control: true,
                can_seek: true,
                can_next: true,
                can_previous: true,
                can_shuffle: true,
                can_repeat: true,
                shuffle: player.shuffle,
                repeat: player.repeat as i32,
            };
            if index == state.active {
                data.album = track.album.to_string();
                data.show(&card);
            }
            data.sources.push(card);
        }
        data
    }

    async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
        let now = Instant::now();
        let mut state = self.lock();
        let tracks = SOURCES[state.active].tracks;
        let active = state.active;
        let player = &mut state.players[active];
        let duration = tracks[player.track].duration_ms;
        match command {
            MediaCommand::Play => player.set_playback(PlaybackState::Playing, duration, now),
            MediaCommand::Pause => player.set_playback(PlaybackState::Paused, duration, now),
            MediaCommand::PlayPause => {
                let next = if player.playback == PlaybackState::Playing {
                    PlaybackState::Paused
                } else {
                    PlaybackState::Playing
                };
                player.set_playback(next, duration, now);
            }
            MediaCommand::Stop => {
                player.set_playback(PlaybackState::Stopped, duration, now);
                player.jump_to(0, duration, now);
            }
            MediaCommand::Next | MediaCommand::Previous => {
                let step = if command == MediaCommand::Next {
                    1
                } else {
                    tracks.len() - 1
                };
                player.track = (player.track + step) % tracks.len();
                player.jump_to(0, tracks[player.track].duration_ms, now);
            }
            MediaCommand::SeekBy { offset_ms } => {
                let current = player.position_at(duration, now) as i128;
                let target = (current + i128::from(offset_ms)).clamp(0, i128::from(u64::MAX));
                player.jump_to(target as u64, duration, now);
            }
            MediaCommand::SeekTo { position_ms } => player.jump_to(position_ms, duration, now),
            MediaCommand::SetShuffle(on) => player.shuffle = on,
            MediaCommand::SetRepeat(mode) => player.repeat = mode,
            MediaCommand::SetVolume(volume) => state.volume = volume.clamp(0.0, 1.0),
            MediaCommand::SetMute(muted) => state.muted = muted,
            // Choosing pauses and starts nothing.
            MediaCommand::SelectPlayer(player_id) => {
                state.active = SOURCES
                    .iter()
                    .position(|source| source.id == player_id)
                    .ok_or(MediaError::NotFound)?;
            }
        }
        Ok(())
    }

    async fn artwork(&self, requested: &str) -> Result<Artwork, MediaError> {
        let data = SOURCES.iter().find_map(|source| {
            if logo_id(source) == requested {
                return Some(solid_png(LOGO_SIDE, LOGO_SIDE, source.logo));
            }
            let (width, height) = source.cover;
            source
                .tracks
                .iter()
                .find(|track| artwork_id(track.title) == requested)
                .map(|track| solid_png(width, height, track.colour))
        });
        Ok(Artwork {
            artwork_id: requested.to_string(),
            mime_type: "image/png".to_string(),
            data: data.ok_or(MediaError::NotFound)?,
        })
    }
}

fn wall_clock_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// Encode a solid-colour 8-bit RGB PNG. The pixel data uses stored (uncompressed)
/// deflate blocks, so no compression code is needed.
pub fn solid_png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let row_len = width as usize * 3 + 1;
    let mut raw = Vec::with_capacity(row_len * height as usize);
    let pixel_row: Vec<u8> = std::iter::once(0)
        .chain(rgb.iter().copied().cycle().take(width as usize * 3))
        .collect();
    for _ in 0..height {
        raw.extend_from_slice(&pixel_row);
    }

    let mut zlib = vec![0x78, 0x01];
    let block_count = raw.len().div_ceil(65_535);
    for (index, block) in raw.chunks(65_535).enumerate() {
        let last = index + 1 == block_count;
        zlib.push(u8::from(last));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    // Bit depth 8, colour type 2 (RGB), compression 0, filter 0, no interlace.
    header.extend_from_slice(&[8, 2, 0, 0, 0]);

    let mut png = PNG_SIGNATURE.to_vec();
    write_chunk(&mut png, b"IHDR", &header);
    write_chunk(&mut png, b"IDAT", &zlib);
    write_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = Vec::with_capacity(4 + data.len());
    body.extend_from_slice(kind);
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65_521;
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % MODULUS;
        b = (b + a) % MODULUS;
    }
    (b << 16) | a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn adler32_matches_the_standard_check_value() {
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    /// Walk the chunks of a PNG and check each CRC. Returns the chunk types.
    fn chunk_types(png: &[u8]) -> Vec<String> {
        assert_eq!(&png[..8], &PNG_SIGNATURE);
        let mut offset = 8;
        let mut kinds = Vec::new();
        while offset < png.len() {
            let len = u32::from_be_bytes(png[offset..offset + 4].try_into().unwrap()) as usize;
            let body = &png[offset + 4..offset + 8 + len];
            let stored =
                u32::from_be_bytes(png[offset + 8 + len..offset + 12 + len].try_into().unwrap());
            assert_eq!(crc32(body), stored, "chunk CRC");
            kinds.push(String::from_utf8_lossy(&body[..4]).to_string());
            offset += 12 + len;
        }
        kinds
    }

    #[test]
    fn generated_png_has_valid_structure_and_checksums() {
        let png = solid_png(ARTWORK_SIDE, ARTWORK_SIDE, [1, 2, 3]);
        assert_eq!(chunk_types(&png), vec!["IHDR", "IDAT", "IEND"]);
        assert_eq!(super::super::artwork::sniff_mime(&png), Some("image/png"));
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
        assert_eq!((width, height), (ARTWORK_SIDE, ARTWORK_SIDE));
    }

    #[test]
    fn generated_png_splits_large_images_into_several_stored_blocks() {
        let png = solid_png(400, 400, [9, 9, 9]);
        assert_eq!(chunk_types(&png), vec!["IHDR", "IDAT", "IEND"]);
    }

    #[tokio::test(start_paused = true)]
    async fn position_advances_with_time_while_playing() {
        let backend = MockMediaBackend::new();
        let before = backend.snapshot().await.position_ms;
        tokio::time::advance(std::time::Duration::from_secs(2)).await;
        let after = backend.snapshot().await.position_ms;
        assert_eq!(after - before, 2_000);
    }

    #[tokio::test(start_paused = true)]
    async fn pause_freezes_position_and_play_resumes_it() {
        let backend = MockMediaBackend::new();
        backend.control(MediaCommand::Pause).await.unwrap();
        let paused = backend.snapshot().await;
        assert_eq!(paused.state, PlaybackState::Paused);
        tokio::time::advance(std::time::Duration::from_secs(5)).await;
        assert_eq!(backend.snapshot().await.position_ms, paused.position_ms);
        backend.control(MediaCommand::Play).await.unwrap();
        tokio::time::advance(std::time::Duration::from_secs(1)).await;
        assert_eq!(
            backend.snapshot().await.position_ms,
            paused.position_ms + 1_000
        );
    }

    #[tokio::test(start_paused = true)]
    async fn next_and_previous_switch_tracks_and_wrap() {
        let backend = MockMediaBackend::new();
        let first = backend.snapshot().await.title;
        backend.control(MediaCommand::Next).await.unwrap();
        let second = backend.snapshot().await;
        assert_ne!(second.title, first);
        assert_eq!(second.position_ms, 0);
        backend.control(MediaCommand::Previous).await.unwrap();
        assert_eq!(backend.snapshot().await.title, first);
        backend.control(MediaCommand::Previous).await.unwrap();
        assert_eq!(backend.snapshot().await.title, TRACKS[2].title);
    }

    #[tokio::test(start_paused = true)]
    async fn seek_clamps_to_the_track() {
        let backend = MockMediaBackend::new();
        backend
            .control(MediaCommand::SeekTo {
                position_ms: 10_000,
            })
            .await
            .unwrap();
        assert_eq!(backend.snapshot().await.position_ms, 10_000);
        backend
            .control(MediaCommand::SeekBy { offset_ms: -60_000 })
            .await
            .unwrap();
        assert_eq!(backend.snapshot().await.position_ms, 0);
        backend
            .control(MediaCommand::SeekTo {
                position_ms: u64::MAX,
            })
            .await
            .unwrap();
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.position_ms, snapshot.duration_ms);
    }

    #[tokio::test(start_paused = true)]
    async fn stop_resets_position_and_state() {
        let backend = MockMediaBackend::new();
        backend.control(MediaCommand::Stop).await.unwrap();
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.state, PlaybackState::Stopped);
        assert_eq!(snapshot.position_ms, 0);
    }

    #[tokio::test]
    async fn shuffle_repeat_volume_and_mute_are_reported() {
        let backend = MockMediaBackend::new();
        backend
            .control(MediaCommand::SetShuffle(true))
            .await
            .unwrap();
        backend
            .control(MediaCommand::SetRepeat(RepeatMode::Track))
            .await
            .unwrap();
        backend.control(MediaCommand::SetVolume(0.2)).await.unwrap();
        backend.control(MediaCommand::SetMute(true)).await.unwrap();
        let snapshot = backend.snapshot().await;
        assert!(snapshot.shuffle);
        assert_eq!(snapshot.repeat, RepeatMode::Track);
        assert_eq!(snapshot.volume, Some(0.2));
        assert_eq!(snapshot.muted, Some(true));
    }

    #[tokio::test(start_paused = true)]
    async fn choosing_another_source_pauses_and_starts_nothing() {
        let backend = MockMediaBackend::new();
        let first = backend.snapshot().await;
        assert_eq!(first.active_player_id, SPOTIFY_PLAYER_ID);
        let states: Vec<_> = first.sources.iter().map(|source| source.state()).collect();
        assert_eq!(
            states,
            [
                PlaybackState::Playing,
                PlaybackState::Paused,
                PlaybackState::Paused
            ]
        );
        backend
            .control(MediaCommand::SelectPlayer(BROWSER_PLAYER_ID.into()))
            .await
            .unwrap();
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.active_player_id, BROWSER_PLAYER_ID);
        assert_eq!(snapshot.title, snapshot.sources[1].title);
        assert_eq!(snapshot.state, PlaybackState::Paused);
        assert_eq!(snapshot.sources[0].state(), PlaybackState::Playing);
        assert_eq!(snapshot.players[1].name, "YouTube (simulated)");
        assert_eq!(
            backend
                .control(MediaCommand::SelectPlayer("nope".into()))
                .await,
            Err(MediaError::NotFound)
        );
    }

    #[tokio::test]
    async fn every_cover_and_logo_is_served_and_the_video_is_wide() {
        let backend = MockMediaBackend::new();
        let sources = backend.snapshot().await.sources;
        for source in &sources {
            for id in [&source.artwork_id, &source.logo_id] {
                assert!(backend.artwork(id).await.is_ok(), "{}", source.id);
            }
        }
        let video = backend.artwork(&sources[1].artwork_id).await.unwrap().data;
        let side = |at| u32::from_be_bytes(video[at..at + 4].try_into().unwrap());
        assert_eq!((side(16), side(20)), VIDEO_SIZE);
    }

    #[tokio::test]
    async fn artwork_is_served_by_id_and_unknown_ids_are_not_found() {
        let backend = MockMediaBackend::new();
        let snapshot = backend.snapshot().await;
        let artwork = backend.artwork(&snapshot.artwork_id).await.unwrap();
        assert_eq!(artwork.mime_type, "image/png");
        assert_eq!(
            super::super::artwork::sniff_mime(&artwork.data),
            Some("image/png")
        );
        assert!(artwork.data.len() <= super::super::MAX_ARTWORK_BYTES);
        assert_eq!(
            backend.artwork("0000000000000000").await,
            Err(MediaError::NotFound)
        );
    }
}
