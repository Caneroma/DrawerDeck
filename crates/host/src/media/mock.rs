//! Simulated media backend for `--dev` and tests. Two players, three tracks,
//! playback position that moves with wall time, and generated PNG artwork.

use std::sync::Mutex;

use async_trait::async_trait;
use deck_protocol::{PlaybackState, RepeatMode};
use tokio::time::Instant;

use super::artwork::artwork_id;
use super::{Artwork, MediaBackend, MediaCommand, MediaError, MediaPlayerData, MediaSnapshotData};

pub const SPOTIFY_PLAYER_ID: &str = "spotify";
pub const BROWSER_PLAYER_ID: &str = "browser";
const PLAYERS: [(&str, &str); 2] = [
    (SPOTIFY_PLAYER_ID, "Spotify (simulated)"),
    (BROWSER_PLAYER_ID, "Browser (simulated)"),
];
const ARTWORK_SIDE: u32 = 64;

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

struct MockState {
    active_player: usize,
    track: usize,
    playback: PlaybackState,
    /// Position at `anchor`. While playing, the position grows with time since `anchor`.
    base_position_ms: u64,
    anchor: Instant,
    shuffle: bool,
    repeat: RepeatMode,
    volume: f64,
    muted: bool,
}

impl MockState {
    fn duration_ms(&self) -> u64 {
        TRACKS[self.track].duration_ms
    }

    fn position_at(&self, now: Instant) -> u64 {
        let position = if self.playback == PlaybackState::Playing {
            let elapsed = now.saturating_duration_since(self.anchor).as_millis();
            self.base_position_ms
                .saturating_add(elapsed.min(u64::MAX as u128) as u64)
        } else {
            self.base_position_ms
        };
        position.min(self.duration_ms())
    }

    /// Fix the current position, then change the playback state from `now` on.
    fn set_playback(&mut self, playback: PlaybackState, now: Instant) {
        self.base_position_ms = self.position_at(now);
        self.anchor = now;
        self.playback = playback;
    }

    fn jump_to(&mut self, position_ms: u64, now: Instant) {
        self.base_position_ms = position_ms.min(self.duration_ms());
        self.anchor = now;
    }

    fn change_track(&mut self, track: usize, now: Instant) {
        self.track = track;
        self.jump_to(0, now);
    }
}

pub struct MockMediaBackend {
    state: Mutex<MockState>,
}

impl MockMediaBackend {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(MockState {
                active_player: 0,
                track: 0,
                playback: PlaybackState::Playing,
                base_position_ms: 42_000,
                anchor: Instant::now(),
                shuffle: false,
                repeat: RepeatMode::Off,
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

#[async_trait]
impl MediaBackend for MockMediaBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
        let now = Instant::now();
        let state = self.lock();
        let track = &TRACKS[state.track];
        let players = PLAYERS
            .iter()
            .enumerate()
            .map(|(index, (id, name))| MediaPlayerData {
                id: (*id).to_string(),
                name: (*name).to_string(),
                state: if index == state.active_player {
                    state.playback
                } else {
                    PlaybackState::Stopped
                },
            })
            .collect();
        MediaSnapshotData {
            timestamp_ms: 0,
            available: true,
            unavailable_reason: String::new(),
            players,
            active_player_id: PLAYERS[state.active_player].0.to_string(),
            title: track.title.to_string(),
            artist: track.artist.to_string(),
            album: track.album.to_string(),
            artwork_id: artwork_id(track.title),
            state: state.playback,
            position_ms: state.position_at(now),
            duration_ms: state.duration_ms(),
            position_updated_at_ms: wall_clock_ms(),
            can_control: true,
            can_seek: true,
            can_next: true,
            can_previous: true,
            can_shuffle: true,
            can_repeat: true,
            shuffle: state.shuffle,
            repeat: state.repeat,
            volume: Some(state.volume),
            muted: Some(state.muted),
        }
    }

    async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
        let now = Instant::now();
        let mut state = self.lock();
        match command {
            MediaCommand::Play => state.set_playback(PlaybackState::Playing, now),
            MediaCommand::Pause => state.set_playback(PlaybackState::Paused, now),
            MediaCommand::PlayPause => {
                let next = if state.playback == PlaybackState::Playing {
                    PlaybackState::Paused
                } else {
                    PlaybackState::Playing
                };
                state.set_playback(next, now);
            }
            MediaCommand::Stop => {
                state.set_playback(PlaybackState::Stopped, now);
                state.jump_to(0, now);
            }
            MediaCommand::Next => {
                let next = (state.track + 1) % TRACKS.len();
                state.change_track(next, now);
            }
            MediaCommand::Previous => {
                let previous = (state.track + TRACKS.len() - 1) % TRACKS.len();
                state.change_track(previous, now);
            }
            MediaCommand::SeekBy { offset_ms } => {
                let current = state.position_at(now) as i128;
                let target = (current + i128::from(offset_ms)).clamp(0, i128::from(u64::MAX));
                state.jump_to(target as u64, now);
            }
            MediaCommand::SeekTo { position_ms } => state.jump_to(position_ms, now),
            MediaCommand::SetShuffle(on) => state.shuffle = on,
            MediaCommand::SetRepeat(mode) => state.repeat = mode,
            MediaCommand::SetVolume(volume) => state.volume = volume.clamp(0.0, 1.0),
            MediaCommand::SetMute(muted) => state.muted = muted,
            MediaCommand::SelectPlayer(player_id) => {
                let index = PLAYERS
                    .iter()
                    .position(|(id, _)| *id == player_id)
                    .ok_or(MediaError::NotFound)?;
                if index != state.active_player {
                    state.set_playback(PlaybackState::Paused, now);
                    state.active_player = index;
                }
            }
        }
        Ok(())
    }

    async fn artwork(&self, requested: &str) -> Result<Artwork, MediaError> {
        let track = TRACKS
            .iter()
            .find(|track| artwork_id(track.title) == requested)
            .ok_or(MediaError::NotFound)?;
        Ok(Artwork {
            artwork_id: requested.to_string(),
            mime_type: "image/png".to_string(),
            data: solid_png(ARTWORK_SIDE, ARTWORK_SIDE, track.colour),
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

    #[tokio::test]
    async fn select_player_switches_between_the_two_players() {
        let backend = MockMediaBackend::new();
        assert_eq!(backend.snapshot().await.active_player_id, SPOTIFY_PLAYER_ID);
        backend
            .control(MediaCommand::SelectPlayer(BROWSER_PLAYER_ID.into()))
            .await
            .unwrap();
        let snapshot = backend.snapshot().await;
        assert_eq!(snapshot.active_player_id, BROWSER_PLAYER_ID);
        assert_eq!(snapshot.players.len(), 2);
        assert_eq!(snapshot.players[1].name, "Browser (simulated)");
        assert_eq!(
            backend
                .control(MediaCommand::SelectPlayer("nope".into()))
                .await,
            Err(MediaError::NotFound)
        );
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
