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
        manual_min_interval: Duration::from_millis(200),
        max_backoff: Duration::from_secs(2),
    }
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

#[test]
fn config_defaults_and_adapter_build_order() {
    let config = UsageConfig::default();
    assert!(config.claude.enabled);
    assert_eq!(config.claude.poll_secs, 60);
    assert_eq!(config.claude.credentials_path, None);
    assert_eq!(config.claude.api_url, None);
    assert!(config.opencode.enabled);
    assert_eq!(config.opencode.poll_secs, 30);
    assert_eq!(config.opencode.api_key_env, "OPENCODE_API_KEY");
    assert_eq!(config.opencode.usage_url, None);
    assert!(config.antigravity.enabled);
    assert_eq!(config.antigravity.poll_secs, 60);
    assert_eq!(config.antigravity.command, "agy");

    let adapters = config.build_adapters();
    let ids: Vec<&str> = adapters.iter().map(|a| a.provider_id()).collect();
    assert_eq!(ids, vec!["claude", "opencode", "antigravity"]);
    let names: Vec<&str> = adapters.iter().map(|a| a.display_name()).collect();
    assert_eq!(names, vec!["Claude", "OpenCode Go", "Antigravity"]);
    let polls: Vec<Duration> = adapters.iter().map(|a| a.poll_interval()).collect();
    assert_eq!(
        polls,
        vec![
            Duration::from_secs(60),
            Duration::from_secs(30),
            Duration::from_secs(60)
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
    assert_eq!(ids, vec!["opencode", "antigravity"]);

    let partial: UsageConfig = serde_json::from_str(r#"{"claude":{"poll_secs":5}}"#).unwrap();
    assert!(partial.claude.enabled);
    assert_eq!(partial.claude.poll_secs, 5);
    assert_eq!(partial.opencode.poll_secs, 30);
    assert_eq!(partial.antigravity.command, "agy");

    let dev = UsageConfig::dev_adapters();
    let ids: Vec<&str> = dev.iter().map(|a| a.provider_id()).collect();
    assert_eq!(ids, vec!["claude", "opencode", "antigravity"]);
    let names: Vec<&str> = dev.iter().map(|a| a.display_name()).collect();
    assert_eq!(names, vec!["Claude", "OpenCode Go", "Antigravity"]);

    let defaults = UsageSettings::default();
    assert_eq!(defaults.manual_min_interval, Duration::from_secs(5));
    assert_eq!(defaults.max_backoff, Duration::from_secs(300));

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
async fn cache_written_and_reload_marks_stale_then_ok() {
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

    let gate = Arc::new(Semaphore::new(0));
    let mut second = test_adapter(
        "claude",
        "Claude",
        sample_groups(44.0),
        Duration::from_secs(60),
    );
    second.plan = "Fresh Plan".into();
    second.gate = Some(gate.clone());
    let service = UsageService::start(
        vec![Box::new(second)],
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
    assert_eq!(p.updated_at_ms, cached_updated_at);
    assert!(p.next_refresh_at_ms > 0);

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
    assert!(p.updated_at_ms >= cached_updated_at);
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
    wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Ok as i32
    })
    .await;
    drop(service);
    tokio::time::sleep(Duration::from_millis(10)).await;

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
            manual_min_interval: Duration::from_millis(30),
            max_backoff: Duration::from_secs(2),
        },
    )
    .await;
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
    assert_eq!(opencode_fetches.load(Ordering::SeqCst), 3);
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
            manual_min_interval: Duration::from_millis(40),
            max_backoff: Duration::from_secs(2),
        },
    )
    .await;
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
    let service = UsageService::start(
        vec![Box::new(adapter)],
        None,
        UsageSettings {
            manual_min_interval: Duration::from_millis(1),
            max_backoff: Duration::from_millis(250),
        },
    )
    .await;
    let snapshot = wait_for(&service, |s| {
        provider(s, "claude").state == UsageState::Error as i32
    })
    .await;
    let p = provider(&snapshot, "claude");
    assert_eq!(p.message, "flaky");
    let first_delay = p.next_refresh_at_ms.saturating_sub(now_ms());
    assert!(first_delay <= 120, "first delay {first_delay}");

    tokio::time::sleep(Duration::from_millis(3)).await;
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

    tokio::time::sleep(Duration::from_millis(3)).await;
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
    tokio::time::sleep(Duration::from_millis(3)).await;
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
            manual_min_interval: Duration::from_millis(1),
            max_backoff: Duration::from_secs(2),
        },
    )
    .await;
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
