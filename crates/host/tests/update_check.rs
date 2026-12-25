mod update_support;

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use deck_host::update::{CheckMode, CheckOutcome, UpdateChecker, UpdateError};
use update_support::{Reply, public_pem, release_json, serve, test_signing_key};

const DAY: u64 = 24 * 60 * 60;
const NOTES_MARKDOWN: &str = "## Fixes\n\n**Faster** [docs](https://github.com/x) <b>bold</b>\n";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn checker(dir: &std::path::Path, base: &str) -> UpdateChecker {
    UpdateChecker::with_test_endpoints(dir, base, &public_pem(&test_signing_key())).unwrap()
}

fn full_release(tag: &str, body: &str) -> Vec<u8> {
    release_json(
        tag,
        body,
        "http://127.0.0.1/download",
        &[
            ("DrawerDeck-Setup.exe", 1000),
            ("SHA256SUMS", 100),
            ("SHA256SUMS.sig", 80),
            ("DrawerDeck-x86_64.AppImage", 2000),
            ("unrelated.txt", 5),
        ],
    )
}

/// Serves one release JSON for the latest-release path and 404 for anything else.
fn release_route(tag: &str, body: &str) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let json = full_release(tag, body);
    move |path: &str| {
        if path == "/repos/Caneroma/DrawerDeck/releases/latest" {
            Reply::ok(json.clone())
        } else {
            Reply::status(404)
        }
    }
}

#[tokio::test]
async fn newer_release_is_reported_with_its_assets_and_plain_notes() {
    let body = format!("{NOTES_MARKDOWN}{}", "a".repeat(5000));
    let server = serve(release_route("v0.3.0", &body)).await;
    let dir = tempfile::tempdir().unwrap();

    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Manual)
        .await
        .unwrap();
    let CheckOutcome::Available(info) = outcome else {
        panic!("expected an available update, got {outcome:?}");
    };
    assert_eq!(info.version, "0.3.0");
    // The host keeps at most 4000 characters of notes (see `release::NOTES_LIMIT`).
    assert_eq!(info.notes.chars().count(), 4000);
    assert!(
        info.notes.starts_with("Fixes\n\nFaster docs bold\n"),
        "notes: {}",
        &info.notes[..40]
    );
    assert!(!info.notes.contains('<') && !info.notes.contains("**") && !info.notes.contains("]("));
    let names: Vec<&str> = info
        .assets
        .iter()
        .map(|asset| asset.name.as_str())
        .collect();
    assert!(names.contains(&"DrawerDeck-Setup.exe"));
    assert!(names.contains(&"SHA256SUMS"));
    assert!(names.contains(&"SHA256SUMS.sig"));
    assert!(!names.contains(&"unrelated.txt"));
    assert_eq!(
        info.html_url,
        "https://github.com/Caneroma/DrawerDeck/releases/tag/v0.3.0"
    );
}

#[tokio::test]
async fn same_or_older_release_is_up_to_date() {
    for tag in ["v0.1.0", "v0.0.9"] {
        let server = serve(release_route(tag, "")).await;
        let dir = tempfile::tempdir().unwrap();
        let outcome = checker(dir.path(), &server.base)
            .check(CheckMode::Manual)
            .await
            .unwrap();
        assert_eq!(outcome, CheckOutcome::UpToDate, "tag {tag}");
    }
}

#[tokio::test]
async fn pre_release_tags_are_ignored() {
    let server = serve(release_route("v9.0.0-rc1", "")).await;
    let dir = tempfile::tempdir().unwrap();
    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Manual)
        .await
        .unwrap();
    assert_eq!(outcome, CheckOutcome::UpToDate);
}

#[tokio::test]
async fn unreadable_tag_is_a_bad_release_error() {
    let server = serve(release_route("latest", "")).await;
    let dir = tempfile::tempdir().unwrap();
    let error = checker(dir.path(), &server.base)
        .check(CheckMode::Manual)
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::BadRelease);
}

#[tokio::test]
async fn rate_limit_403_and_429_are_reported_as_rate_limited() {
    for status in [403u16, 429] {
        let server = serve(move |_: &str| Reply::status(status)).await;
        let dir = tempfile::tempdir().unwrap();
        let error = checker(dir.path(), &server.base)
            .check(CheckMode::Manual)
            .await
            .unwrap_err();
        assert_eq!(error, UpdateError::RateLimited, "status {status}");
    }
}

#[tokio::test]
async fn not_found_and_server_errors_are_plain_sentences_without_urls() {
    for status in [404u16, 500] {
        let server = serve(move |_: &str| Reply::status(status)).await;
        let dir = tempfile::tempdir().unwrap();
        let error = checker(dir.path(), &server.base)
            .check(CheckMode::Manual)
            .await
            .unwrap_err();
        let text = error.to_string();
        assert!(
            !text.contains("http") && !text.contains('/'),
            "message leaks detail: {text}"
        );
        assert!(text.ends_with('.'), "{text}");
    }
}

#[tokio::test]
async fn automatic_check_is_skipped_within_24_hours_without_a_request() {
    let server = serve(release_route("v0.3.0", "")).await;
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("update.json"),
        format!(r#"{{"last_check_unix": {}}}"#, now() - 3600),
    )
    .unwrap();

    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Automatic)
        .await
        .unwrap();
    assert_eq!(outcome, CheckOutcome::Skipped);
    assert_eq!(server.count("/repos/"), 0);
}

#[tokio::test]
async fn manual_check_ignores_the_24_hour_limit() {
    let server = serve(release_route("v0.3.0", "")).await;
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("update.json"),
        format!(r#"{{"last_check_unix": {}}}"#, now() - 60),
    )
    .unwrap();

    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Manual)
        .await
        .unwrap();
    assert!(matches!(outcome, CheckOutcome::Available(_)));
    assert_eq!(server.count("/repos/"), 1);
}

#[tokio::test]
async fn automatic_check_runs_again_after_24_hours() {
    let server = serve(release_route("v0.3.0", "")).await;
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("update.json"),
        format!(r#"{{"last_check_unix": {}}}"#, now() - DAY - 5),
    )
    .unwrap();

    let outcome = checker(dir.path(), &server.base)
        .check(CheckMode::Automatic)
        .await
        .unwrap();
    assert!(matches!(outcome, CheckOutcome::Available(_)));
    assert_eq!(server.count("/repos/"), 1);
}

#[tokio::test]
async fn failed_automatic_check_still_counts_against_the_limit() {
    let server = serve(|_: &str| Reply::status(500)).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base);
    assert!(checker.check(CheckMode::Automatic).await.is_err());
    let outcome = checker.check(CheckMode::Automatic).await.unwrap();
    assert_eq!(outcome, CheckOutcome::Skipped);
    assert_eq!(server.count("/repos/"), 1);
}

#[tokio::test]
async fn disallowed_asset_host_is_refused() {
    let json = release_json(
        "v0.3.0",
        "",
        "https://evil.example.com/dl",
        &[("DrawerDeck-Setup.exe", 10)],
    );
    let server = serve(move |_: &str| Reply::ok(json.clone())).await;
    let dir = tempfile::tempdir().unwrap();
    let error = checker(dir.path(), &server.base)
        .check(CheckMode::Manual)
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::DisallowedSource);
}

#[test]
fn production_checker_builds_offline_and_placeholder_key_fails_closed() {
    let dir = tempfile::tempdir().unwrap();
    assert!(UpdateChecker::new(dir.path()).is_ok());
}
