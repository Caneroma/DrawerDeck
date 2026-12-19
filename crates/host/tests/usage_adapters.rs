use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_host::usage::antigravity::AntigravityAdapter;
use deck_host::usage::claude::ClaudeAdapter;
use deck_host::usage::opencode::OpenCodeAdapter;
use deck_host::usage::{UsageAdapter, UsageFetchError};
use deck_protocol::{WindowKind, WindowStatus};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const CLAUDE_TOKEN: &str = "claude-token-SENTINEL-7f3a";
const OPENCODE_KEY: &str = "opencode-key-SENTINEL-9b2c";
const OPENCODE_STORE_KEY: &str = "opencode-store-key-SENTINEL-6e4a";
const RESPONSE_SECRET: &str = "response-secret-SENTINEL-4d1e";

// These tests write executable shell scripts and immediately spawn them. On
// Linux, a child forked by another test thread can inherit a freshly written
// script's open write FD, making the spawn transiently fail with ETXTBSY.
// Serialize all process-spawning script fixtures across tests to avoid that
// fork/exec race.
static ANTIGRAVITY_SCRIPT_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone)]
struct RecordedRequest {
    path: String,
    headers: HashMap<String, String>,
}

#[derive(Clone)]
struct MockReply {
    status: u16,
    reason: &'static str,
    headers: Vec<(String, String)>,
    body: String,
}

impl MockReply {
    fn json(status: u16, body: impl Into<String>) -> Self {
        let reason = match status {
            200 => "OK",
            302 => "Found",
            401 => "Unauthorized",
            403 => "Forbidden",
            429 => "Too Many Requests",
            _ => "Error",
        };
        Self {
            status,
            reason,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: body.into(),
        }
    }

    fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

struct TestServer {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl TestServer {
    async fn start<F>(responder: F) -> Self
    where
        F: Fn(&RecordedRequest) -> MockReply + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let requests_for_task = requests.clone();
        let responder = Arc::new(responder);
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let requests = requests_for_task.clone();
                let responder = responder.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 1024];
                    loop {
                        let Ok(n) = stream.read(&mut chunk).await else {
                            return;
                        };
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    let text = String::from_utf8_lossy(&buf);
                    let mut lines = text.split("\r\n");
                    let request_line = lines.next().unwrap_or("");
                    let path = request_line
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("")
                        .to_string();
                    let mut headers = HashMap::new();
                    for line in lines {
                        if line.is_empty() {
                            break;
                        }
                        if let Some((name, value)) = line.split_once(':') {
                            headers
                                .insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
                        }
                    }
                    let req = RecordedRequest { path, headers };
                    requests.lock().unwrap().push(req.clone());
                    let reply = responder(&req);
                    let mut out = format!(
                        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        reply.status,
                        reply.reason,
                        reply.body.len()
                    );
                    for (k, v) in &reply.headers {
                        out.push_str(&format!("{k}: {v}\r\n"));
                    }
                    out.push_str("\r\n");
                    out.push_str(&reply.body);
                    let _ = stream.write_all(out.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });
        Self { addr, requests }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
}

fn parse_ms(value: &str) -> u64 {
    let parsed = OffsetDateTime::parse(value, &Rfc3339).unwrap();
    (parsed.unix_timestamp_nanos() / 1_000_000) as u64
}

fn write_claude_creds(dir: &std::path::Path, contents: &str) -> std::path::PathBuf {
    let path = dir.join(".credentials.json");
    std::fs::write(&path, contents).unwrap();
    path
}

fn assert_no_sentinels(message: &str) {
    for sentinel in [
        CLAUDE_TOKEN,
        OPENCODE_KEY,
        OPENCODE_STORE_KEY,
        RESPONSE_SECRET,
    ] {
        assert!(
            !message.contains(sentinel),
            "error message leaked sentinel {sentinel}: {message}"
        );
    }
}

#[tokio::test]
async fn claude_maps_windows_and_reset_timestamps() {
    let dir = tempfile::tempdir().unwrap();
    let creds = write_claude_creds(
        dir.path(),
        &serde_json::json!({"claudeAiOauth": {"accessToken": CLAUDE_TOKEN}}).to_string(),
    );
    let body = serde_json::json!({
        "five_hour": {"utilization": 42.5, "resets_at": "2026-12-20T01:00:00Z"},
        "seven_day": {"utilization": 77.0, "resets_at": "2026-12-26T00:00:00Z"},
        "seven_day_sonnet": {"utilization": 12.25, "resets_at": "2026-12-26T00:00:00Z"},
        "seven_day_note": "not an object",
        "seven_day_bad": {"utilization": "nope"}
    })
    .to_string();
    let server = TestServer::start(move |_| MockReply::json(200, body.clone())).await;
    let adapter = ClaudeAdapter::new(
        creds,
        server.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    assert_eq!(adapter.provider_id(), "claude");
    assert_eq!(adapter.display_name(), "Claude");
    assert_eq!(adapter.poll_interval(), Duration::from_secs(60));

    let reading = adapter.fetch().await.unwrap();
    assert_eq!(reading.groups.len(), 1);
    let group = &reading.groups[0];
    assert_eq!(group.id, "claude");
    assert_eq!(group.label, "Claude");
    assert_eq!(group.windows.len(), 3);

    let five = &group.windows[0];
    assert_eq!(five.id, "five_hour");
    assert_eq!(five.label, "5-hour");
    assert_eq!(five.kind, WindowKind::FiveHour as i32);
    assert!((five.used_percent - 42.5).abs() < 1e-9);
    assert_eq!(five.resets_at_ms, parse_ms("2026-12-20T01:00:00Z"));
    assert_eq!(five.status, WindowStatus::Ok as i32);

    let weekly = &group.windows[1];
    assert_eq!(weekly.id, "seven_day");
    assert_eq!(weekly.label, "Weekly");
    assert_eq!(weekly.kind, WindowKind::Weekly as i32);
    assert!((weekly.used_percent - 77.0).abs() < 1e-9);
    assert_eq!(weekly.resets_at_ms, parse_ms("2026-12-26T00:00:00Z"));

    let extra = &group.windows[2];
    assert_eq!(extra.id, "seven_day_sonnet");
    assert_eq!(extra.label, "Sonnet");
    assert_eq!(extra.kind, WindowKind::Weekly as i32);
    assert!((extra.used_percent - 12.25).abs() < 1e-9);
    assert_eq!(extra.resets_at_ms, parse_ms("2026-12-26T00:00:00Z"));

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/api/oauth/usage");
    assert_eq!(
        requests[0].headers.get("authorization").map(String::as_str),
        Some(format!("Bearer {CLAUDE_TOKEN}").as_str())
    );
    assert_eq!(
        requests[0]
            .headers
            .get("anthropic-beta")
            .map(String::as_str),
        Some("oauth-2025-04-20")
    );
    assert_eq!(
        requests[0].headers.get("user-agent").map(String::as_str),
        Some("deck-host/0.1")
    );
}

#[tokio::test]
async fn claude_classifies_errors_without_leaking_secrets() {
    let dir = tempfile::tempdir().unwrap();

    let missing_path = dir.path().join("does-not-exist.json");
    let adapter = ClaudeAdapter::new(
        missing_path,
        "http://127.0.0.1:1/unused".into(),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::AuthRequired(message) => {
            assert!(message.to_lowercase().contains("claude code"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected AuthRequired for missing credentials, got {other:?}"),
    }

    let missing_key = write_claude_creds(dir.path(), r#"{"claudeAiOauth": {}}"#);
    let adapter = ClaudeAdapter::new(
        missing_key,
        "http://127.0.0.1:1/unused".into(),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::AuthRequired(message) => {
            assert!(message.to_lowercase().contains("claude code"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected AuthRequired for missing token, got {other:?}"),
    }

    let creds = write_claude_creds(
        dir.path(),
        &serde_json::json!({"claudeAiOauth": {"accessToken": CLAUDE_TOKEN}}).to_string(),
    );

    for status in [401, 403] {
        let server = TestServer::start(move |_| {
            MockReply::json(status, format!("{{\"error\":\"{RESPONSE_SECRET}\"}}"))
        })
        .await;
        let adapter = ClaudeAdapter::new(
            creds.clone(),
            server.url("/api/oauth/usage"),
            Duration::from_secs(60),
        );
        match adapter.fetch().await.unwrap_err() {
            UsageFetchError::AuthRequired(message) => {
                assert_eq!(
                    message,
                    "Claude login expired. Open Claude Code to refresh."
                );
                assert_no_sentinels(&message);
            }
            other => panic!("expected AuthRequired for {status}, got {other:?}"),
        }
    }

    let server =
        TestServer::start(|_| MockReply::json(429, RESPONSE_SECRET).header("Retry-After", "900"))
            .await;
    let adapter = ClaudeAdapter::new(
        creds.clone(),
        server.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::RateLimited {
            message,
            retry_after,
        } => {
            assert_eq!(retry_after, Some(Duration::from_secs(300)));
            assert_no_sentinels(&message);
        }
        other => panic!("expected RateLimited, got {other:?}"),
    }

    let server =
        TestServer::start(|_| MockReply::json(429, RESPONSE_SECRET).header("Retry-After", "7"))
            .await;
    let adapter = ClaudeAdapter::new(
        creds.clone(),
        server.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::RateLimited { retry_after, .. } => {
            assert_eq!(retry_after, Some(Duration::from_secs(7)));
        }
        other => panic!("expected RateLimited, got {other:?}"),
    }

    let server = TestServer::start(|_| MockReply::json(500, RESPONSE_SECRET)).await;
    let adapter = ClaudeAdapter::new(
        creds.clone(),
        server.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert!(message.contains("500"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected Transient for 500, got {other:?}"),
    }

    let server = TestServer::start(|_| MockReply::json(200, "not-json-SENTINEL")).await;
    let adapter = ClaudeAdapter::new(
        creds.clone(),
        server.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert!(message.to_lowercase().contains("claude"));
            assert_no_sentinels(&message);
            assert!(!message.contains("SENTINEL"));
        }
        other => panic!("expected Transient for malformed JSON, got {other:?}"),
    }
}

#[tokio::test]
async fn claude_does_not_follow_redirects() {
    let dir = tempfile::tempdir().unwrap();
    let creds = write_claude_creds(
        dir.path(),
        &serde_json::json!({"claudeAiOauth": {"accessToken": CLAUDE_TOKEN}}).to_string(),
    );

    let target = TestServer::start(|_| MockReply::json(200, "{}")).await;
    let target_location = target.url("/stolen");
    let redirector =
        TestServer::start(move |_| MockReply::json(302, "").header("Location", &target_location))
            .await;

    let adapter = ClaudeAdapter::new(
        creds,
        redirector.url("/api/oauth/usage"),
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert!(message.contains("302"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected Transient for redirect status, got {other:?}"),
    }

    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(redirector.requests().len(), 1);
    assert!(
        target.requests().is_empty(),
        "redirect target must not receive a request"
    );
}

#[tokio::test]
async fn opencode_maps_rolling_weekly_monthly_and_rate_limited_status() {
    let body = serde_json::json!({
        "usage": {
            "rolling": {"percent": 25.0, "resets_at": "2026-12-19T20:00:00Z", "status": "ok"},
            "weekly": {"percent": 60.0, "resets_at": "2026-12-26T00:00:00Z", "status": "rate-limited"},
            "monthly": {"percent": 5.0, "resets_at": "2027-01-01T00:00:00Z"}
        }
    })
    .to_string();
    let server = TestServer::start(move |_| MockReply::json(200, body.clone())).await;
    let adapter = OpenCodeAdapter::with_key(
        OPENCODE_KEY.into(),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    assert_eq!(adapter.provider_id(), "opencode");
    assert_eq!(adapter.display_name(), "OpenCode Go");
    assert_eq!(adapter.poll_interval(), Duration::from_secs(30));

    let reading = adapter.fetch().await.unwrap();
    assert_eq!(reading.groups.len(), 1);
    let group = &reading.groups[0];
    assert_eq!(group.id, "opencode");
    assert_eq!(group.label, "OpenCode Go");
    assert_eq!(group.windows.len(), 3);

    let rolling = &group.windows[0];
    assert_eq!(rolling.id, "rolling");
    assert_eq!(rolling.label, "5-hour");
    assert_eq!(rolling.kind, WindowKind::FiveHour as i32);
    assert!((rolling.used_percent - 25.0).abs() < 1e-9);
    assert_eq!(rolling.resets_at_ms, parse_ms("2026-12-19T20:00:00Z"));
    assert_eq!(rolling.status, WindowStatus::Ok as i32);

    let weekly = &group.windows[1];
    assert_eq!(weekly.id, "weekly");
    assert_eq!(weekly.label, "Weekly");
    assert_eq!(weekly.kind, WindowKind::Weekly as i32);
    assert!((weekly.used_percent - 60.0).abs() < 1e-9);
    assert_eq!(weekly.status, WindowStatus::LimitReached as i32);

    let monthly = &group.windows[2];
    assert_eq!(monthly.id, "monthly");
    assert_eq!(monthly.label, "Monthly");
    assert_eq!(monthly.kind, WindowKind::Monthly as i32);
    assert!((monthly.used_percent - 5.0).abs() < 1e-9);
    assert_eq!(monthly.resets_at_ms, parse_ms("2027-01-01T00:00:00Z"));
    assert_eq!(monthly.status, WindowStatus::Ok as i32);

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/inference/go/v1/usage");
    assert_eq!(
        requests[0].headers.get("authorization").map(String::as_str),
        Some(format!("Bearer {OPENCODE_KEY}").as_str())
    );
}

fn create_opencode_store_db(path: &std::path::Path, value: &str) {
    let connection = rusqlite::Connection::open(path).expect("open fixture db");
    connection
        .execute_batch(
            "CREATE TABLE credential (
                id TEXT,
                integration_id TEXT,
                label TEXT,
                value TEXT,
                connector_id TEXT,
                method_id TEXT,
                active INTEGER,
                time_created INTEGER,
                time_updated INTEGER
            );",
        )
        .expect("create credential table");
    connection
        .execute(
            "INSERT INTO credential (id, integration_id, label, value, connector_id, method_id, active, time_created, time_updated)
             VALUES ('id', 'opencode-go', 'label', ?1, NULL, 'api', 1, 1, 1)",
            [value],
        )
        .expect("insert fixture credential");
}

#[tokio::test]
async fn opencode_auto_reads_store_key_and_authorizes_usage_request() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("opencode.db");
    let stored_value = serde_json::json!({"type": "api", "key": OPENCODE_STORE_KEY}).to_string();
    create_opencode_store_db(&db_path, &stored_value);

    let body = serde_json::json!({
        "usage": {
            "rolling": {"percent": 25.0, "resets_at": "2026-12-19T20:00:00Z", "status": "ok"},
            "weekly": {"percent": 60.0, "resets_at": "2026-12-26T00:00:00Z", "status": "rate-limited"},
            "monthly": {"percent": 5.0, "resets_at": "2027-01-01T00:00:00Z"}
        }
    })
    .to_string();
    let server = TestServer::start(move |_| MockReply::json(200, body.clone())).await;
    let missing_env = "DECK_TEST_MISSING_OPENCODE_KEY_8F3B";
    let adapter = OpenCodeAdapter::from_config(
        missing_env.into(),
        Some(db_path),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );

    let reading = adapter.fetch().await.unwrap();
    assert_eq!(reading.groups.len(), 1);
    let group = &reading.groups[0];
    assert_eq!(group.id, "opencode");
    assert_eq!(group.label, "OpenCode Go");
    assert_eq!(group.windows.len(), 3);
    assert_eq!(group.windows[0].id, "rolling");
    assert_eq!(group.windows[0].kind, WindowKind::FiveHour as i32);
    assert!((group.windows[0].used_percent - 25.0).abs() < 1e-9);
    assert_eq!(group.windows[1].id, "weekly");
    assert_eq!(group.windows[1].kind, WindowKind::Weekly as i32);
    assert_eq!(group.windows[1].status, WindowStatus::LimitReached as i32);
    assert_eq!(group.windows[2].id, "monthly");
    assert_eq!(group.windows[2].kind, WindowKind::Monthly as i32);

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].path, "/inference/go/v1/usage");
    assert_eq!(
        requests[0].headers.get("authorization").map(String::as_str),
        Some(format!("Bearer {OPENCODE_STORE_KEY}").as_str())
    );
}

#[tokio::test]
async fn opencode_auto_missing_store_and_env_reports_unavailable_without_request() {
    let dir = tempfile::tempdir().unwrap();
    let missing_db = dir.path().join("does-not-exist-opencode.db");
    let server = TestServer::start(|_| MockReply::json(200, "{}")).await;
    let missing_env = "DECK_TEST_MISSING_OPENCODE_KEY_3C1D";
    let adapter = OpenCodeAdapter::from_config(
        missing_env.into(),
        Some(missing_db),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::AuthRequired(message) => {
            assert_eq!(
                message,
                format!(
                    "OpenCode Go API key is unavailable. Set {missing_env} on the host or sign in to OpenCode Go."
                )
            );
            assert!(message.contains("OpenCode Go"));
            assert!(!message.contains("does-not-exist-opencode.db"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected AuthRequired for missing key, got {other:?}"),
    }
    assert!(server.requests().is_empty());
}

#[tokio::test]
async fn opencode_classifies_errors_without_leaking_secrets() {
    let server = TestServer::start(|_| MockReply::json(200, "{}")).await;
    let missing_env = "DECK_TEST_MISSING_OPENCODE_KEY_5A7C";
    let adapter = OpenCodeAdapter::from_env(
        missing_env.into(),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::AuthRequired(message) => {
            assert!(message.contains(missing_env));
            assert!(message.contains("host"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected AuthRequired for missing env key, got {other:?}"),
    }
    assert!(server.requests().is_empty());

    for status in [401, 403] {
        let server = TestServer::start(move |_| {
            MockReply::json(status, format!("{{\"error\":\"{RESPONSE_SECRET}\"}}"))
        })
        .await;
        let adapter = OpenCodeAdapter::with_key(
            OPENCODE_KEY.into(),
            server.url("/inference/go/v1/usage"),
            Duration::from_secs(30),
        );
        match adapter.fetch().await.unwrap_err() {
            UsageFetchError::AuthRequired(message) => {
                assert_eq!(message, "Configured OpenCode Go API key was rejected.");
                assert_no_sentinels(&message);
            }
            other => panic!("expected AuthRequired for {status}, got {other:?}"),
        }
    }

    let server =
        TestServer::start(|_| MockReply::json(429, RESPONSE_SECRET).header("Retry-After", "12"))
            .await;
    let adapter = OpenCodeAdapter::with_key(
        OPENCODE_KEY.into(),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::RateLimited {
            message,
            retry_after,
        } => {
            assert_eq!(retry_after, Some(Duration::from_secs(12)));
            assert_no_sentinels(&message);
        }
        other => panic!("expected RateLimited, got {other:?}"),
    }

    let server = TestServer::start(|_| MockReply::json(503, RESPONSE_SECRET)).await;
    let adapter = OpenCodeAdapter::with_key(
        OPENCODE_KEY.into(),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert!(message.contains("503"));
            assert_no_sentinels(&message);
        }
        other => panic!("expected Transient for 503, got {other:?}"),
    }

    let server = TestServer::start(|_| MockReply::json(200, "not-json-SENTINEL")).await;
    let adapter = OpenCodeAdapter::with_key(
        OPENCODE_KEY.into(),
        server.url("/inference/go/v1/usage"),
        Duration::from_secs(30),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert!(message.to_lowercase().contains("opencode"));
            assert_no_sentinels(&message);
            assert!(!message.contains("SENTINEL"));
        }
        other => panic!("expected Transient for malformed JSON, got {other:?}"),
    }
}

fn write_script(dir: &std::path::Path, name: &str, body: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&path, perms).unwrap();
    }
    path.to_string_lossy().into_owned()
}

fn write_json_script(dir: &std::path::Path, name: &str, json: &serde_json::Value) -> String {
    let fixture = dir.join(format!("{name}.json"));
    std::fs::write(&fixture, json.to_string()).unwrap();
    let quoted = fixture.to_string_lossy().replace('\'', "'\\''");
    write_script(dir, name, &format!("cat '{quoted}'"))
}

fn antigravity_fixture() -> serde_json::Value {
    serde_json::json!({
        "status": "SUCCESS",
        "command": {
            "name": "usage",
            "data": {
                "groups": [
                    {
                        "id": "gemini",
                        "name": "Gemini Models",
                        "buckets": [
                            {
                                "id": "gemini-weekly",
                                "name": "Weekly",
                                "window": "weekly",
                                "remaining_fraction": 0.86,
                                "reset_time": "2026-12-26T00:00:00Z"
                            },
                            {
                                "id": "gemini-5h",
                                "name": "5 hours",
                                "window": "5h",
                                "remaining_fraction": 0.95,
                                "reset_time": "2026-12-20T03:00:00Z"
                            }
                        ]
                    },
                    {
                        "id": "claude",
                        "name": "Claude Models",
                        "buckets": [
                            {
                                "id": "claude-weekly",
                                "name": "Weekly",
                                "window": "weekly",
                                "remaining_fraction": 0.89,
                                "reset_time": "2026-12-26T00:00:00Z"
                            },
                            {
                                "id": "claude-5h",
                                "name": "5 hours",
                                "window": "5h",
                                "remaining_fraction": 1.0,
                                "reset_time": "2026-12-20T03:00:00Z"
                            }
                        ]
                    },
                    {
                        "id": "gpt",
                        "name": "GPT Models",
                        "buckets": [
                            {
                                "id": "gpt-weekly",
                                "name": "Weekly",
                                "window": "weekly",
                                "remaining_fraction": 0.89,
                                "reset_time": "2026-12-26T00:00:00Z"
                            },
                            {
                                "id": "gpt-5h",
                                "name": "5 hours",
                                "window": "5h",
                                "remaining_fraction": 1.0,
                                "reset_time": "2026-12-20T03:00:00Z"
                            }
                        ]
                    }
                ]
            }
        }
    })
}

#[tokio::test]
async fn antigravity_parses_verified_fixture() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_json_script(dir.path(), "agy-ok", &antigravity_fixture());
    let adapter = AntigravityAdapter::with_args(script, vec![], Duration::from_secs(60));
    assert_eq!(adapter.provider_id(), "antigravity");
    assert_eq!(adapter.display_name(), "Antigravity");
    assert_eq!(adapter.poll_interval(), Duration::from_secs(60));

    let reading = adapter.fetch().await.unwrap();
    assert_eq!(reading.groups.len(), 3);
    let labels: Vec<&str> = reading.groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, vec!["Gemini Models", "Claude Models", "GPT Models"]);
    assert_eq!(reading.groups[0].id, "gemini");

    let gemini = &reading.groups[0];
    assert_eq!(gemini.windows.len(), 2);
    let gemini_weekly = &gemini.windows[0];
    assert_eq!(gemini_weekly.id, "gemini-weekly");
    assert_eq!(gemini_weekly.label, "Weekly");
    assert_eq!(gemini_weekly.kind, WindowKind::Weekly as i32);
    assert!((gemini_weekly.used_percent - 14.0).abs() < 1e-6);
    assert_eq!(gemini_weekly.resets_at_ms, parse_ms("2026-12-26T00:00:00Z"));
    assert_eq!(gemini_weekly.status, WindowStatus::Ok as i32);

    let gemini_five = &gemini.windows[1];
    assert_eq!(gemini_five.id, "gemini-5h");
    assert_eq!(gemini_five.label, "5-hour");
    assert_eq!(gemini_five.kind, WindowKind::FiveHour as i32);
    assert!((gemini_five.used_percent - 5.0).abs() < 1e-6);
    assert_eq!(gemini_five.status, WindowStatus::Ok as i32);

    let claude_weekly = reading.groups[1]
        .windows
        .iter()
        .find(|w| w.kind == WindowKind::Weekly as i32)
        .unwrap();
    assert!((claude_weekly.used_percent - 11.0).abs() < 1e-6);
    let gpt_five = reading.groups[2]
        .windows
        .iter()
        .find(|w| w.kind == WindowKind::FiveHour as i32)
        .unwrap();
    assert!(gpt_five.used_percent.abs() < 1e-6);
}

#[tokio::test]
async fn antigravity_handles_other_windows_clamping_disabled_and_limit_reached() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let fixture = serde_json::json!({
        "status": "SUCCESS",
        "command": {
            "name": "usage",
            "data": {
                "groups": [{
                    "name": "Claude Models",
                    "buckets": [
                        {
                            "id": "monthly-bucket",
                            "window": "monthly",
                            "remaining_fraction": 0.5,
                            "reset_time": "2026-12-31T00:00:00Z"
                        },
                        {
                            "id": "zero-bucket",
                            "window": "weekly",
                            "remaining_fraction": 0.0,
                            "reset_time": "2026-12-26T00:00:00Z"
                        },
                        {
                            "id": "over-bucket",
                            "window": "5h",
                            "remaining_fraction": 1.7,
                            "reset_time": "2026-12-20T03:00:00Z"
                        },
                        {
                            "id": "disabled-bucket",
                            "window": "5h",
                            "remaining_fraction": 0.1,
                            "reset_time": "2026-12-20T03:00:00Z",
                            "disabled": true
                        },
                        {
                            "id": "non-numeric",
                            "window": "5h",
                            "remaining_fraction": "half"
                        }
                    ]
                }]
            }
        }
    });
    let script = write_json_script(dir.path(), "agy-edge", &fixture);
    let adapter = AntigravityAdapter::with_args(script, vec![], Duration::from_secs(60));
    let reading = adapter.fetch().await.unwrap();
    assert_eq!(reading.groups.len(), 1);
    let group = &reading.groups[0];
    assert_eq!(group.label, "Claude Models");
    assert_eq!(group.id, "claude-models");
    assert_eq!(group.windows.len(), 3);
    let monthly = &group.windows[0];
    assert_eq!(monthly.label, "monthly");
    assert_eq!(monthly.kind, WindowKind::Other as i32);
    assert!((monthly.used_percent - 50.0).abs() < 1e-6);
    let zero = &group.windows[1];
    assert_eq!(zero.status, WindowStatus::LimitReached as i32);
    assert!((zero.used_percent - 100.0).abs() < 1e-6);
    let over = &group.windows[2];
    assert!(over.used_percent.abs() < 1e-6);
    assert_eq!(over.status, WindowStatus::Ok as i32);
}

#[tokio::test]
async fn antigravity_rejects_failures_without_echoing_output() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();

    let error_fixture = serde_json::json!({
        "status": "ERROR",
        "debug": format!("SENTINEL-{RESPONSE_SECRET}"),
        "command": {
            "name": "usage",
            "data": {"groups": []}
        }
    });
    let script = write_json_script(dir.path(), "agy-status-error", &error_fixture);
    let adapter = AntigravityAdapter::with_args(script, vec![], Duration::from_secs(60));
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_no_sentinels(&message);
            assert!(!message.contains("SENTINEL"));
        }
        other => panic!("expected Transient for status ERROR, got {other:?}"),
    }

    let bad_json = write_script(
        dir.path(),
        "agy-bad-json",
        &format!("echo 'not-json-SENTINEL-{RESPONSE_SECRET}'"),
    );
    let adapter = AntigravityAdapter::with_args(bad_json, vec![], Duration::from_secs(60));
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_no_sentinels(&message);
            assert!(!message.contains("SENTINEL"));
        }
        other => panic!("expected Transient for bad JSON, got {other:?}"),
    }

    let failing = write_script(
        dir.path(),
        "agy-exit",
        &format!("echo 'SENTINEL-{RESPONSE_SECRET}'\nexit 3"),
    );
    let adapter = AntigravityAdapter::with_args(failing, vec![], Duration::from_secs(60));
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_no_sentinels(&message);
            assert!(!message.contains("SENTINEL"));
        }
        other => panic!("expected Transient for non-zero exit, got {other:?}"),
    }

    let wrong_command = serde_json::json!({
        "status": "SUCCESS",
        "command": {"name": "version", "data": {"groups": []}}
    });
    let script = write_json_script(dir.path(), "agy-wrong-command", &wrong_command);
    let adapter = AntigravityAdapter::with_args(script, vec![], Duration::from_secs(60));
    assert!(matches!(
        adapter.fetch().await.unwrap_err(),
        UsageFetchError::Transient(_)
    ));

    let no_buckets = serde_json::json!({
        "status": "SUCCESS",
        "command": {"name": "usage", "data": {"groups": [{"name": "Gemini Models", "buckets": []}]}}
    });
    let script = write_json_script(dir.path(), "agy-no-buckets", &no_buckets);
    let adapter = AntigravityAdapter::with_args(script, vec![], Duration::from_secs(60));
    assert!(matches!(
        adapter.fetch().await.unwrap_err(),
        UsageFetchError::Transient(_)
    ));

    let missing = dir.path().join("no-such-agy-binary");
    let adapter = AntigravityAdapter::with_args(
        missing.to_string_lossy().into_owned(),
        vec![],
        Duration::from_secs(60),
    );
    match adapter.fetch().await.unwrap_err() {
        UsageFetchError::Unavailable(message) => {
            assert_eq!(
                message,
                "Antigravity CLI (agy) not found. Install Antigravity CLI 1.5.22+."
            );
            assert_no_sentinels(&message);
        }
        other => panic!("expected Unavailable for missing binary, got {other:?}"),
    }
}

fn agy_usage_adapter(script: String) -> AntigravityAdapter {
    AntigravityAdapter::with_args(
        script,
        vec!["usage".into(), "--json".into()],
        Duration::from_secs(60),
    )
}

#[tokio::test]
async fn antigravity_old_cli_without_usage_reports_version_as_unavailable() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "agy-1.4.0",
        r#"if [ "$1" = "--version" ]; then echo 1.4.0; exit 0; fi
echo 'Error: unexpected argument "usage".' >&2
echo 'Prompts are read only from -p/--print, -i/--prompt-interactive, or stdin, so this argument would have been ignored.' >&2
exit 2"#,
    );
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::Unavailable(message) => {
            assert_eq!(
                message,
                "Antigravity CLI 1.4.0 cannot report usage. Update it to 1.5.22 or newer."
            );
        }
        other => panic!("expected Unavailable for an old CLI, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_unsupported_cli_without_readable_version_omits_version() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "agy-no-version",
        &format!(
            r#"if [ "$1" = "--version" ]; then echo 'SENTINEL-{RESPONSE_SECRET}'; exit 1; fi
echo "error: unrecognized subcommand 'usage'"
exit 2"#
        ),
    );
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::Unavailable(message) => {
            assert_eq!(
                message,
                "This Antigravity CLI cannot report usage. Update it to 1.5.22 or newer."
            );
            assert_no_sentinels(&message);
        }
        other => panic!("expected Unavailable without a version, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_version_scan_takes_first_numeric_triple() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let cases = [
        (
            "agy version 1.5.22-beta",
            "Antigravity CLI 1.5.22 cannot report usage. Update it to 1.5.22 or newer.",
        ),
        (
            "v2.0.1",
            "Antigravity CLI 2.0.1 cannot report usage. Update it to 1.5.22 or newer.",
        ),
        (
            "no version here",
            "This Antigravity CLI cannot report usage. Update it to 1.5.22 or newer.",
        ),
    ];
    for (index, (version_output, expected)) in cases.iter().enumerate() {
        let script = write_script(
            dir.path(),
            &format!("agy-version-{index}"),
            &format!(
                "if [ \"$1\" = \"--version\" ]; then echo '{version_output}'; exit 0; fi\necho 'unknown command: usage' >&2\nexit 2"
            ),
        );
        match agy_usage_adapter(script).fetch().await.unwrap_err() {
            UsageFetchError::Unavailable(message) => assert_eq!(message, *expected),
            other => panic!("expected Unavailable for {version_output:?}, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn antigravity_unsupported_marker_on_stdout_is_classified() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "agy-stdout-marker",
        r#"if [ "$1" = "--version" ]; then echo 1.4.0; exit 0; fi
echo 'Unknown Command: usage'
exit 1"#,
    );
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::Unavailable(message) => assert_eq!(
            message,
            "Antigravity CLI 1.4.0 cannot report usage. Update it to 1.5.22 or newer."
        ),
        other => panic!("expected Unavailable for stdout marker, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_generic_failure_reports_exit_code_without_output() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "agy-code-3",
        &format!("echo 'SENTINEL-{RESPONSE_SECRET}' >&2\nexit 3"),
    );
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_eq!(
                message,
                "Antigravity CLI could not read usage (exit code 3)."
            );
            assert_no_sentinels(&message);
        }
        other => panic!("expected Transient for exit code 3, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_signal_exit_reports_stopped_before_usage() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(dir.path(), "agy-killed", "kill -KILL $$");
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_eq!(message, "Antigravity CLI stopped before reporting usage.");
        }
        other => panic!("expected Transient for a signal exit, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_sign_in_hint_requires_sign_in() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let script = write_script(
        dir.path(),
        "agy-sign-in",
        &format!("echo 'Not authenticated. Run agy login SENTINEL-{RESPONSE_SECRET}' >&2\nexit 1"),
    );
    match agy_usage_adapter(script).fetch().await.unwrap_err() {
        UsageFetchError::AuthRequired(message) => {
            assert_eq!(
                message,
                "Sign in to Antigravity (run agy and complete sign-in), then check again."
            );
            assert_no_sentinels(&message);
        }
        other => panic!("expected AuthRequired for a sign-in hint, got {other:?}"),
    }
}

#[tokio::test]
async fn antigravity_bounds_stderr_and_stdout_output() {
    let _script_lock = ANTIGRAVITY_SCRIPT_TEST_LOCK.lock().await;
    let dir = tempfile::tempdir().unwrap();

    let noisy_stderr = write_script(
        dir.path(),
        "agy-noisy-stderr",
        "head -c 1048576 /dev/zero | tr '\\0' 'x' >&2\nexit 2",
    );
    let outcome = tokio::time::timeout(
        Duration::from_secs(10),
        agy_usage_adapter(noisy_stderr).fetch(),
    )
    .await
    .expect("a noisy stderr must not hang the adapter");
    match outcome.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_eq!(
                message,
                "Antigravity CLI could not read usage (exit code 2)."
            );
        }
        other => panic!("expected Transient for noisy stderr, got {other:?}"),
    }

    let noisy_stdout = write_script(
        dir.path(),
        "agy-noisy-stdout",
        "head -c 2097152 /dev/zero | tr '\\0' 'x'\nexit 0",
    );
    let outcome = tokio::time::timeout(
        Duration::from_secs(10),
        agy_usage_adapter(noisy_stdout).fetch(),
    )
    .await
    .expect("a noisy stdout must not hang the adapter");
    match outcome.unwrap_err() {
        UsageFetchError::Transient(message) => {
            assert_eq!(message, "Antigravity CLI output was too large.");
        }
        other => panic!("expected Transient for noisy stdout, got {other:?}"),
    }
}
