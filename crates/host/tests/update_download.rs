mod update_support;

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use deck_host::update::{
    CheckMode, CheckOutcome, DownloadProgress, UpdateChecker, UpdateError, UpdateInfo,
};
use update_support::{
    FakeGitHub, Reply, other_signing_key, public_pem, release_json, serve_at, sign_der, sign_raw,
    sums_file, test_signing_key,
};

const PLACEHOLDER_PEM: &str = "# PLACEHOLDER. Not a key.\n";
const INSTALLER: &[u8] = b"fake installer bytes for the test";
const MIB: u64 = 1024 * 1024;

/// What the fake release serves for each path.
#[derive(Clone)]
struct Release {
    sums: Vec<u8>,
    sums_sig: Vec<u8>,
    asset: Reply,
    listed_asset_size: u64,
    listed_sums_size: u64,
    include_sums: bool,
}

fn signed_release() -> Release {
    let sums = sums_file(&[("DrawerDeck-Setup.exe", INSTALLER)]);
    let sums_sig = sign_der(&test_signing_key(), &sums);
    Release {
        listed_asset_size: INSTALLER.len() as u64,
        listed_sums_size: sums.len() as u64,
        sums,
        sums_sig,
        asset: Reply::ok(INSTALLER.to_vec()),
        include_sums: true,
    }
}

async fn start(release: Release) -> FakeGitHub {
    serve_at(move |base| {
        let base = base.to_owned();
        let mut assets: Vec<(&str, u64)> =
            vec![("DrawerDeck-Setup.exe", release.listed_asset_size)];
        if release.include_sums {
            assets.push(("SHA256SUMS", release.listed_sums_size));
            assets.push(("SHA256SUMS.sig", 70));
        }
        let json = release_json("v0.3.0", "", &format!("{base}/dl"), &assets);
        move |path: &str| match path {
            "/repos/Caneroma/DrawerDeck/releases/latest" => Reply::ok(json.clone()),
            "/dl/SHA256SUMS" => Reply::ok(release.sums.clone()),
            "/dl/SHA256SUMS.sig" => Reply::ok(release.sums_sig.clone()),
            "/dl/DrawerDeck-Setup.exe" => release.asset.clone(),
            _ => Reply::status(404),
        }
    })
    .await
}

fn checker(dir: &Path, base: &str, pem: &str) -> UpdateChecker {
    UpdateChecker::with_test_endpoints(dir, base, pem).unwrap()
}

async fn available(checker: &UpdateChecker) -> UpdateInfo {
    match checker.check(CheckMode::Manual).await.unwrap() {
        CheckOutcome::Available(info) => info,
        other => panic!("expected an update, got {other:?}"),
    }
}

fn stray_temp_files(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with('.') || name.ends_with(".part"))
        .collect()
}

#[tokio::test]
async fn verified_download_lands_at_the_target_and_reports_progress() {
    let server = start(signed_release()).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let seen: Arc<Mutex<Vec<DownloadProgress>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let written = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, move |progress| {
            sink.lock().unwrap().push(progress)
        })
        .await
        .unwrap();

    assert_eq!(written.path, target);
    assert_eq!(fs::read(&target).unwrap(), INSTALLER);
    assert!(stray_temp_files(dir.path()).is_empty());
    let seen = seen.lock().unwrap();
    let last = seen.last().expect("progress reported");
    assert_eq!(last.received, INSTALLER.len() as u64);
    assert_eq!(last.total, INSTALLER.len() as u64);
}

#[cfg(unix)]
#[tokio::test]
async fn existing_file_mode_is_kept_on_replace() {
    use std::os::unix::fs::PermissionsExt;

    let server = start(signed_release()).await;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("DrawerDeck-Setup.exe");
    fs::write(&target, b"old").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o750)).unwrap();

    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap();

    assert_eq!(fs::read(&target).unwrap(), INSTALLER);
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o750
    );
}

#[tokio::test]
async fn raw_64_byte_signature_is_accepted_too() {
    let mut release = signed_release();
    release.sums_sig = sign_raw(&test_signing_key(), &release.sums);
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");
    checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap();
    assert_eq!(fs::read(&target).unwrap(), INSTALLER);
}

#[tokio::test]
async fn bad_signature_stops_before_the_asset_is_fetched() {
    let mut release = signed_release();
    release.sums_sig = sign_der(&other_signing_key(), &release.sums);
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let error = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::BadSignature);
    assert!(!target.exists());
    assert_eq!(server.count("/dl/DrawerDeck-Setup.exe"), 0);
}

#[tokio::test]
async fn asset_that_does_not_match_the_signed_hash_is_refused() {
    let mut release = signed_release();
    release.asset = Reply::ok(b"tampered installer bytes".to_vec());
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let error = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::ChecksumMismatch);
    assert!(!target.exists());
    assert!(stray_temp_files(dir.path()).is_empty());
}

#[tokio::test]
async fn truncated_download_is_refused_and_leaves_no_file() {
    let mut release = signed_release();
    release.asset = Reply {
        status: 200,
        headers: Vec::new(),
        body: INSTALLER[..10].to_vec(),
        declared_len: Some(INSTALLER.len()),
    };
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let error = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::Truncated);
    assert!(!target.exists());
    assert!(stray_temp_files(dir.path()).is_empty());
}

#[tokio::test]
async fn asset_listed_over_200_mib_is_refused_before_any_download() {
    let mut release = signed_release();
    release.listed_asset_size = 200 * MIB + 1;
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(
            &info,
            "DrawerDeck-Setup.exe",
            &dir.path().join("x.exe"),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::TooLarge);
    assert_eq!(server.count("/dl/DrawerDeck-Setup.exe"), 0);
}

#[tokio::test]
async fn checksum_list_larger_than_64_kib_is_refused_while_reading() {
    let mut release = signed_release();
    // The listing claims a small file, the server sends more than the cap.
    release.listed_sums_size = 10;
    release.sums = vec![b'a'; 64 * 1024 + 1];
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(
            &info,
            "DrawerDeck-Setup.exe",
            &dir.path().join("x.exe"),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::TooLarge);
    assert_eq!(server.count("/dl/DrawerDeck-Setup.exe"), 0);
}

#[tokio::test]
async fn missing_asset_is_a_download_error_without_urls() {
    let mut release = signed_release();
    release.asset = Reply::status(404);
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(
            &info,
            "DrawerDeck-Setup.exe",
            &dir.path().join("x.exe"),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::DownloadUnavailable);
    assert!(!error.to_string().contains("http"));
}

#[tokio::test]
async fn rate_limited_checksum_fetch_is_reported_as_rate_limited() {
    let mut release = signed_release();
    release.sums = Vec::new();
    let server = serve_at(move |base| {
        let json = release_json(
            "v0.3.0",
            "",
            &format!("{base}/dl"),
            &[
                ("DrawerDeck-Setup.exe", 5),
                ("SHA256SUMS", 5),
                ("SHA256SUMS.sig", 70),
            ],
        );
        move |path: &str| match path {
            "/repos/Caneroma/DrawerDeck/releases/latest" => Reply::ok(json.clone()),
            _ => Reply::status(403),
        }
    })
    .await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(
            &info,
            "DrawerDeck-Setup.exe",
            &dir.path().join("x.exe"),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::RateLimited);
}

#[tokio::test]
async fn redirect_to_a_host_outside_the_allow_list_is_not_followed() {
    let mut release = signed_release();
    release.asset = Reply::redirect("https://evil.example.com/DrawerDeck-Setup.exe");
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let error = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::DownloadUnavailable);
    assert!(!target.exists());
}

#[tokio::test]
async fn release_without_signed_checksums_installs_nothing() {
    let mut release = signed_release();
    release.include_sums = false;
    let server = start(release).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(
            &info,
            "DrawerDeck-Setup.exe",
            &dir.path().join("x.exe"),
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::NoSignedChecksums);
    assert_eq!(server.count("/dl/DrawerDeck-Setup.exe"), 0);
}

#[tokio::test]
async fn placeholder_public_key_fails_closed_before_any_download() {
    let server = start(signed_release()).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, PLACEHOLDER_PEM);
    let info = available(&checker).await;
    let target = dir.path().join("DrawerDeck-Setup.exe");

    let error = checker
        .download_verified(&info, "DrawerDeck-Setup.exe", &target, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::NotConfigured);
    assert_eq!(server.count("/dl/"), 0);
    assert!(!target.exists());
}

#[tokio::test]
async fn asset_name_not_in_the_release_is_refused() {
    let server = start(signed_release()).await;
    let dir = tempfile::tempdir().unwrap();
    let checker = checker(dir.path(), &server.base, &public_pem(&test_signing_key()));
    let info = available(&checker).await;

    let error = checker
        .download_verified(&info, "OpenDeck-old.zip", &dir.path().join("x.zip"), |_| {})
        .await
        .unwrap_err();
    assert_eq!(error, UpdateError::NotListed);
}
