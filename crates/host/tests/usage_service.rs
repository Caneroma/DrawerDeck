use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use deck_host::usage::{
    AntigravityAdapter, ClaudeAdapter, ClaudeConfig, MockUsageAdapter, OpenCodeAdapter,
    ProviderReading, UsageAdapter, UsageConfig, UsageError, UsageFetchError, UsageService,
    UsageSettings,
};
use deck_protocol::{
    ProviderUsage, UsageGroup, UsageSnapshot, UsageState, UsageWindow, WindowKind, WindowStatus,
};
use prost::Message;
use tokio::sync::Semaphore;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn test_settings() -> UsageSettings {
    UsageSettings {
        manual_cooldown: Duration::from_millis(200),
        idle_retry: Duration::from_secs(600),
        max_backoff: Duration::from_secs(2),
        jitter: no_jitter,
    }
}

fn no_jitter() -> f64 {
    0.0
}

fn full_jitter() -> f64 {
    1.0
}

fn sample_groups(used: f64) -> Vec<UsageGroup> {
    vec![UsageGroup {
        id: "g".into(),
        label: "Group".into(),
        windows: vec![UsageWindow {
            id: "five_hour".into(),
            label: "5-hour".into(),
            kind: WindowKind::FiveHour as i32,
            used_percent: used,
            resets_at_ms: 1_800_000_000_000,
            status: WindowStatus::Ok as i32,
        }],
    }]
}

struct TestAdapter {
    id: &'static str,
    name: &'static str,
    poll: Duration,
    plan: String,
    groups: Vec<UsageGroup>,
    fetches: Arc<AtomicUsize>,
    fail: Arc<Mutex<Option<UsageFetchError>>>,
    gate: Option<Arc<Semaphore>>,
    fetch_delay: Duration,
    active: Arc<AtomicUsize>,
    max_active: Arc<AtomicUsize>,
}

fn test_adapter(
    id: &'static str,
    name: &'static str,
    groups: Vec<UsageGroup>,
    poll: Duration,
) -> TestAdapter {
    TestAdapter {
        id,
        name,
        poll,
        plan: format!("{name} plan"),
        groups,
        fetches: Arc::new(AtomicUsize::new(0)),
        fail: Arc::new(Mutex::new(None)),
        gate: None,
        fetch_delay: Duration::ZERO,
        active: Arc::new(AtomicUsize::new(0)),
        max_active: Arc::new(AtomicUsize::new(0)),
    }
}

#[async_trait]
impl UsageAdapter for TestAdapter {
    fn provider_id(&self) -> &'static str {
        self.id
    }

    fn display_name(&self) -> &'static str {
        self.name
    }

    fn poll_interval(&self) -> Duration {
        self.poll
    }

    async fn fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        let active = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_active.fetch_max(active, Ordering::SeqCst);
        let result = if let Some(gate) = &self.gate {
            let permit = gate.clone().acquire_owned().await.unwrap();
            let value = self.complete_fetch();
            drop(permit);
            value
        } else {
            if !self.fetch_delay.is_zero() {
                tokio::time::sleep(self.fetch_delay).await;
            }
            self.complete_fetch()
        };
        self.active.fetch_sub(1, Ordering::SeqCst);
        result
    }
}

impl TestAdapter {
    fn complete_fetch(&self) -> Result<ProviderReading, UsageFetchError> {
        if let Some(err) = self.fail.lock().unwrap().clone() {
            return Err(err);
        }
        Ok(ProviderReading {
            plan: self.plan.clone(),
            groups: self.groups.clone(),
        })
    }
}

fn provider<'a>(snapshot: &'a UsageSnapshot, id: &str) -> &'a ProviderUsage {
    snapshot
        .providers
        .iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("missing provider {id}"))
}

async fn wait_for<F>(service: &UsageService, mut predicate: F) -> UsageSnapshot
where
    F: FnMut(&UsageSnapshot) -> bool,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        let snapshot = service.snapshot();
        if predicate(&snapshot) {
            return snapshot;
        }
        if tokio::time::Instant::now() >= deadline {
            panic!("timed out waiting for snapshot condition; last: {snapshot:?}");
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

/// Let spawned provider tasks run. A 1 ms sleep only lets the paused clock move
/// to the nearest timer, which is this one, so long poll timers stay pending.
async fn settle() {
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

fn cached_usage(
    id: &str,
    state: UsageState,
    message: &str,
    groups: Vec<UsageGroup>,
    updated_at_ms: u64,
    next_refresh_at_ms: u64,
) -> ProviderUsage {
    ProviderUsage {
        id: id.to_string(),
        display_name: id.to_string(),
        state: state as i32,
        message: message.to_string(),
        groups,
        updated_at_ms,
        next_refresh_at_ms,
        plan: "Cached Plan".into(),
    }
}

fn write_cache(path: &std::path::Path, providers: Vec<ProviderUsage>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let snapshot = UsageSnapshot {
        fetched_at_ms: now_ms(),
        providers,
    };
    std::fs::write(path, snapshot.encode_to_vec()).unwrap();
}

/// Move every cached provider's timestamps `secs` into the past.
fn age_cache(path: &std::path::Path, secs: u64) {
    let bytes = std::fs::read(path).expect("read cache");
    let mut snapshot = UsageSnapshot::decode(bytes.as_slice()).expect("decode cache");
    let past = now_ms().saturating_sub(secs * 1000);
    for usage in &mut snapshot.providers {
        usage.updated_at_ms = past;
        usage.next_refresh_at_ms = past;
    }
    std::fs::write(path, snapshot.encode_to_vec()).expect("write cache");
}

fn remaining_ms(usage: &ProviderUsage) -> i64 {
    usage.next_refresh_at_ms as i64 - now_ms() as i64
}

#[test]
fn config_defaults_and_adapter_build_order() {
    let config = UsageConfig::default();
    assert!(config.claude.enabled);
    assert_eq!(config.claude.poll_secs, 300);
    assert_eq!(config.claude.credentials_path, None);
    assert_eq!(config.claude.api_url, None);
    assert!(config.opencode.enabled);
    assert_eq!(config.opencode.poll_secs, 120);
    assert_eq!(config.opencode.api_key_env, "OPENCODE_API_KEY");
    assert_eq!(config.opencode.usage_url, None);
    assert!(config.antigravity.enabled);
    assert_eq!(config.antigravity.poll_secs, 180);
    assert_eq!(config.antigravity.command, "agy");

    let adapters = config.build_adapters();
    let ids: Vec<&str> = adapters.iter().map(|a| a.provider_id()).collect();
    assert_eq!(ids, vec!["claude", "opencode", "codex", "antigravity"]);
    let names: Vec<&str> = adapters.iter().map(|a| a.display_name()).collect();
    assert_eq!(names, vec!["Claude", "OpenCode Go", "Codex", "Antigravity"]);
    let polls: Vec<Duration> = adapters.iter().map(|a| a.poll_interval()).collect();
    assert_eq!(
        polls,
        vec![
            Duration::from_secs(300),
            Duration::from_secs(120),
            Duration::from_secs(300),
            Duration::from_secs(180)
        ]
    );

    let disabled = UsageConfig {
        claude: ClaudeConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let ids: Vec<&str> = disabled
        .build_adapters()
        .iter()
        .map(|a| a.provider_id())
        .collect();
    assert_eq!(ids, vec!["opencode", "codex", "antigravity"]);

    let partial: UsageConfig = serde_json::from_str(r#"{"claude":{"poll_secs":5}}"#).unwrap();
    assert!(partial.claude.enabled);
    assert_eq!(partial.claude.poll_secs, 5);
    assert_eq!(partial.opencode.poll_secs, 120);
    assert_eq!(partial.antigravity.command, "agy");

    let dev = UsageConfig::dev_adapters();
    let ids: Vec<&str> = dev.iter().map(|a| a.provider_id()).collect();
    assert_eq!(ids, vec!["claude", "opencode", "codex", "antigravity"]);
    let names: Vec<&str> = dev.iter().map(|a| a.display_name()).collect();
    assert_eq!(names, vec!["Claude", "OpenCode Go", "Codex", "Antigravity"]);

    let defaults = UsageSettings::default();
    assert_eq!(defaults.manual_cooldown, Duration::from_secs(60));
    assert_eq!(defaults.idle_retry, Duration::from_secs(600));
    assert_eq!(defaults.max_backoff, Duration::from_secs(1800));

    let _type_checks = (
        std::any::type_name::<ClaudeAdapter>(),
        std::any::type_name::<OpenCodeAdapter>(),
        std::any::type_name::<AntigravityAdapter>(),
        std::any::type_name::<MockUsageAdapter>(),
    );
}

#[tokio::test]
async fn start_collects_updates_and_snapshot_lists_all_providers_ok() {
    let adapters: Vec<Box<dyn UsageAdapter>> = vec![
        Box::new(test_adapter(
            "claude",
            "Claude",
            sample_groups(11.0),
            Duration::from_millis(20),
        )),
        Box::new(test_adapter(
            "opencode",
            "OpenCode Go",
            sample_groups(22.0),
            Duration::from_millis(25),
        )),
        Box::new(test_adapter(
            "antigravity",
            "Antigravity",
            sample_groups(33.0),
            Duration::from_millis(30),
        )),
    ];
    let service = UsageService::start(adapters, None, test_settings()).await;
    let _watcher = service.watcher_guard();
    let mut rx = service.subscribe();
    let initial = service.snapshot();
    assert_eq!(
        initial
            .providers
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        vec!["claude", "opencode", "antigravity"]
    );

    let snapshot = wait_for(&service, |s| {
        s.providers.iter().all(|p| p.state == UsageState::Ok as i32)
    })
    .await;
    assert!(snapshot.fetched_at_ms > 0);
    for (p, (name, used)) in snapshot.providers.iter().zip([
        ("Claude", 11.0),
        ("OpenCode Go", 22.0),
        ("Antigravity", 33.0),
    ]) {
        assert_eq!(p.display_name, name);
        assert_eq!(p.state, UsageState::Ok as i32);
        assert_eq!(p.message, "");
        assert_eq!(p.plan, format!("{name} plan"));
        assert_eq!(p.groups, sample_groups(used));
        assert!(p.updated_at_ms > 0);
        assert!(p.next_refresh_at_ms > p.updated_at_ms);
    }

    let mut previous = rx.borrow_and_update().fetched_at_ms;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    for _ in 0..4 {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        tokio::time::timeout(remaining, rx.changed())
            .await
            .expect("timed out waiting for watch update")
            .unwrap();
        let current = rx.borrow().clone();
        assert!(
            current.fetched_at_ms > previous,
            "watch snapshot {} did not advance past {previous}",
            current.fetched_at_ms
        );
        previous = current.fetched_at_ms;
    }
}

#[tokio::test]
async fn cache_written_and_reload_keeps_fresh_data_and_refreshes_stale_data() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("data/usage.pb");

    let mut first = test_adapter(
        "claude",
        "Claude",
        sample_groups(10.0),
        Duration::from_secs(60),
    );
    first.plan = "Cached Plan".into();
    let service = UsageService::start(
        vec![Box::new(first)],
        Some(cache_path.clone()),
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;

    let cached = loop {
        if let Ok(bytes) = std::fs::read(&cache_path)
            && let Ok(snapshot) = UsageSnapshot::decode(bytes.as_slice())
            && provider(&snapshot, "claude").state == UsageState::Ok as i32
        {
            break snapshot;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    };
    assert_eq!(cached.providers.len(), 1);
    let cached_provider = provider(&cached, "claude");
    assert_eq!(cached_provider.groups, sample_groups(10.0));
    assert_eq!(cached_provider.plan, "Cached Plan");
    let cached_updated_at = cached_provider.updated_at_ms;
    drop(service);
    tokio::time::sleep(Duration::from_millis(10)).await;

    // A reading younger than the poll interval is shown as current and is not refetched.
    let mut fresh = test_adapter(
        "claude",
        "Claude",
        sample_groups(44.0),
        Duration::from_secs(60),
    );
    fresh.plan = "Fresh Plan".into();
    let fresh_fetches = fresh.fetches.clone();
    let service = UsageService::start(
        vec![Box::new(fresh)],
        Some(cache_path.clone()),
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    let initial = service.snapshot();
    let p = provider(&initial, "claude");
    assert_eq!(p.state, UsageState::Ok as i32);
    assert_eq!(p.message, "");
    assert_eq!(p.groups, sample_groups(10.0));
    assert_eq!(p.plan, "Cached Plan");
    assert_eq!(p.updated_at_ms, cached_updated_at);
    assert!(p.next_refresh_at_ms > now_ms());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(fresh_fetches.load(Ordering::SeqCst), 0);
    drop(service);
    tokio::time::sleep(Duration::from_millis(10)).await;

    // An older reading is shown as stale and refreshed once a watcher is present.
    age_cache(&cache_path, 3600);
    let gate = Arc::new(Semaphore::new(0));
    let mut stale = test_adapter(
        "claude",
        "Claude",
        sample_groups(44.0),
        Duration::from_secs(60),
    );
    stale.plan = "Fresh Plan".into();
    stale.gate = Some(gate.clone());
    let service = UsageService::start(
        vec![Box::new(stale)],
        Some(cache_path.clone()),
        test_settings(),
    )
    .await;
    let initial = service.snapshot();
    let p = provider(&initial, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Cached data; refreshing");
    assert_eq!(p.groups, sample_groups(10.0));
    assert_eq!(p.plan, "Cached Plan");
    assert!(p.updated_at_ms > 0 && p.updated_at_ms < cached_updated_at);
    let aged_updated_at = p.updated_at_ms;
    assert!(p.next_refresh_at_ms > 0);

    let _watcher = service.watcher_guard();
    gate.add_permits(1);
    let reloaded = wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;
    let p = provider(&reloaded, "claude");
    assert_eq!(p.state, UsageState::Ok as i32);
    assert_eq!(p.message, "");
    assert_eq!(p.groups, sample_groups(44.0));
    assert_eq!(p.plan, "Fresh Plan");
    assert!(p.updated_at_ms > aged_updated_at);
    assert!(p.next_refresh_at_ms > p.updated_at_ms);
}

#[tokio::test]
async fn cached_windows_survive_auth_failure_as_stale() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let first = test_adapter(
        "claude",
        "Claude",
        sample_groups(17.0),
        Duration::from_secs(60),
    );
    let service = UsageService::start(
        vec![Box::new(first)],
        Some(cache_path.clone()),
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;
    drop(service);
    tokio::time::sleep(Duration::from_millis(10)).await;
    age_cache(&cache_path, 3600);

    let failing = test_adapter(
        "claude",
        "Claude",
        sample_groups(17.0),
        Duration::from_secs(60),
    );
    *failing.fail.lock().unwrap() =
        Some(UsageFetchError::AuthRequired("Claude login expired".into()));
    let service =
        UsageService::start(vec![Box::new(failing)], Some(cache_path), test_settings()).await;
    let _watcher = service.watcher_guard();
    let snapshot = wait_for(&service, |s| {
        provider(s, "claude").message == "Claude login expired"
    })
    .await;
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Claude login expired");
    assert_eq!(p.groups, sample_groups(17.0));
    assert!(p.updated_at_ms > 0);
}

#[tokio::test]
async fn manual_refresh_triggers_immediate_fetch_and_enforces_cooldown() {
    let claude = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    let opencode = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(2.0),
        Duration::from_secs(30),
    );
    let claude_fetches = claude.fetches.clone();
    let opencode_fetches = opencode.fetches.clone();
    let service = UsageService::start(
        vec![Box::new(claude), Box::new(opencode)],
        None,
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    let initial = wait_for(&service, |s| {
        s.providers.iter().all(|p| p.state == UsageState::Ok as i32)
    })
    .await;
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 1);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 1);

    service.refresh(Some("claude")).await.unwrap();
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 2);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 1);
    let after = service.snapshot();
    assert!(after.fetched_at_ms > initial.fetched_at_ms);

    match service.refresh(Some("claude")).await.unwrap_err() {
        UsageError::RateLimited { retry_after_secs } => assert!(retry_after_secs >= 1),
        other => panic!("expected RateLimited, got {other:?}"),
    }
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 2);

    match service.refresh(Some("missing")).await.unwrap_err() {
        UsageError::ProviderNotFound(id) => assert_eq!(id, "missing"),
        other => panic!("expected ProviderNotFound, got {other:?}"),
    }

    tokio::time::sleep(Duration::from_millis(220)).await;
    service.refresh(Some("claude")).await.unwrap();
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 3);

    tokio::time::sleep(Duration::from_millis(220)).await;
    service.refresh(None).await.unwrap();
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 4);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 2);
    match service.refresh(None).await.unwrap_err() {
        UsageError::RateLimited { retry_after_secs } => assert!(retry_after_secs >= 1),
        other => panic!("expected RateLimited for refresh all, got {other:?}"),
    }
}

#[tokio::test]
async fn refresh_all_returns_ok_despite_failures_but_explicit_reports_fetch_failed() {
    let claude = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    let opencode = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(2.0),
        Duration::from_secs(30),
    );
    *opencode.fail.lock().unwrap() =
        Some(UsageFetchError::AuthRequired("Missing OpenCode key".into()));
    let opencode_fetches = opencode.fetches.clone();
    let service = UsageService::start(
        vec![Box::new(claude), Box::new(opencode)],
        None,
        UsageSettings {
            manual_cooldown: Duration::from_millis(30),
            ..test_settings()
        },
    )
    .await;
    let _watcher = service.watcher_guard();
    wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
            && provider(s, "opencode").state == UsageState::AuthRequired as i32
    })
    .await;

    let before = service.snapshot().fetched_at_ms;
    match service.refresh(Some("opencode")).await.unwrap_err() {
        UsageError::FetchFailed(message) => assert_eq!(message, "Missing OpenCode key"),
        other => panic!("expected FetchFailed, got {other:?}"),
    }
    assert!(service.snapshot().fetched_at_ms > before);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 2);
    assert_eq!(
        provider(&service.snapshot(), "opencode").state,
        UsageState::AuthRequired as i32
    );

    tokio::time::sleep(Duration::from_millis(40)).await;
    let before_none = service.snapshot().fetched_at_ms;
    service.refresh(None).await.unwrap();
    assert!(service.snapshot().fetched_at_ms > before_none);
    // Refresh all skips a provider that is not available; only an explicit refresh fetches it.
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 2);
    assert_eq!(
        provider(&service.snapshot(), "opencode").state,
        UsageState::AuthRequired as i32
    );
}

#[tokio::test]
async fn manual_and_scheduled_fetches_never_overlap() {
    let mut adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_millis(10),
    );
    adapter.fetch_delay = Duration::from_millis(25);
    let fetches = adapter.fetches.clone();
    let max_active = adapter.max_active.clone();
    let service = UsageService::start(
        vec![Box::new(adapter)],
        None,
        UsageSettings {
            manual_cooldown: Duration::from_millis(40),
            ..test_settings()
        },
    )
    .await;
    let _watcher = service.watcher_guard();
    wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    let _ = service.refresh(Some("claude")).await;
    tokio::time::sleep(Duration::from_millis(60)).await;

    assert_eq!(max_active.load(Ordering::SeqCst), 1);
    assert!(fetches.load(Ordering::SeqCst) >= 3);
}

#[tokio::test]
async fn failing_adapter_preserves_windows_as_stale_and_uses_error_without_cache() {
    let mut claude = test_adapter(
        "claude",
        "Claude",
        sample_groups(21.0),
        Duration::from_secs(30),
    );
    claude.plan = "Claude Pro".into();
    let claude_fail = claude.fail.clone();
    let opencode = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    *opencode.fail.lock().unwrap() = Some(UsageFetchError::Transient("Boom".into()));
    let antigravity = test_adapter(
        "antigravity",
        "Antigravity",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    *antigravity.fail.lock().unwrap() = Some(UsageFetchError::AuthRequired("Sign in again".into()));
    let unavailable = test_adapter(
        "other",
        "Other",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    *unavailable.fail.lock().unwrap() = Some(UsageFetchError::Unavailable("Missing tool".into()));

    let service = UsageService::start(
        vec![
            Box::new(claude),
            Box::new(opencode),
            Box::new(antigravity),
            Box::new(unavailable),
        ],
        None,
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    let snapshot = wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
            && provider(s, "opencode").state == UsageState::Error as i32
            && provider(s, "antigravity").state == UsageState::AuthRequired as i32
            && provider(s, "other").state == UsageState::Unavailable as i32
    })
    .await;
    let claude_before = provider(&snapshot, "claude").clone();
    assert_eq!(claude_before.groups, sample_groups(21.0));
    assert_eq!(claude_before.plan, "Claude Pro");
    assert!(claude_before.updated_at_ms > 0);

    let opencode = provider(&snapshot, "opencode");
    assert_eq!(opencode.state, UsageState::Error as i32);
    assert_eq!(opencode.message, "Boom");
    assert!(opencode.groups.is_empty());

    let antigravity = provider(&snapshot, "antigravity");
    assert_eq!(antigravity.state, UsageState::AuthRequired as i32);
    assert_eq!(antigravity.message, "Sign in again");

    let other = provider(&snapshot, "other");
    assert_eq!(other.state, UsageState::Unavailable as i32);
    assert_eq!(other.message, "Missing tool");

    *claude_fail.lock().unwrap() = Some(UsageFetchError::Transient("Temporary outage".into()));
    let before_fetch = service.snapshot().fetched_at_ms;
    match service.refresh(Some("claude")).await.unwrap_err() {
        UsageError::FetchFailed(message) => assert_eq!(message, "Temporary outage"),
        other => panic!("expected FetchFailed, got {other:?}"),
    }
    let snapshot = service.snapshot();
    assert!(snapshot.fetched_at_ms > before_fetch);
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Temporary outage");
    assert_eq!(p.groups, claude_before.groups);
    assert_eq!(p.plan, claude_before.plan);
    assert_eq!(p.updated_at_ms, claude_before.updated_at_ms);
    assert!(p.next_refresh_at_ms > p.updated_at_ms);
}

#[tokio::test]
async fn watch_receiver_sees_monotonically_newer_fetched_at_ms() {
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(5.0),
        Duration::from_millis(10),
    );
    let service = UsageService::start(vec![Box::new(adapter)], None, test_settings()).await;
    let _watcher = service.watcher_guard();
    let mut rx = service.subscribe();
    let mut last = rx.borrow().fetched_at_ms;
    assert!(last > 0);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    for _ in 0..5 {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        tokio::time::timeout(remaining, rx.changed())
            .await
            .expect("timed out waiting for watch update")
            .unwrap();
        let snapshot = rx.borrow().clone();
        assert!(
            snapshot.fetched_at_ms > last,
            "fetched_at_ms {} is not newer than {last}",
            snapshot.fetched_at_ms
        );
        last = snapshot.fetched_at_ms;
    }
    let fresh = service.subscribe();
    assert!(fresh.borrow().fetched_at_ms >= last);
}

#[tokio::test]
async fn initial_snapshot_is_published_before_first_fetch_completes() {
    let gate = Arc::new(Semaphore::new(0));
    let mut adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(30),
    );
    adapter.gate = Some(gate.clone());
    let service = UsageService::start(vec![Box::new(adapter)], None, test_settings()).await;
    let _watcher = service.watcher_guard();
    let snapshot = service.snapshot();
    assert_eq!(snapshot.providers.len(), 1);
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Waiting for first refresh");
    assert!(p.groups.is_empty());
    assert!(p.next_refresh_at_ms > 0);
    assert!(snapshot.fetched_at_ms > 0);

    gate.add_permits(1);
    let ok = wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;
    assert_eq!(provider(&ok, "claude").groups, sample_groups(1.0));
}

#[tokio::test]
async fn transient_failures_back_off_exponentially_and_cap() {
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_millis(50),
    );
    let fail = adapter.fail.clone();
    *fail.lock().unwrap() = Some(UsageFetchError::Transient("flaky".into()));
    // No watcher: every attempt here is a manual refresh, so each one waits out the backoff first.
    let service = UsageService::start(
        vec![Box::new(adapter)],
        None,
        UsageSettings {
            manual_cooldown: Duration::from_millis(1),
            max_backoff: Duration::from_millis(250),
            ..test_settings()
        },
    )
    .await;
    assert!(matches!(
        service.refresh(Some("claude")).await.unwrap_err(),
        UsageError::FetchFailed(_)
    ));
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Error as i32);
    assert_eq!(p.message, "flaky");
    let first_delay = p.next_refresh_at_ms.saturating_sub(now_ms());
    assert!(first_delay <= 120, "first delay {first_delay}");

    wait_past_backoff(&service, "claude").await;
    assert!(matches!(
        service.refresh(Some("claude")).await.unwrap_err(),
        UsageError::FetchFailed(_)
    ));
    let second_delay = provider(&service.snapshot(), "claude")
        .next_refresh_at_ms
        .saturating_sub(now_ms());
    assert!(
        (150..=220).contains(&second_delay),
        "second delay {second_delay}"
    );

    wait_past_backoff(&service, "claude").await;
    assert!(matches!(
        service.refresh(Some("claude")).await.unwrap_err(),
        UsageError::FetchFailed(_)
    ));
    let third_delay = provider(&service.snapshot(), "claude")
        .next_refresh_at_ms
        .saturating_sub(now_ms());
    assert!(
        (200..=270).contains(&third_delay),
        "third delay {third_delay}"
    );

    *fail.lock().unwrap() = None;
    wait_past_backoff(&service, "claude").await;
    service.refresh(Some("claude")).await.unwrap();
    let reset_delay = provider(&service.snapshot(), "claude")
        .next_refresh_at_ms
        .saturating_sub(now_ms());
    assert!(reset_delay <= 60, "reset delay {reset_delay}");
    assert_eq!(
        provider(&service.snapshot(), "claude").state,
        UsageState::Ok as i32
    );
}

/// Sleep (real time) until the provider's backoff has ended.
async fn wait_past_backoff(service: &UsageService, id: &str) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        let next = provider(&service.snapshot(), id).next_refresh_at_ms;
        if next <= now_ms() {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "backoff never ended"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn rate_limited_failure_respects_retry_after_and_backoff() {
    let limited = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_millis(20),
    );
    *limited.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: Some(Duration::from_secs(1)),
    });
    let limited_no_retry = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(1.0),
        Duration::from_millis(20),
    );
    *limited_no_retry.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: None,
    });
    let service = UsageService::start(
        vec![Box::new(limited), Box::new(limited_no_retry)],
        None,
        UsageSettings {
            manual_cooldown: Duration::from_millis(1),
            ..test_settings()
        },
    )
    .await;
    let _watcher = service.watcher_guard();
    let snapshot = wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Error as i32
            && provider(s, "opencode").state == UsageState::Error as i32
    })
    .await;
    let claude = provider(&snapshot, "claude");
    assert_eq!(claude.state, UsageState::Error as i32);
    assert_eq!(claude.message, "Slow down");
    assert!(claude.groups.is_empty());
    let delay = claude.next_refresh_at_ms.saturating_sub(now_ms());
    assert!((800..=1100).contains(&delay), "retry-after delay {delay}");

    let opencode = provider(&snapshot, "opencode");
    let delay = opencode.next_refresh_at_ms.saturating_sub(now_ms());
    assert!((20..=100).contains(&delay), "backoff delay {delay}");
}

#[tokio::test(start_paused = true)]
async fn no_fetch_without_a_watcher_but_manual_refresh_still_works() {
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(10),
    );
    let fetches = adapter.fetches.clone();
    let service = UsageService::start(vec![Box::new(adapter)], None, test_settings()).await;
    tokio::time::advance(Duration::from_secs(600)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    assert_eq!(service.watcher_count(), 0);
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Waiting for first refresh");

    service.refresh(Some("claude")).await.unwrap();
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    assert_eq!(
        provider(&service.snapshot(), "claude").state,
        UsageState::Ok as i32
    );
}

#[tokio::test(start_paused = true)]
async fn watcher_triggers_one_fetch_when_cache_is_stale() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let past = now_ms() - 3_600_000;
    write_cache(
        &cache_path,
        vec![cached_usage(
            "claude",
            UsageState::Ok,
            "",
            sample_groups(5.0),
            past,
            past + 300_000,
        )],
    );
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(9.0),
        Duration::from_secs(300),
    );
    let fetches = adapter.fetches.clone();
    let service =
        UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings()).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    assert_eq!(
        provider(&service.snapshot(), "claude").groups,
        sample_groups(5.0)
    );

    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Ok as i32);
    assert_eq!(p.groups, sample_groups(9.0));

    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn fresh_cache_is_not_refetched_when_watched_until_the_poll_interval_passes() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let updated = now_ms() - 10_000;
    write_cache(
        &cache_path,
        vec![cached_usage(
            "claude",
            UsageState::Ok,
            "",
            sample_groups(5.0),
            updated,
            updated + 300_000,
        )],
    );
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(9.0),
        Duration::from_secs(300),
    );
    let fetches = adapter.fetches.clone();
    let service =
        UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings()).await;
    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    assert_eq!(
        provider(&service.snapshot(), "claude").state,
        UsageState::Ok as i32
    );

    tokio::time::advance(Duration::from_secs(280)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);

    tokio::time::advance(Duration::from_secs(20)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn watcher_count_follows_guards_exactly() {
    let service = UsageService::start(Vec::new(), None, test_settings()).await;
    assert_eq!(service.watcher_count(), 0);
    let first = service.watcher_guard();
    assert_eq!(service.watcher_count(), 1);
    let second = service.watcher_guard();
    assert_eq!(service.watcher_count(), 2);
    drop(first);
    assert_eq!(service.watcher_count(), 1);
    drop(second);
    assert_eq!(service.watcher_count(), 0);
}

#[tokio::test(start_paused = true)]
async fn startup_honours_cached_rate_limit_penalty() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let now = now_ms();
    write_cache(
        &cache_path,
        vec![cached_usage(
            "claude",
            UsageState::Stale,
            "Claude usage is rate limited. Try again later.",
            sample_groups(5.0),
            now - 600_000,
            now + 3_600_000,
        )],
    );
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(9.0),
        Duration::from_secs(300),
    );
    let fetches = adapter.fetches.clone();
    let service =
        UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings()).await;
    let _watcher = service.watcher_guard();
    settle().await;
    tokio::time::advance(Duration::from_secs(600)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Claude usage is rate limited. Try again later.");

    tokio::time::advance(Duration::from_secs(3100)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    assert_eq!(
        provider(&service.snapshot(), "claude").state,
        UsageState::Ok as i32
    );
}

#[tokio::test(start_paused = true)]
async fn startup_retries_cached_error_without_windows_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let now = now_ms();
    write_cache(
        &cache_path,
        vec![cached_usage(
            "antigravity",
            UsageState::Error,
            "Antigravity CLI could not read usage (exit code 2).",
            Vec::new(),
            now - 60_000,
            now + 3_600_000,
        )],
    );
    let adapter = test_adapter(
        "antigravity",
        "Antigravity",
        sample_groups(9.0),
        Duration::from_secs(300),
    );
    let fetches = adapter.fetches.clone();
    let service =
        UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings()).await;

    let snapshot = service.snapshot();
    let p = provider(&snapshot, "antigravity");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Waiting for first refresh");
    assert!(p.groups.is_empty());
    assert!(p.next_refresh_at_ms <= now_ms());

    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    assert_eq!(
        provider(&service.snapshot(), "antigravity").state,
        UsageState::Ok as i32
    );
}

#[test]
fn cached_failures_without_windows_start_as_waiting_for_first_refresh() {
    for state in [
        UsageState::Error,
        UsageState::Unavailable,
        UsageState::AuthRequired,
    ] {
        let dir = tempfile::tempdir().unwrap();
        let cache_path = dir.path().join("usage.pb");
        let now = now_ms();
        write_cache(
            &cache_path,
            vec![cached_usage(
                "claude",
                state,
                "Old message from an earlier build.",
                Vec::new(),
                0,
                now + 3_600_000,
            )],
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let adapter = test_adapter("claude", "Claude", Vec::new(), Duration::from_secs(300));
            let service =
                UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings())
                    .await;
            let snapshot = service.snapshot();
            let p = provider(&snapshot, "claude");
            assert_eq!(p.state, UsageState::Stale as i32, "cached {state:?}");
            assert_eq!(p.message, "Waiting for first refresh", "cached {state:?}");
            assert!(p.next_refresh_at_ms <= now_ms(), "cached {state:?}");
        });
    }
}

#[tokio::test(start_paused = true)]
async fn startup_keeps_cached_stale_penalty_when_windows_are_present() {
    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("usage.pb");
    let now = now_ms();
    write_cache(
        &cache_path,
        vec![cached_usage(
            "claude",
            UsageState::Stale,
            "Claude usage could not be refreshed.",
            sample_groups(5.0),
            now - 600_000,
            now + 3_600_000,
        )],
    );
    let adapter = test_adapter(
        "claude",
        "Claude",
        sample_groups(9.0),
        Duration::from_secs(300),
    );
    let fetches = adapter.fetches.clone();
    let service =
        UsageService::start(vec![Box::new(adapter)], Some(cache_path), test_settings()).await;
    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "claude");
    assert_eq!(p.state, UsageState::Stale as i32);
    assert_eq!(p.message, "Claude usage could not be refreshed.");
    assert_eq!(p.groups, sample_groups(5.0));
}

#[tokio::test(start_paused = true)]
async fn rate_limit_penalty_doubles_per_consecutive_limit_and_caps() {
    let limited = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(10),
    );
    *limited.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: None,
    });
    let fetches = limited.fetches.clone();
    let settings = UsageSettings {
        max_backoff: Duration::from_secs(300),
        ..test_settings()
    };
    let service = UsageService::start(vec![Box::new(limited)], None, settings).await;
    let _watcher = service.watcher_guard();
    settle().await;

    // Twice the 10 s poll interval, doubled per consecutive limit, capped at 300 s.
    let expected_secs: [i64; 5] = [20, 40, 80, 160, 300];
    for (step, secs) in expected_secs.iter().enumerate() {
        let remaining = remaining_ms(&provider(&service.snapshot(), "claude").clone());
        assert!(
            (remaining - secs * 1000).abs() <= 500,
            "step {step}: remaining {remaining}ms, expected about {}s",
            secs
        );
        tokio::time::advance(Duration::from_secs(*secs as u64) - Duration::from_millis(1000)).await;
        settle().await;
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            step + 1,
            "step {step} too early"
        );
        tokio::time::advance(Duration::from_millis(1010)).await;
        settle().await;
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            step + 2,
            "step {step} not retried"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn rate_limit_jitter_adds_at_most_ten_percent() {
    let limited = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(10),
    );
    *limited.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: Some(Duration::from_secs(60)),
    });
    let settings = UsageSettings {
        max_backoff: Duration::from_secs(1800),
        jitter: full_jitter,
        ..test_settings()
    };
    let service = UsageService::start(vec![Box::new(limited)], None, settings).await;
    let _watcher = service.watcher_guard();
    settle().await;
    // Retry-After 60 s wins over twice the poll interval; full jitter adds 10 percent.
    let remaining = remaining_ms(&provider(&service.snapshot(), "claude").clone());
    assert!(
        (66_000 - 500..=66_000 + 500).contains(&remaining),
        "remaining {remaining}ms"
    );
}

#[tokio::test(start_paused = true)]
async fn manual_refresh_during_backoff_answers_rate_limited_without_calling_the_endpoint() {
    let limited = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(10),
    );
    *limited.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: Some(Duration::from_secs(120)),
    });
    let fetches = limited.fetches.clone();
    let settings = UsageSettings {
        max_backoff: Duration::from_secs(1800),
        ..test_settings()
    };
    let service = UsageService::start(vec![Box::new(limited)], None, settings).await;
    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);

    tokio::time::advance(Duration::from_secs(1)).await;
    settle().await;
    match service.refresh(Some("claude")).await.unwrap_err() {
        UsageError::RateLimited { retry_after_secs } => {
            assert!(
                (118..=120).contains(&retry_after_secs),
                "retry after {retry_after_secs}s"
            );
        }
        other => panic!("expected RateLimited, got {other:?}"),
    }
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn not_available_provider_waits_for_idle_retry_and_watchers_do_not_wake_it() {
    let missing = test_adapter(
        "antigravity",
        "Antigravity",
        sample_groups(1.0),
        Duration::from_secs(60),
    );
    *missing.fail.lock().unwrap() = Some(UsageFetchError::Unavailable(
        "Antigravity CLI (agy) not found.".into(),
    ));
    let fetches = missing.fetches.clone();
    let service = UsageService::start(vec![Box::new(missing)], None, test_settings()).await;
    let first = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    let snapshot = service.snapshot();
    let p = provider(&snapshot, "antigravity");
    assert_eq!(p.state, UsageState::Unavailable as i32);
    let remaining = remaining_ms(p);
    assert!(
        (600_000 - 500..=600_000 + 500).contains(&remaining),
        "remaining {remaining}ms"
    );

    let second = service.watcher_guard();
    settle().await;
    drop(first);
    settle().await;
    drop(second);
    let _third = service.watcher_guard();
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);

    tokio::time::advance(Duration::from_secs(599)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 1);
    tokio::time::advance(Duration::from_secs(2)).await;
    settle().await;
    assert_eq!(fetches.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn refresh_all_skips_providers_in_backoff_or_not_available() {
    let claude = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(300),
    );
    let claude_fetches = claude.fetches.clone();
    let opencode = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(2.0),
        Duration::from_secs(300),
    );
    *opencode.fail.lock().unwrap() = Some(UsageFetchError::AuthRequired("Missing key".into()));
    let opencode_fetches = opencode.fetches.clone();
    let antigravity = test_adapter(
        "antigravity",
        "Antigravity",
        sample_groups(3.0),
        Duration::from_secs(300),
    );
    *antigravity.fail.lock().unwrap() = Some(UsageFetchError::RateLimited {
        message: "Slow down".into(),
        retry_after: Some(Duration::from_secs(600)),
    });
    let antigravity_fetches = antigravity.fetches.clone();
    let service = UsageService::start(
        vec![Box::new(claude), Box::new(opencode), Box::new(antigravity)],
        None,
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    settle().await;
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 1);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 1);
    assert_eq!(antigravity_fetches.load(Ordering::SeqCst), 1);

    tokio::time::advance(Duration::from_millis(250)).await;
    settle().await;
    service.refresh(None).await.unwrap();
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 2);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 1);
    assert_eq!(antigravity_fetches.load(Ordering::SeqCst), 1);

    // Claude is cooling down and the others are skipped: not every provider is cooling down, so Ok.
    service.refresh(None).await.unwrap();
    assert_eq!(claude_fetches.load(Ordering::SeqCst), 2);
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 1);
    assert_eq!(antigravity_fetches.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn refresh_all_reports_rate_limited_only_when_every_provider_is_cooling_down() {
    let first = test_adapter(
        "claude",
        "Claude",
        sample_groups(1.0),
        Duration::from_secs(300),
    );
    let second = test_adapter(
        "opencode",
        "OpenCode Go",
        sample_groups(2.0),
        Duration::from_secs(300),
    );
    let service = UsageService::start(
        vec![Box::new(first), Box::new(second)],
        None,
        test_settings(),
    )
    .await;
    let _watcher = service.watcher_guard();
    settle().await;

    tokio::time::advance(Duration::from_millis(250)).await;
    settle().await;
    service.refresh(None).await.unwrap();
    match service.refresh(None).await.unwrap_err() {
        UsageError::RateLimited { retry_after_secs } => assert!(retry_after_secs >= 1),
        other => panic!("expected RateLimited, got {other:?}"),
    }
    tokio::time::advance(Duration::from_millis(250)).await;
    settle().await;
    service.refresh(None).await.unwrap();
}

#[test]
fn usage_config_clamps_raise_timing_values_to_their_minimums() {
    let config: UsageConfig = serde_json::from_str(
        r#"{"claude":{"poll_secs":5},"opencode":{"poll_secs":0},"antigravity":{"poll_secs":30},
            "manual_cooldown_secs":1,"idle_retry_secs":10,"max_backoff_secs":10}"#,
    )
    .unwrap();
    let polls: Vec<Duration> = config
        .build_adapters()
        .iter()
        .map(|adapter| adapter.poll_interval())
        .collect();
    assert_eq!(
        polls,
        vec![
            Duration::from_secs(120),
            Duration::from_secs(30),
            Duration::from_secs(300),
            Duration::from_secs(60)
        ]
    );
    let settings = config.settings();
    assert_eq!(settings.manual_cooldown, Duration::from_secs(30));
    assert_eq!(settings.idle_retry, Duration::from_secs(120));
    assert_eq!(settings.max_backoff, Duration::from_secs(300));

    let raised: UsageConfig = serde_json::from_str(
        r#"{"claude":{"poll_secs":900},"manual_cooldown_secs":90,"idle_retry_secs":900,"max_backoff_secs":3600}"#,
    )
    .unwrap();
    assert_eq!(
        raised.build_adapters()[0].poll_interval(),
        Duration::from_secs(900)
    );
    let settings = raised.settings();
    assert_eq!(settings.manual_cooldown, Duration::from_secs(90));
    assert_eq!(settings.idle_retry, Duration::from_secs(900));
    assert_eq!(settings.max_backoff, Duration::from_secs(3600));

    let defaults = UsageConfig::default().settings();
    assert_eq!(defaults.manual_cooldown, Duration::from_secs(60));
    assert_eq!(defaults.idle_retry, Duration::from_secs(600));
    assert_eq!(defaults.max_backoff, Duration::from_secs(1800));
}
