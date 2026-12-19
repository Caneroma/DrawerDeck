//! Demand counting for streams that are sampled only while a phone watches them.

use std::sync::Arc;

use tokio::sync::watch;

/// Number of live watcher guards for one service, published so sampling tasks
/// can wait for demand.
pub type WatcherCount = Arc<watch::Sender<usize>>;

pub fn new_watcher_count() -> WatcherCount {
    let (tx, _initial_rx) = watch::channel(0usize);
    Arc::new(tx)
}

/// Counts one connection watching a stream. Dropping it releases the count.
#[must_use = "dropping the guard immediately stops demand-driven sampling for it"]
pub struct WatcherGuard {
    count: WatcherCount,
}

impl WatcherGuard {
    pub fn acquire(count: &WatcherCount) -> Self {
        count.send_modify(|current| *current += 1);
        Self {
            count: Arc::clone(count),
        }
    }
}

impl Drop for WatcherGuard {
    fn drop(&mut self) {
        self.count
            .send_modify(|current| *current = current.saturating_sub(1));
    }
}
