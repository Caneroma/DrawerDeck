mod update_support;

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use deck_host::update::{CheckMode, CheckOutcome, UpdateChecker};
use update_support::{Reply, public_pem, release_json, serve, test_signing_key};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn checker(dir: &std::path::Path, base: &str) -> UpdateChecker {
    UpdateChecker::with_test_endpoints(dir, base, &public_pem(&test_signing_key())).unwrap()
}

fn newer_release_server() -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let json = release_json("v9.9.9", "notes", "http://127.0.0.1/download", &[]);
    move |path: &str| {
        if path.starts_with("/repos/") {
            Reply::ok(json.clone())
        } else {
            Reply::status(404)
        }
    }
}

#[tokio::test]
async fn check_writes_update_json_with_last_check_and_seen_version() {
    let dir = tempfile::tempdir().unwrap();
    let server = serve(newer_release_server()).await;
    let checker = checker(dir.path(), &server.base);

    let outcome = checker.check(CheckMode::Manual).await.unwrap();
    assert!(matches!(outcome, CheckOutcome::Available(_)));

    let state = checker.state().unwrap();
    assert_eq!(state.last_seen_version.as_deref(), Some("9.9.9"));
    let last = state.last_check_unix.expect("last check recorded");
    assert!(now().abs_diff(last) < 60);
    assert!(dir.path().join("update.json").is_file());
}

#[tokio::test]
async fn dismissed_version_is_stored_and_survives_a_new_checker() {
    let dir = tempfile::tempdir().unwrap();
    let server = serve(newer_release_server()).await;
    checker(dir.path(), &server.base).dismiss("9.9.9").unwrap();

    let state = checker(dir.path(), &server.base).state().unwrap();
    assert_eq!(state.dismissed_version.as_deref(), Some("9.9.9"));
}

#[tokio::test]
async fn corrupt_update_json_reads_as_never_checked() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("update.json"), b"{ not json").unwrap();
    let server = serve(newer_release_server()).await;

    let state = checker(dir.path(), &server.base).state().unwrap();
    assert_eq!(state.last_check_unix, None);
    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Automatic)
        .await
        .unwrap();
    assert!(matches!(outcome, CheckOutcome::Available(_)));
}
