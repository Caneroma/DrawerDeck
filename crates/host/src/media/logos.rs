//! The program logos of the sources: each is looked up once, off the snapshot's
//! path, and kept. A device only ever gets one by its id, from this memory.

use std::sync::{Arc, Mutex, PoisonError};

use super::artwork::{MAX_ARTWORK_BYTES, artwork_id};
use super::{Artwork, MAX_SOURCES};

/// Twice the sources of a snapshot, so that a logo in one is never dropped.
const MEMORY: usize = 2 * MAX_SOURCES;

/// What a source's program is known by: on Linux the desktop entry and the bus
/// name's program, on Windows the program file's name and nothing.
pub type LogoKey = (String, String);
/// The logo of a program as PNG, or None. It reads files and can take seconds.
pub type LogoLookup = Arc<dyn Fn(&LogoKey) -> Option<Vec<u8>> + Send + Sync>;

/// None as the picture: being looked up, or the program has no logo.
type Kept = Vec<(LogoKey, Option<Artwork>)>;

/// Without a lookup no source has a logo.
#[derive(Default)]
pub struct Logos {
    lookup: Option<LogoLookup>,
    kept: Arc<Mutex<Kept>>,
}

impl Logos {
    pub fn new(lookup: LogoLookup) -> Self {
        Self {
            lookup: Some(lookup),
            kept: Arc::default(),
        }
    }

    /// The id of the logo, or empty while none is known. The first call for a key
    /// starts its lookup on a blocking thread, so it needs a Tokio runtime.
    pub fn id(&self, key: LogoKey) -> String {
        let Some(lookup) = &self.lookup else {
            return String::new();
        };
        let mut kept = lock(&self.kept);
        if let Some(at) = kept.iter().position(|(known, _)| *known == key) {
            let entry = kept.remove(at);
            let id = entry.1.as_ref().map(|logo| logo.artwork_id.clone());
            kept.push(entry);
            return id.unwrap_or_default();
        }
        kept.push((key.clone(), None));
        if kept.len() > MEMORY {
            kept.remove(0);
        }
        drop(kept);
        let lookup = Arc::clone(lookup);
        let kept = Arc::clone(&self.kept);
        tokio::task::spawn_blocking(move || {
            let Some(data) = lookup(&key).filter(|data| data.len() <= MAX_ARTWORK_BYTES) else {
                return;
            };
            let logo = Artwork {
                artwork_id: artwork_id(&format!("logo\n{}\n{}", key.0, key.1)),
                mime_type: "image/png".to_string(),
                data,
            };
            if let Some(entry) = lock(&kept).iter_mut().find(|(known, _)| *known == key) {
                entry.1 = Some(logo);
            }
        });
        String::new()
    }

    pub fn get(&self, artwork_id: &str) -> Option<Artwork> {
        lock(&self.kept)
            .iter()
            .filter_map(|(_, logo)| logo.as_ref())
            .find(|logo| logo.artwork_id == artwork_id)
            .cloned()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;

    async fn id_of(logos: &Logos, key: &LogoKey) -> String {
        for _ in 0..200 {
            let id = logos.id(key.clone());
            if !id.is_empty() {
                return id;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        String::new()
    }

    #[tokio::test]
    async fn a_logo_is_looked_up_once_comes_later_and_is_served_by_its_id() {
        let asked = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&asked);
        let logos = Logos::new(Arc::new(move |key: &LogoKey| {
            count.fetch_add(1, Ordering::SeqCst);
            (key.1 == "spotify").then(|| b"png".to_vec())
        }));
        let spotify = (String::new(), "spotify".to_string());
        assert_eq!(
            logos.id(spotify.clone()),
            "",
            "the first call does not wait"
        );
        let id = id_of(&logos, &spotify).await;
        assert_eq!(id.len(), 16);
        assert_eq!(logos.get(&id).map(|logo| logo.data), Some(b"png".to_vec()));
        assert_eq!(logos.get("ffffffffffffffff"), None);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn without_a_lookup_there_is_no_logo() {
        assert_eq!(Logos::default().id(Default::default()), "");
    }
}
