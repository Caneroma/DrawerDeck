//! Usage adapters, scheduler, cache, and watch stream.

pub mod antigravity;
pub mod claude;
pub mod mock;
pub mod opencode;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use deck_protocol::{ProviderUsage, UsageGroup, UsageSnapshot, UsageState};
use prost::Message;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;

pub use antigravity::AntigravityAdapter;
pub use claude::ClaudeAdapter;
pub use mock::MockUsageAdapter;
pub use opencode::OpenCodeAdapter;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaudeConfig {
    pub enabled: bool,
    pub poll_secs: u64,
    pub credentials_path: Option<PathBuf>,
    pub api_url: Option<String>,
}

impl Default for ClaudeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            poll_secs: 60,
            credentials_path: None,
            api_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenCodeConfig {
    pub enabled: bool,
    pub poll_secs: u64,
    pub api_key_env: String,
    pub credentials_db: Option<PathBuf>,
    pub usage_url: Option<String>,
}

impl Default for OpenCodeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            poll_secs: 30,
            api_key_env: "OPENCODE_API_KEY".into(),
            credentials_db: None,
            usage_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AntigravityConfig {
    pub enabled: bool,
    pub poll_secs: u64,
    pub command: String,
}

impl Default for AntigravityConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            poll_secs: 60,
            command: "agy".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UsageConfig {
    pub claude: ClaudeConfig,
    pub opencode: OpenCodeConfig,
    pub antigravity: AntigravityConfig,
}

impl UsageConfig {
    pub fn build_adapters(&self) -> Vec<Box<dyn UsageAdapter>> {
        let mut adapters: Vec<Box<dyn UsageAdapter>> = Vec::new();
        if self.claude.enabled {
            adapters.push(Box::new(ClaudeAdapter::from_config(&self.claude)));
        }
        if self.opencode.enabled {
            let usage_url = self
                .opencode
                .usage_url
                .clone()
                .unwrap_or_else(|| opencode::DEFAULT_USAGE_URL.to_string());
            adapters.push(Box::new(OpenCodeAdapter::from_config(
                self.opencode.api_key_env.clone(),
                self.opencode.credentials_db.clone(),
                usage_url,
                Duration::from_secs(self.opencode.poll_secs),
            )));
        }
        if self.antigravity.enabled {
            adapters.push(Box::new(AntigravityAdapter::new(
                self.antigravity.command.clone(),
                Duration::from_secs(self.antigravity.poll_secs),
            )));
        }
        adapters
    }

    pub fn dev_adapters() -> Vec<Box<dyn UsageAdapter>> {
        mock::dev_adapters()
    }
}

#[async_trait]
pub trait UsageAdapter: Send + Sync {
    fn provider_id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn poll_interval(&self) -> Duration;
    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProviderReading {
    pub plan: String,
    pub groups: Vec<UsageGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UsageFetchError {
    #[error("{0}")]
    AuthRequired(String),

    #[error("{0}")]
    Unavailable(String),

    #[error("{message}")]
    RateLimited {
        message: String,
        retry_after: Option<Duration>,
    },

    #[error("{0}")]
    Transient(String),
}

impl UsageFetchError {
    pub fn message(&self) -> &str {
        match self {
            Self::AuthRequired(message)
            | Self::Unavailable(message)
            | Self::RateLimited { message, .. }
            | Self::Transient(message) => message,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageSettings {
    pub manual_min_interval: Duration,
    pub max_backoff: Duration,
}

impl Default for UsageSettings {
    fn default() -> Self {
        Self {
            manual_min_interval: Duration::from_secs(5),
            max_backoff: Duration::from_secs(300),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UsageError {
    #[error("provider not found: {0}")]
    ProviderNotFound(String),

    #[error("rate limited; retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },

    #[error("fetch failed: {0}")]
    FetchFailed(String),

    #[error("internal error: {0}")]
    Internal(String),
}

struct Shared {
    tx: watch::Sender<UsageSnapshot>,
    core: tokio::sync::Mutex<CoreState>,
    cache_path: Option<PathBuf>,
    settings: UsageSettings,
}

struct CoreState {
    providers: Vec<ProviderUsage>,
    last_fetched_at_ms: u64,
}

struct ProviderHandle {
    id: &'static str,
    cmd_tx: mpsc::Sender<Command>,
}

enum Command {
    Refresh { reply: oneshot::Sender<ManualReply> },
}

enum ManualReply {
    Fetched(Result<(), UsageFetchError>),
    RateLimited { retry_after_secs: u64 },
}

struct ServiceInner {
    shared: Arc<Shared>,
    handles: Vec<ProviderHandle>,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

impl Drop for ServiceInner {
    fn drop(&mut self) {
        if let Ok(tasks) = self.tasks.lock() {
            for task in tasks.iter() {
                task.abort();
            }
        }
    }
}

#[derive(Clone)]
pub struct UsageService {
    inner: Arc<ServiceInner>,
}

impl UsageService {
    pub async fn start(
        adapters: Vec<Box<dyn UsageAdapter>>,
        cache_path: Option<PathBuf>,
        settings: UsageSettings,
    ) -> Self {
        let now = now_ms();
        let cached = cache_path.as_deref().and_then(load_cache);
        let mut providers = Vec::with_capacity(adapters.len());
        for adapter in &adapters {
            let id = adapter.provider_id();
            let usage = if let Some(entry) = cached
                .as_ref()
                .and_then(|snapshot| snapshot.providers.iter().find(|p| p.id == id))
            {
                ProviderUsage {
                    id: id.to_string(),
                    display_name: adapter.display_name().to_string(),
                    state: UsageState::Stale as i32,
                    message: "Cached data; refreshing".into(),
                    groups: entry.groups.clone(),
                    updated_at_ms: entry.updated_at_ms,
                    next_refresh_at_ms: now,
                    plan: entry.plan.clone(),
                }
            } else {
                ProviderUsage {
                    id: id.to_string(),
                    display_name: adapter.display_name().to_string(),
                    state: UsageState::Stale as i32,
                    message: "Waiting for first refresh".into(),
                    groups: Vec::new(),
                    updated_at_ms: 0,
                    next_refresh_at_ms: now,
                    plan: String::new(),
                }
            };
            providers.push(usage);
        }

        let snapshot = UsageSnapshot {
            fetched_at_ms: now,
            providers: providers.clone(),
        };
        let (tx, _initial_rx) = watch::channel(snapshot);
        let shared = Arc::new(Shared {
            tx,
            core: tokio::sync::Mutex::new(CoreState {
                providers,
                last_fetched_at_ms: now,
            }),
            cache_path,
            settings,
        });

        let mut handles = Vec::with_capacity(adapters.len());
        let mut tasks = Vec::with_capacity(adapters.len());
        for (index, adapter) in adapters.into_iter().enumerate() {
            let (cmd_tx, cmd_rx) = mpsc::channel(8);
            handles.push(ProviderHandle {
                id: adapter.provider_id(),
                cmd_tx,
            });
            let task_shared = shared.clone();
            tasks.push(tokio::spawn(run_provider(
                task_shared,
                index,
                adapter,
                cmd_rx,
            )));
        }

        Self {
            inner: Arc::new(ServiceInner {
                shared,
                handles,
                tasks: Mutex::new(tasks),
            }),
        }
    }

    pub fn snapshot(&self) -> UsageSnapshot {
        self.inner.shared.tx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<UsageSnapshot> {
        self.inner.shared.tx.subscribe()
    }

    pub async fn refresh(&self, provider_id: Option<&str>) -> Result<(), UsageError> {
        match provider_id {
            Some(id) => {
                let handle = self
                    .inner
                    .handles
                    .iter()
                    .find(|handle| handle.id == id)
                    .ok_or_else(|| UsageError::ProviderNotFound(id.to_string()))?;
                let reply = send_refresh(handle).await?;
                match reply {
                    ManualReply::Fetched(Ok(())) => Ok(()),
                    ManualReply::Fetched(Err(error)) => {
                        Err(UsageError::FetchFailed(error.message().to_string()))
                    }
                    ManualReply::RateLimited { retry_after_secs } => {
                        Err(UsageError::RateLimited { retry_after_secs })
                    }
                }
            }
            None => {
                let mut receivers = Vec::with_capacity(self.inner.handles.len());
                for handle in &self.inner.handles {
                    let (reply_tx, reply_rx) = oneshot::channel();
                    handle
                        .cmd_tx
                        .send(Command::Refresh { reply: reply_tx })
                        .await
                        .map_err(|_| {
                            UsageError::Internal("usage provider task stopped".to_string())
                        })?;
                    receivers.push(reply_rx);
                }
                let mut rate_limited: Option<u64> = None;
                for receiver in receivers {
                    let reply = receiver.await.map_err(|_| {
                        UsageError::Internal("usage provider task stopped".to_string())
                    })?;
                    if let ManualReply::RateLimited { retry_after_secs } = reply {
                        rate_limited = Some(
                            rate_limited
                                .map_or(retry_after_secs, |current| current.max(retry_after_secs)),
                        );
                    }
                }
                match rate_limited {
                    Some(retry_after_secs) => Err(UsageError::RateLimited { retry_after_secs }),
                    None => Ok(()),
                }
            }
        }
    }
}

async fn send_refresh(handle: &ProviderHandle) -> Result<ManualReply, UsageError> {
    let (reply_tx, reply_rx) = oneshot::channel();
    handle
        .cmd_tx
        .send(Command::Refresh { reply: reply_tx })
        .await
        .map_err(|_| UsageError::Internal("usage provider task stopped".to_string()))?;
    reply_rx
        .await
        .map_err(|_| UsageError::Internal("usage provider task stopped".to_string()))
}

async fn run_provider(
    shared: Arc<Shared>,
    index: usize,
    adapter: Box<dyn UsageAdapter>,
    mut cmd_rx: mpsc::Receiver<Command>,
) {
    let mut next_attempt = Instant::now();
    let mut consecutive_failures: u32 = 0;
    let mut last_manual: Option<Instant> = None;

    loop {
        tokio::select! {
            maybe_command = cmd_rx.recv() => {
                let Some(Command::Refresh { reply }) = maybe_command else {
                    break;
                };
                if let Some(last) = last_manual {
                    let elapsed = last.elapsed();
                    if elapsed < shared.settings.manual_min_interval {
                        let remaining = shared.settings.manual_min_interval.saturating_sub(elapsed);
                        let retry_after_secs = remaining.as_secs_f64().ceil().max(1.0) as u64;
                        let _ = reply.send(ManualReply::RateLimited { retry_after_secs });
                        continue;
                    }
                }
                last_manual = Some(Instant::now());
                let (result, delay) = fetch_and_apply(
                    &shared,
                    index,
                    adapter.as_ref(),
                    &mut consecutive_failures,
                ).await;
                next_attempt = Instant::now() + delay;
                let _ = reply.send(ManualReply::Fetched(result));
            }
            _ = tokio::time::sleep_until(next_attempt) => {
                let (_result, delay) = fetch_and_apply(
                    &shared,
                    index,
                    adapter.as_ref(),
                    &mut consecutive_failures,
                ).await;
                next_attempt = Instant::now() + delay;
            }
        }
    }
}

async fn fetch_and_apply(
    shared: &Shared,
    index: usize,
    adapter: &dyn UsageAdapter,
    consecutive_failures: &mut u32,
) -> (Result<(), UsageFetchError>, Duration) {
    match adapter.fetch().await {
        Ok(reading) => {
            *consecutive_failures = 0;
            let delay = adapter.poll_interval();
            let updated_at_ms = now_ms();
            let next_refresh_at_ms = updated_at_ms.saturating_add(duration_ms(delay));
            publish_provider(shared, index, move |usage| {
                usage.state = UsageState::Ok as i32;
                usage.message.clear();
                usage.groups = reading.groups;
                usage.plan = reading.plan;
                usage.updated_at_ms = updated_at_ms;
                usage.next_refresh_at_ms = next_refresh_at_ms;
            })
            .await;
            (Ok(()), delay)
        }
        Err(error) => {
            *consecutive_failures = consecutive_failures.saturating_add(1);
            let delay = compute_backoff(
                adapter.poll_interval(),
                &error,
                *consecutive_failures,
                shared.settings.max_backoff,
            );
            let now = now_ms();
            let next_refresh_at_ms = now.saturating_add(duration_ms(delay));
            let message = error.message().to_string();
            let state_without_windows = match &error {
                UsageFetchError::AuthRequired(_) => UsageState::AuthRequired,
                UsageFetchError::Unavailable(_) => UsageState::Unavailable,
                UsageFetchError::RateLimited { .. } | UsageFetchError::Transient(_) => {
                    UsageState::Error
                }
            };
            publish_provider(shared, index, move |usage| {
                let has_windows = usage.groups.iter().any(|group| !group.windows.is_empty());
                usage.state = if has_windows {
                    UsageState::Stale as i32
                } else {
                    state_without_windows as i32
                };
                usage.message = message;
                usage.next_refresh_at_ms = next_refresh_at_ms;
            })
            .await;
            (Err(error), delay)
        }
    }
}

fn compute_backoff(
    poll_interval: Duration,
    error: &UsageFetchError,
    failures: u32,
    max_backoff: Duration,
) -> Duration {
    let mut doubling = poll_interval;
    for _ in 0..failures.min(16) {
        doubling = doubling.saturating_mul(2);
    }
    let mut delay = doubling.min(max_backoff);
    if let UsageFetchError::RateLimited { retry_after, .. } = error {
        delay = delay.max(poll_interval);
        if let Some(retry_after) = retry_after {
            delay = delay.max(*retry_after);
        }
    }
    delay.min(max_backoff)
}

async fn publish_provider(shared: &Shared, index: usize, mutate: impl FnOnce(&mut ProviderUsage)) {
    let mut core = shared.core.lock().await;
    if let Some(usage) = core.providers.get_mut(index) {
        mutate(usage);
    }
    let now = now_ms();
    let fetched_at_ms = now.max(core.last_fetched_at_ms.saturating_add(1));
    core.last_fetched_at_ms = fetched_at_ms;
    let snapshot = UsageSnapshot {
        fetched_at_ms,
        providers: core.providers.clone(),
    };
    if let Some(path) = &shared.cache_path {
        let _ = persist_cache(path, &snapshot).await;
    }
    shared.tx.send_replace(snapshot);
}

fn load_cache(path: &Path) -> Option<UsageSnapshot> {
    let bytes = std::fs::read(path).ok()?;
    UsageSnapshot::decode(bytes.as_slice()).ok()
}

async fn persist_cache(path: &Path, snapshot: &UsageSnapshot) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let bytes = snapshot.encode_to_vec();
    tokio::fs::write(&temp, bytes).await?;
    tokio::fs::rename(&temp, path).await?;
    Ok(())
}

fn duration_ms(duration: Duration) -> u64 {
    duration.as_millis().min(u64::MAX as u128) as u64
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

pub(crate) fn parse_rfc3339_ms(value: &str) -> u64 {
    time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
        .ok()
        .and_then(|parsed| {
            let nanos = parsed.unix_timestamp_nanos();
            if nanos <= 0 {
                None
            } else {
                Some((nanos / 1_000_000).min(u64::MAX as i128) as u64)
            }
        })
        .unwrap_or(0)
}

pub(crate) fn clamp_percent(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 100.0)
    }
}

pub(crate) fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("valid HTTP client configuration")
}

pub(crate) fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    let raw = headers.get(reqwest::header::RETRY_AFTER)?.to_str().ok()?;
    let seconds = raw.trim().parse::<u64>().ok()?;
    Some(Duration::from_secs(seconds.min(300)))
}
