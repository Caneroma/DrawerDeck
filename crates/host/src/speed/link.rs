//! The transfer of the speed test over HTTP: several streams side by side, each one stopped at the
//! time or the bytes of the limits. Redirects are not followed, no cookies are kept, and what is
//! received is counted and dropped; an upload is one part at a time, so memory stays small.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout_at};

use super::{Direction, Limits, Link};

/// The test server: the only address the speed test talks to. It is never used by a test.
pub const SPEED_SERVER: &str = "https://speed.cloudflare.com";
/// How many streams run side by side: six down, four up.
const DOWN_STREAMS: usize = 6;
const UP_STREAMS: usize = 4;
/// A request that fails or is refused (429 too) is asked again after `RETRY_AFTER`, at most
/// `MAX_RETRIES` times in one run.
const RETRY_AFTER: Duration = Duration::from_millis(300);
const MAX_RETRIES: usize = 5;
/// The size of one download request; a stream takes the next one when it ends.
const DOWN_REQUEST_BYTES: u64 = 25_000_000;
/// The first upload part, and the most a part grows to: a part doubles while one took under
/// `UP_GROWS_UNDER`, so that slow sending still gets parts through, and only one part is in memory.
const UP_FIRST_PART: u64 = 64 * 1024;
const UP_MAX_PART: u64 = 1_048_576;
const UP_GROWS_UNDER: Duration = Duration::from_millis(300);
/// How long one request may take, all of it.
const REQUEST_WAIT: Duration = Duration::from_secs(15);

/// The test over HTTP to a test server.
pub struct HttpLink {
    client: reqwest::Client,
    server: String,
}

impl HttpLink {
    /// The link to `server`, such as `https://speed.cloudflare.com`.
    pub fn new(server: impl Into<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_WAIT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("DrawerDeck")
            .build()
            .expect("valid HTTP client configuration");
        Self {
            client,
            server: server.into().trim_end_matches('/').to_string(),
        }
    }

    /// The link to the test server of this PC.
    pub fn this_pc() -> Self {
        Self::new(SPEED_SERVER)
    }
}

#[async_trait]
impl Link for HttpLink {
    async fn transfer(&self, direction: Direction, limits: Limits, moved: Arc<AtomicU64>) {
        let deadline = Instant::now() + limits.time;
        let mut streams = JoinSet::new();
        // The bytes of the upload parts that arrived or are on their way: the limit counts these.
        let claimed = Arc::new(AtomicU64::new(0));
        // The retries of all streams of this run.
        let retries = Arc::new(AtomicUsize::new(0));
        let wanted = match direction {
            Direction::Down => DOWN_STREAMS,
            Direction::Up => UP_STREAMS,
        };
        for _ in 0..wanted {
            let client = self.client.clone();
            let server = self.server.clone();
            let moved = Arc::clone(&moved);
            let retries = Arc::clone(&retries);
            match direction {
                Direction::Down => {
                    streams.spawn(download(
                        client,
                        server,
                        moved,
                        retries,
                        limits.down_bytes,
                        deadline,
                    ));
                }
                Direction::Up => {
                    streams.spawn(upload(
                        client,
                        server,
                        moved,
                        Arc::clone(&claimed),
                        retries,
                        limits.up_bytes,
                        deadline,
                    ));
                }
            }
        }
        while streams.join_next().await.is_some() {}
    }
}

/// Waits before a request is asked again, when the run has retries left. False: give the stream up.
async fn retry_later(retries: &AtomicUsize, deadline: Instant) -> bool {
    if retries.fetch_add(1, Ordering::SeqCst) >= MAX_RETRIES {
        return false;
    }
    sleep(RETRY_AFTER).await;
    Instant::now() < deadline
}

/// Asks for downloads one after another and counts what arrives, until the limit or the deadline.
async fn download(
    client: reqwest::Client,
    server: String,
    moved: Arc<AtomicU64>,
    retries: Arc<AtomicUsize>,
    limit: u64,
    deadline: Instant,
) {
    while Instant::now() < deadline && moved.load(Ordering::SeqCst) < limit {
        let url = format!("{server}/__down?bytes={DOWN_REQUEST_BYTES}");
        let Ok(sent) = timeout_at(deadline, client.get(url).send()).await else {
            return;
        };
        let mut response = match sent {
            Ok(response) if response.status().is_success() => response,
            _ => {
                if retry_later(&retries, deadline).await {
                    continue;
                }
                return;
            }
        };
        loop {
            match timeout_at(deadline, response.chunk()).await {
                Ok(Ok(Some(chunk))) => {
                    let size = chunk.len() as u64;
                    let total = moved.fetch_add(size, Ordering::SeqCst) + size;
                    if total >= limit {
                        return;
                    }
                }
                Ok(Ok(None)) => break,
                _ => return,
            }
        }
    }
}

/// Sends upload parts one after another. A part is claimed before it is sent, so that the streams
/// together never send more than the limit; it is counted as moved when it arrived. A part that
/// fails is given back and sent again when the run has retries left.
async fn upload(
    client: reqwest::Client,
    server: String,
    moved: Arc<AtomicU64>,
    claimed: Arc<AtomicU64>,
    retries: Arc<AtomicUsize>,
    limit: u64,
    deadline: Instant,
) {
    let url = format!("{server}/__up");
    let mut part = UP_FIRST_PART.min(limit);
    while Instant::now() < deadline {
        let before = claimed.fetch_add(part, Ordering::SeqCst);
        if before + part > limit {
            claimed.fetch_sub(part, Ordering::SeqCst);
            return;
        }
        let started = Instant::now();
        let body = vec![0u8; part as usize];
        match timeout_at(deadline, client.post(&url).body(body).send()).await {
            Ok(Ok(response)) if response.status().is_success() => {
                let _ = response.bytes().await;
                moved.fetch_add(part, Ordering::SeqCst);
            }
            Ok(_) => {
                claimed.fetch_sub(part, Ordering::SeqCst);
                if retry_later(&retries, deadline).await {
                    continue;
                }
                return;
            }
            Err(_) => {
                claimed.fetch_sub(part, Ordering::SeqCst);
                return;
            }
        }
        if started.elapsed() < UP_GROWS_UNDER {
            part = (part * 2).min(UP_MAX_PART).min(limit);
        }
    }
}

/// The pretended link of a dev host: it sends nothing and gives a quarter of the limit in a second.
pub struct PretendLink;

#[async_trait]
impl Link for PretendLink {
    async fn transfer(&self, direction: Direction, limits: Limits, moved: Arc<AtomicU64>) {
        sleep(limits.time.min(Duration::from_secs(1))).await;
        let limit = match direction {
            Direction::Down => limits.down_bytes,
            Direction::Up => limits.up_bytes,
        };
        moved.store(limit / 4, Ordering::SeqCst);
    }
}

/// A link that never moves anything: a test on it runs until it is stopped. For tests and for a host
/// that does not measure.
pub struct NoTraffic;

#[async_trait]
impl Link for NoTraffic {
    async fn transfer(&self, _direction: Direction, _limits: Limits, _moved: Arc<AtomicU64>) {
        std::future::pending::<()>().await;
    }
}
