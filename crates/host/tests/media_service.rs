//! Media service sampling rules, control forwarding, artwork cache, and artwork
//! loading. No test touches the network or real media players.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use deck_host::media::artwork::{ArtworkFetcher, ArtworkRoots, load_artwork_url_with};
use deck_host::media::{
    Artwork, MAX_ARTWORK_BYTES, MediaBackend, MediaCommand, MediaError, MediaService,
    MediaSettings, MediaSnapshotData, MockMediaBackend,
};
use deck_protocol::{PlaybackState, RepeatMode};
use tokio::time::Instant;

const PNG_HEADER: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// Backend that counts samples and artwork calls. Controls set the state that
/// later samples report. The first sample can be made slow.
struct CountingBackend {
    samples: AtomicUsize,
    artwork_calls: AtomicUsize,
    state: Mutex<PlaybackState>,
    first_sample_delay: Option<Duration>,
    known_players: Vec<String>,
    artwork_size: usize,
}

impl CountingBackend {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            samples: AtomicUsize::new(0),
            artwork_calls: AtomicUsize::new(0),
            state: Mutex::new(PlaybackState::Playing),
            first_sample_delay: None,
            known_players: vec!["spotify".into()],
            artwork_size: 16,
        })
    }

    fn with_first_sample_delay(delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            samples: AtomicUsize::new(0),
            artwork_calls: AtomicUsize::new(0),
            state: Mutex::new(PlaybackState::Playing),
            first_sample_delay: Some(delay),
            known_players: vec!["spotify".into()],
            artwork_size: 16,
        })
    }

    fn samples(&self) -> usize {
        self.samples.load(Ordering::SeqCst)
    }

    fn artwork_calls(&self) -> usize {
        self.artwork_calls.load(Ordering::SeqCst)
    }
}

fn snapshot_with(title: String, state: PlaybackState) -> MediaSnapshotData {
    let mut snapshot = MediaSnapshotData::unavailable("");
    snapshot.available = true;
    snapshot.unavailable_reason.clear();
    snapshot.title = title;
    snapshot.state = state;
    snapshot.can_control = true;
    snapshot.artwork_id = "0123456789abcdef".into();
    snapshot
}

#[async_trait]
impl MediaBackend for CountingBackend {
    async fn snapshot(&self) -> MediaSnapshotData {
        let number = self.samples.fetch_add(1, Ordering::SeqCst) + 1;
        if number == 1
            && let Some(delay) = self.first_sample_delay
        {
            tokio::time::sleep(delay).await;
        }
        let state = *self.state.lock().unwrap();
        snapshot_with(format!("sample {number}"), state)
    }

    async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
        match command {
            MediaCommand::Play => *self.state.lock().unwrap() = PlaybackState::Playing,
            MediaCommand::Pause => *self.state.lock().unwrap() = PlaybackState::Paused,
            MediaCommand::SelectPlayer(id) if !self.known_players.contains(&id) => {
                return Err(MediaError::NotFound);
            }
            _ => {}
        }
        Ok(())
    }

    async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError> {
        self.artwork_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Artwork {
            artwork_id: artwork_id.to_string(),
            mime_type: "image/png".into(),
            data: vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]
                [..self.artwork_size.min(9)]
                .to_vec(),
        })
    }
}

/// Let spawned tasks run after the paused clock moves.
async fn settle() {
    for _ in 0..30 {
        tokio::task::yield_now().await;
    }
}

async fn wait_for_first_snapshot(rx: &mut tokio::sync::watch::Receiver<Option<MediaSnapshotData>>) {
    tokio::time::timeout(Duration::from_secs(5), rx.changed())
        .await
        .expect("first snapshot arrives")
        .expect("sender alive");
}

fn fast_settings() -> MediaSettings {
    MediaSettings::default()
}

#[tokio::test(start_paused = true)]
async fn no_sampling_without_a_watcher() {
    let backend = CountingBackend::new();
    let _service = MediaService::start(backend.clone(), fast_settings());
    tokio::time::advance(Duration::from_secs(5)).await;
    settle().await;
    assert_eq!(backend.samples(), 0, "nothing samples without a watcher");
}

#[tokio::test(start_paused = true)]
async fn first_watcher_gets_an_immediate_snapshot() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let started = Instant::now();
    let _guard = service.watcher_guard();
    wait_for_first_snapshot(&mut rx).await;
    assert_eq!(
        started.elapsed(),
        Duration::ZERO,
        "no delay before the first snapshot"
    );
    assert_eq!(backend.samples(), 1);
    let latest = rx.borrow().clone().expect("snapshot published");
    assert_eq!(latest.title, "sample 1");
}

#[tokio::test(start_paused = true)]
async fn samples_once_per_second_while_watched() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let _guard = service.watcher_guard();
    wait_for_first_snapshot(&mut rx).await;
    assert_eq!(backend.samples(), 1);

    tokio::time::advance(Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(backend.samples(), 2);

    tokio::time::advance(Duration::from_millis(500)).await;
    settle().await;
    assert_eq!(backend.samples(), 2, "no sample between ticks");

    tokio::time::advance(Duration::from_millis(500)).await;
    settle().await;
    assert_eq!(backend.samples(), 3);
}

#[tokio::test(start_paused = true)]
async fn sampling_stops_when_the_last_watcher_leaves() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let first = service.watcher_guard();
    let second = service.watcher_guard();
    assert_eq!(service.watcher_count(), 2);
    wait_for_first_snapshot(&mut rx).await;

    drop(first);
    assert_eq!(service.watcher_count(), 1);
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    assert!(backend.samples() >= 2, "one watcher keeps sampling");

    drop(second);
    assert_eq!(service.watcher_count(), 0);
    settle().await;
    let before = backend.samples();
    tokio::time::advance(Duration::from_secs(5)).await;
    settle().await;
    assert_eq!(backend.samples(), before, "no sampling with zero watchers");
}

#[tokio::test(start_paused = true)]
async fn control_triggers_a_resample_within_about_300_milliseconds() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let _guard = service.watcher_guard();
    wait_for_first_snapshot(&mut rx).await;
    assert_eq!(backend.samples(), 1);

    service.control(MediaCommand::Pause).await.expect("pause");
    settle().await;
    tokio::time::advance(Duration::from_millis(300)).await;
    settle().await;
    assert_eq!(backend.samples(), 2, "one resample after the control");
    let latest = rx.borrow().clone().expect("snapshot");
    assert_eq!(latest.state, PlaybackState::Paused);
}

#[tokio::test(start_paused = true)]
async fn control_without_a_watcher_does_not_sample() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    service.control(MediaCommand::Play).await.expect("play");
    tokio::time::advance(Duration::from_secs(1)).await;
    settle().await;
    assert_eq!(backend.samples(), 0);
}

#[tokio::test(start_paused = true)]
async fn stale_sample_never_overwrites_a_newer_one() {
    // The first sample is slow. The resample after a control finishes first,
    // so the slow sample must be discarded when it completes.
    let backend = CountingBackend::with_first_sample_delay(Duration::from_secs(2));
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let _guard = service.watcher_guard();
    settle().await;

    service.control(MediaCommand::Pause).await.expect("pause");
    settle().await;
    tokio::time::advance(Duration::from_millis(300)).await;
    settle().await;
    assert_eq!(rx.borrow().clone().expect("resample").title, "sample 2");

    tokio::time::advance(Duration::from_secs(3)).await;
    settle().await;
    let latest = rx.borrow_and_update().clone().expect("snapshot");
    assert_ne!(
        latest.title, "sample 1",
        "the slow sample is never published"
    );
    assert!(
        backend.samples() >= 3,
        "sampling continued after the slow sample"
    );
}

#[tokio::test(start_paused = true)]
async fn control_errors_pass_through_without_resampling() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let mut rx = service.subscribe();
    let _guard = service.watcher_guard();
    wait_for_first_snapshot(&mut rx).await;

    let result = service
        .control(MediaCommand::SelectPlayer("missing".into()))
        .await;
    assert_eq!(result, Err(MediaError::NotFound));
    tokio::time::advance(Duration::from_millis(400)).await;
    settle().await;
    assert_eq!(backend.samples(), 1, "a failed control does not resample");
}

#[tokio::test(start_paused = true)]
async fn snapshot_without_watchers_reads_the_backend_once() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let first = service.snapshot().await;
    assert_eq!(first.title, "sample 1");
    assert_eq!(backend.samples(), 1);
    assert!(
        service.subscribe().borrow().is_none(),
        "snapshot() does not publish"
    );
}

#[tokio::test(start_paused = true)]
async fn artwork_cache_serves_repeat_requests_and_evicts_least_recent() {
    let backend = CountingBackend::new();
    let service = MediaService::start(backend.clone(), fast_settings());
    let ids: Vec<String> = (0..25).map(|n| format!("{n:016x}")).collect();

    for id in &ids[..24] {
        service.artwork(id).await.expect("artwork");
    }
    assert_eq!(backend.artwork_calls(), 24);

    service.artwork(&ids[0]).await.expect("cached");
    assert_eq!(
        backend.artwork_calls(),
        24,
        "repeat request is served from cache"
    );

    service.artwork(&ids[24]).await.expect("one more");
    assert_eq!(backend.artwork_calls(), 25);

    service.artwork(&ids[1]).await.expect("evicted refetch");
    assert_eq!(backend.artwork_calls(), 26, "id 1 was least recently used");
    service.artwork(&ids[0]).await.expect("still cached");
    assert_eq!(backend.artwork_calls(), 26);
}

#[tokio::test(start_paused = true)]
async fn oversized_artwork_from_a_backend_is_refused() {
    let backend = Arc::new(CountingBackend {
        samples: AtomicUsize::new(0),
        artwork_calls: AtomicUsize::new(0),
        state: Mutex::new(PlaybackState::Playing),
        first_sample_delay: None,
        known_players: Vec::new(),
        artwork_size: 16,
    });
    struct Huge(Arc<CountingBackend>);
    #[async_trait]
    impl MediaBackend for Huge {
        async fn snapshot(&self) -> MediaSnapshotData {
            self.0.snapshot().await
        }
        async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
            self.0.control(command).await
        }
        async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError> {
            Ok(Artwork {
                artwork_id: artwork_id.to_string(),
                mime_type: "image/png".into(),
                data: vec![0; MAX_ARTWORK_BYTES + 1],
            })
        }
    }
    let service = MediaService::start(Arc::new(Huge(backend)), fast_settings());
    assert!(matches!(
        service.artwork("0123456789abcdef").await,
        Err(MediaError::Unavailable(_))
    ));
}

#[tokio::test(start_paused = true)]
async fn mock_backend_is_usable_through_the_service() {
    let service = MediaService::start(Arc::new(MockMediaBackend::new()), fast_settings());
    let mut rx = service.subscribe();
    let _guard = service.watcher_guard();
    wait_for_first_snapshot(&mut rx).await;
    let snapshot = rx.borrow().clone().expect("snapshot");
    assert!(snapshot.available);
    assert_eq!(snapshot.repeat, RepeatMode::Off);
    service
        .control(MediaCommand::Next)
        .await
        .expect("next track");
    let artwork = service
        .artwork(&snapshot.artwork_id)
        .await
        .expect("current track artwork");
    assert_eq!(artwork.mime_type, "image/png");
}

// Artwork loading.

/// Fetcher that serves fixed bytes and counts calls. It never touches the network.
struct FakeFetcher {
    declared: &'static str,
    body: Vec<u8>,
    calls: AtomicUsize,
}

#[async_trait]
impl ArtworkFetcher for FakeFetcher {
    async fn fetch_https(&self, url: &str) -> Result<(String, Vec<u8>), MediaError> {
        assert!(url.starts_with("https://"));
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.declared.to_string(), self.body.clone()))
    }
}

fn png_bytes(extra: usize) -> Vec<u8> {
    let mut bytes = PNG_HEADER.to_vec();
    bytes.resize(PNG_HEADER.len() + extra, 0x11);
    bytes
}

/// A fresh directory under the real temp root, removed when dropped.
struct TempArea {
    dir: tempfile::TempDir,
}

impl TempArea {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().expect("temp dir"),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path().join(name);
        std::fs::write(&path, bytes).expect("write fixture");
        path
    }
}

fn file_url(path: &Path) -> String {
    url::Url::from_file_path(path)
        .expect("absolute path")
        .to_string()
}

fn no_fetch() -> FakeFetcher {
    FakeFetcher {
        declared: "image/png",
        body: png_bytes(4),
        calls: AtomicUsize::new(0),
    }
}

#[tokio::test]
async fn file_url_inside_an_allowed_root_loads_with_sniffed_type() {
    let area = TempArea::new();
    let path = area.write("cover.png", &png_bytes(20));
    let roots = ArtworkRoots::new(vec![area.path().to_path_buf()]);
    let url = file_url(&path);
    let artwork = load_artwork_url_with(&url, &no_fetch(), &roots)
        .await
        .expect("loads");
    assert_eq!(artwork.mime_type, "image/png");
    assert_eq!(artwork.data, png_bytes(20));
    assert_eq!(
        artwork.artwork_id,
        deck_host::media::artwork::artwork_id(&url)
    );
}

#[tokio::test]
async fn file_url_outside_the_allowed_roots_is_refused() {
    let allowed = TempArea::new();
    let elsewhere = TempArea::new();
    let path = elsewhere.write("cover.png", &png_bytes(20));
    let roots = ArtworkRoots::new(vec![allowed.path().to_path_buf()]);
    let result = load_artwork_url_with(&file_url(&path), &no_fetch(), &roots).await;
    assert_eq!(result, Err(MediaError::InvalidArgument));
}

#[tokio::test]
async fn paths_with_parent_components_are_refused_before_canonicalising() {
    let area = TempArea::new();
    let roots = ArtworkRoots::new(vec![area.path().to_path_buf()]);
    let dotted = area.path().join("..").join("cover.png");
    assert_eq!(roots.check(&dotted), Err(MediaError::InvalidArgument));
}

#[tokio::test]
async fn missing_files_and_non_images_are_refused() {
    let area = TempArea::new();
    let roots = ArtworkRoots::new(vec![area.path().to_path_buf()]);
    let missing = area.path().join("missing.png");
    assert!(matches!(
        load_artwork_url_with(&file_url(&missing), &no_fetch(), &roots).await,
        Err(MediaError::Unavailable(_))
    ));
    let text = area.write("notes.txt", b"plain text, not an image");
    assert!(matches!(
        load_artwork_url_with(&file_url(&text), &no_fetch(), &roots).await,
        Err(MediaError::Unavailable(_))
    ));
}

#[tokio::test]
async fn oversized_and_empty_files_are_refused() {
    let area = TempArea::new();
    let roots = ArtworkRoots::new(vec![area.path().to_path_buf()]);
    let big = area.write("big.png", &png_bytes(MAX_ARTWORK_BYTES));
    assert!(matches!(
        load_artwork_url_with(&file_url(&big), &no_fetch(), &roots).await,
        Err(MediaError::Unavailable(_))
    ));
    let empty = area.write("empty.png", b"");
    assert!(matches!(
        load_artwork_url_with(&file_url(&empty), &no_fetch(), &roots).await,
        Err(MediaError::Unavailable(_))
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_escape_out_of_the_allowed_root_is_refused() {
    let allowed = TempArea::new();
    let outside = TempArea::new();
    outside.write("secret.png", &png_bytes(20));
    std::os::unix::fs::symlink(outside.path(), allowed.path().join("escape"))
        .expect("create symlink");
    let roots = ArtworkRoots::new(vec![allowed.path().to_path_buf()]);
    let via_link = allowed.path().join("escape").join("secret.png");
    let result = load_artwork_url_with(&file_url(&via_link), &no_fetch(), &roots).await;
    assert_eq!(result, Err(MediaError::InvalidArgument));
}

#[tokio::test]
async fn only_file_and_https_schemes_are_accepted() {
    let area = TempArea::new();
    let roots = ArtworkRoots::new(vec![area.path().to_path_buf()]);
    let fetcher = no_fetch();
    for url in [
        "http://example.test/cover.png",
        "ftp://example.test/cover.png",
        "data:image/png;base64,AAAA",
        "not a url",
    ] {
        assert_eq!(
            load_artwork_url_with(url, &fetcher, &roots).await,
            Err(MediaError::InvalidArgument),
            "{url}"
        );
    }
    assert_eq!(
        fetcher.calls.load(Ordering::SeqCst),
        0,
        "no fetch for refused schemes"
    );
}

#[tokio::test]
async fn https_artwork_uses_the_injected_fetcher_and_checks_the_type() {
    let roots = ArtworkRoots::new(Vec::new());
    let url = "https://images.example.test/cover.png";

    let fetcher = no_fetch();
    let artwork = load_artwork_url_with(url, &fetcher, &roots)
        .await
        .expect("png accepted");
    assert_eq!(artwork.mime_type, "image/png");
    assert_eq!(fetcher.calls.load(Ordering::SeqCst), 1);

    let mismatched = FakeFetcher {
        declared: "image/jpeg",
        body: png_bytes(4),
        calls: AtomicUsize::new(0),
    };
    assert!(matches!(
        load_artwork_url_with(url, &mismatched, &roots).await,
        Err(MediaError::Unavailable(_))
    ));

    let html = FakeFetcher {
        declared: "text/html",
        body: b"<html></html>".to_vec(),
        calls: AtomicUsize::new(0),
    };
    assert!(matches!(
        load_artwork_url_with(url, &html, &roots).await,
        Err(MediaError::Unavailable(_))
    ));
}

#[tokio::test]
async fn https_artwork_over_one_mebibyte_is_refused() {
    let roots = ArtworkRoots::new(Vec::new());
    let fetcher = FakeFetcher {
        declared: "image/png",
        body: png_bytes(MAX_ARTWORK_BYTES),
        calls: AtomicUsize::new(0),
    };
    assert!(matches!(
        load_artwork_url_with("https://images.example.test/big.png", &fetcher, &roots).await,
        Err(MediaError::Unavailable(_))
    ));
}
