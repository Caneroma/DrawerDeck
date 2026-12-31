//! Demand-driven media sampling, latest-value publishing, and the artwork cache.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::{Artwork, MediaBackend, MediaCommand, MediaError, MediaSnapshotData};
use crate::media::artwork::MAX_ARTWORK_BYTES;
use crate::watchers::{WatcherCount, WatcherGuard, new_watcher_count};

/// Time between samples while at least one phone watches media.
pub const MEDIA_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// Delay before the sample that follows a successful control, so the phone
/// sees the change quickly without racing the player.
pub const MEDIA_RESAMPLE_DELAY: Duration = Duration::from_millis(250);

/// Room for the covers and logos of a full snapshot, so that switching reloads none.
const ARTWORK_CACHE_ENTRIES: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaSettings {
    pub sample_interval: Duration,
    pub resample_delay: Duration,
}

impl Default for MediaSettings {
    fn default() -> Self {
        Self {
            sample_interval: MEDIA_SAMPLE_INTERVAL,
            resample_delay: MEDIA_RESAMPLE_DELAY,
        }
    }
}

struct Shared {
    backend: Arc<dyn MediaBackend>,
    tx: watch::Sender<Option<MediaSnapshotData>>,
    watchers: WatcherCount,
    /// Ticket taken when a sample starts. A result is published only if its
    /// ticket is newer than the last published one.
    next_ticket: AtomicU64,
    published_ticket: Mutex<u64>,
    artwork: Mutex<ArtworkCache>,
    settings: MediaSettings,
}

struct ServiceInner {
    shared: Arc<Shared>,
    sampler: Mutex<Option<JoinHandle<()>>>,
}

impl Drop for ServiceInner {
    fn drop(&mut self) {
        if let Ok(mut sampler) = self.sampler.lock()
            && let Some(handle) = sampler.take()
        {
            handle.abort();
        }
    }
}

/// Shared media service. Clones share one sampler and one artwork cache.
#[derive(Clone)]
pub struct MediaService {
    inner: Arc<ServiceInner>,
}

impl MediaService {
    /// Start the service. Must be called inside a Tokio runtime. Sampling
    /// begins only when a watcher guard exists.
    pub fn start(backend: Arc<dyn MediaBackend>, settings: MediaSettings) -> Self {
        let (tx, _initial_rx) = watch::channel(None);
        let shared = Arc::new(Shared {
            backend,
            tx,
            watchers: new_watcher_count(),
            next_ticket: AtomicU64::new(0),
            published_ticket: Mutex::new(0),
            artwork: Mutex::new(ArtworkCache::default()),
            settings,
        });
        let sampler = tokio::spawn(run_sampler(Arc::clone(&shared)));
        Self {
            inner: Arc::new(ServiceInner {
                shared,
                sampler: Mutex::new(Some(sampler)),
            }),
        }
    }

    /// The latest published snapshot while someone watches. Otherwise the
    /// backend is read once, and the result is not published.
    pub async fn snapshot(&self) -> MediaSnapshotData {
        if self.watcher_count() > 0
            && let Some(latest) = self.inner.shared.tx.borrow().clone()
        {
            return latest;
        }
        let mut snapshot = self.inner.shared.backend.snapshot().await;
        snapshot.timestamp_ms = now_ms();
        snapshot
    }

    /// The PC's state read now from the backend, never the last published sample: for a caller
    /// that has just set something and must see that it took. While somebody watches, the result
    /// is published as the newest sample, so that the phones see it at once.
    pub async fn snapshot_now(&self) -> MediaSnapshotData {
        let shared = &self.inner.shared;
        let ticket = shared.next_ticket.fetch_add(1, Ordering::SeqCst) + 1;
        let mut snapshot = shared.backend.snapshot_now().await;
        snapshot.timestamp_ms = now_ms();
        if *shared.watchers.borrow() > 0 {
            publish(shared, ticket, snapshot.clone());
        }
        snapshot
    }

    pub fn subscribe(&self) -> watch::Receiver<Option<MediaSnapshotData>> {
        self.inner.shared.tx.subscribe()
    }

    /// Mark one connection as watching media. Sampling runs while at least
    /// one guard is alive.
    pub fn watcher_guard(&self) -> WatcherGuard {
        WatcherGuard::acquire(&self.inner.shared.watchers)
    }

    pub fn watcher_count(&self) -> usize {
        *self.inner.shared.watchers.borrow()
    }

    /// Forward a control to the backend. After success, schedule a sample so
    /// the phone sees the change.
    pub async fn control(&self, command: MediaCommand) -> Result<(), MediaError> {
        self.inner.shared.backend.control(command).await?;
        let shared = Arc::clone(&self.inner.shared);
        tokio::spawn(async move {
            tokio::time::sleep(shared.settings.resample_delay).await;
            if *shared.watchers.borrow() > 0 {
                sample_and_publish(&shared).await;
            }
        });
        Ok(())
    }

    /// Artwork bytes for an id. Recently used items come from a small cache.
    pub async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError> {
        let cached = lock(&self.inner.shared.artwork).get(artwork_id);
        if let Some(artwork) = cached {
            return Ok(artwork);
        }
        let artwork = self.inner.shared.backend.artwork(artwork_id).await?;
        if artwork.data.len() > MAX_ARTWORK_BYTES {
            return Err(MediaError::Unavailable(
                "artwork is larger than 1 MiB".into(),
            ));
        }
        lock(&self.inner.shared.artwork).insert(artwork.clone());
        Ok(artwork)
    }
}

async fn run_sampler(shared: Arc<Shared>) {
    let mut watchers = shared.watchers.subscribe();
    loop {
        // Idle until someone watches. Acting on `changed` keeps this loop from spinning.
        loop {
            let count = *watchers.borrow_and_update();
            if count > 0 {
                break;
            }
            if watchers.changed().await.is_err() {
                return;
            }
        }

        // The first tick of an interval completes at once, which gives the
        // immediate snapshot for the first watcher.
        let mut ticker = tokio::time::interval(shared.settings.sample_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                biased;
                changed = watchers.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    if *watchers.borrow_and_update() == 0 {
                        break;
                    }
                }
                _ = ticker.tick() => {
                    sample_and_publish(&shared).await;
                }
            }
        }
    }
}

async fn sample_and_publish(shared: &Shared) {
    let ticket = shared.next_ticket.fetch_add(1, Ordering::SeqCst) + 1;
    let mut snapshot = shared.backend.snapshot().await;
    snapshot.timestamp_ms = now_ms();
    publish(shared, ticket, snapshot);
}

/// Publishes a snapshot read under `ticket`, unless a newer read was published already.
fn publish(shared: &Shared, ticket: u64, snapshot: MediaSnapshotData) {
    let mut published = lock(&shared.published_ticket);
    if ticket <= *published {
        return;
    }
    *published = ticket;
    shared.tx.send_replace(Some(snapshot));
}

/// Small LRU of artwork. The front is the least recently used entry.
#[derive(Default)]
struct ArtworkCache {
    entries: VecDeque<Artwork>,
}

impl ArtworkCache {
    fn get(&mut self, artwork_id: &str) -> Option<Artwork> {
        let position = self
            .entries
            .iter()
            .position(|entry| entry.artwork_id == artwork_id)?;
        let entry = self.entries.remove(position)?;
        let copy = entry.clone();
        self.entries.push_back(entry);
        Some(copy)
    }

    fn insert(&mut self, artwork: Artwork) {
        if artwork.data.len() > MAX_ARTWORK_BYTES {
            return;
        }
        self.entries
            .retain(|entry| entry.artwork_id != artwork.artwork_id);
        self.entries.push_back(artwork);
        while self.entries.len() > ARTWORK_CACHE_ENTRIES {
            self.entries.pop_front();
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod ordering_tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// First call is slow, later calls answer at once. Titles name the call number.
    struct SlowFirst {
        calls: AtomicUsize,
    }

    #[async_trait::async_trait]
    impl MediaBackend for SlowFirst {
        async fn snapshot(&self) -> MediaSnapshotData {
            let number = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if number == 1 {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            let mut snapshot = MediaSnapshotData::unavailable("");
            snapshot.available = true;
            snapshot.title = format!("sample {number}");
            snapshot
        }

        async fn control(&self, _command: MediaCommand) -> Result<(), MediaError> {
            Ok(())
        }

        async fn artwork(&self, _artwork_id: &str) -> Result<Artwork, MediaError> {
            Err(MediaError::NotFound)
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_sample_finishing_last_is_dropped() {
        let (tx, _initial_rx) = watch::channel(None);
        let shared = Shared {
            backend: Arc::new(SlowFirst {
                calls: AtomicUsize::new(0),
            }),
            tx,
            watchers: new_watcher_count(),
            next_ticket: AtomicU64::new(0),
            published_ticket: Mutex::new(0),
            artwork: Mutex::new(ArtworkCache::default()),
            settings: MediaSettings::default(),
        };
        let slow = sample_and_publish(&shared);
        let fast = async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            sample_and_publish(&shared).await;
        };
        tokio::join!(slow, fast);
        let published = shared
            .tx
            .borrow()
            .clone()
            .expect("a snapshot was published");
        assert_eq!(
            published.title, "sample 2",
            "the slow first sample must not overwrite"
        );
        assert_eq!(*lock(&shared.published_ticket), 2);
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artwork(id: &str, size: usize) -> Artwork {
        Artwork {
            artwork_id: id.to_string(),
            mime_type: "image/png".into(),
            data: vec![0; size],
        }
    }

    #[test]
    fn cache_evicts_the_least_recently_used_entry() {
        let mut cache = ArtworkCache::default();
        for index in 0..ARTWORK_CACHE_ENTRIES {
            cache.insert(artwork(&format!("id{index}"), 4));
        }
        assert!(cache.get("id0").is_some(), "touching id0 makes it recent");
        cache.insert(artwork("new", 4));
        assert_eq!(cache.len(), ARTWORK_CACHE_ENTRIES);
        assert!(cache.get("id1").is_none(), "id1 was the least recent");
        assert!(cache.get("id0").is_some());
        assert!(cache.get("new").is_some());
    }

    #[test]
    fn cache_skips_entries_over_one_mebibyte() {
        let mut cache = ArtworkCache::default();
        cache.insert(artwork("big", MAX_ARTWORK_BYTES + 1));
        assert_eq!(cache.len(), 0);
        cache.insert(artwork("fits", MAX_ARTWORK_BYTES));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn cache_replaces_an_entry_with_the_same_id() {
        let mut cache = ArtworkCache::default();
        cache.insert(artwork("same", 1));
        cache.insert(artwork("same", 2));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.get("same").map(|a| a.data.len()), Some(2));
    }
}
