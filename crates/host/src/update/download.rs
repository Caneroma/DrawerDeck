//! Verified download: fetch and check `SHA256SUMS` and its signature first,
//! then stream the asset with a size cap, hash it, and only then move it into
//! place. Nothing is run or replaced here.

use std::path::{Path, PathBuf};

use reqwest::StatusCode;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::error::UpdateError;
use super::http::DOWNLOAD_TIMEOUT;
use super::verify::{TrustAnchor, expected_hash};
use super::{UpdateAsset, UpdateInfo};

pub const SUMS_NAME: &str = "SHA256SUMS";
pub const SUMS_SIG_NAME: &str = "SHA256SUMS.sig";
pub const MAX_CHECKSUM_BYTES: u64 = 64 * 1024;
pub const MAX_SIGNATURE_BYTES: u64 = 4 * 1024;
pub const MAX_ASSET_BYTES: u64 = 200 * 1024 * 1024;

/// Bytes received so far and the size the release listed (0 when unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
}

/// A file whose hash matched the signed list. `sha256` is the verified digest
/// in lowercase hex; the install step checks the bytes against it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verified {
    pub path: PathBuf,
    pub sha256: String,
}

pub(crate) async fn download_verified<F>(
    client: &reqwest::Client,
    trust: &TrustAnchor,
    info: &UpdateInfo,
    asset_name: &str,
    target: &Path,
    mut progress: F,
) -> Result<Verified, UpdateError>
where
    F: FnMut(DownloadProgress) + Send,
{
    let asset = find(info, asset_name)?;
    if asset.size > MAX_ASSET_BYTES {
        return Err(UpdateError::TooLarge);
    }
    let sums_asset = find(info, SUMS_NAME).map_err(|_| UpdateError::NoSignedChecksums)?;
    let sig_asset = find(info, SUMS_SIG_NAME).map_err(|_| UpdateError::NoSignedChecksums)?;

    let sums = fetch_capped(client, &sums_asset.url, MAX_CHECKSUM_BYTES).await?;
    let signature = fetch_capped(client, &sig_asset.url, MAX_SIGNATURE_BYTES).await?;
    trust.verify(&sums, &signature)?;
    let expected = expected_hash(&sums, asset_name)?;

    let temp = temp_path(target)?;
    let result = stream_asset(client, asset, &expected, target, &temp, &mut progress).await;
    let moved = match result {
        Ok(digest) => tokio::fs::rename(&temp, target)
            .await
            .map(|()| digest)
            .map_err(|_| UpdateError::Save),
        Err(error) => Err(error),
    };
    match moved {
        Ok(sha256) => Ok(Verified {
            path: target.to_path_buf(),
            sha256,
        }),
        Err(error) => {
            let _ = tokio::fs::remove_file(&temp).await;
            Err(error)
        }
    }
}

fn find<'a>(info: &'a UpdateInfo, name: &str) -> Result<&'a UpdateAsset, UpdateError> {
    info.assets
        .iter()
        .find(|asset| asset.name == name)
        .ok_or(UpdateError::NotListed)
}

/// Same-folder temp name, so the final rename stays on one filesystem.
fn temp_path(target: &Path) -> Result<PathBuf, UpdateError> {
    let name = target.file_name().ok_or(UpdateError::Save)?;
    let suffix: u64 = rand::random();
    let temp_name = format!(".{}.{suffix:016x}.part", name.to_string_lossy());
    Ok(target.with_file_name(temp_name))
}

fn status_error(status: StatusCode) -> UpdateError {
    if status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS {
        UpdateError::RateLimited
    } else {
        UpdateError::DownloadUnavailable
    }
}

/// Reads a small release file with a byte cap. Detects a body cut short.
async fn fetch_capped(
    client: &reqwest::Client,
    url: &str,
    cap: u64,
) -> Result<Vec<u8>, UpdateError> {
    let mut response = client
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .map_err(|_| UpdateError::Network)?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let declared = response.content_length();
    if declared.is_some_and(|length| length > cap) {
        return Err(UpdateError::TooLarge);
    }
    let mut body = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if (body.len() + chunk.len()) as u64 > cap {
                    return Err(UpdateError::TooLarge);
                }
                body.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(_) => return Err(cut_short(declared, body.len())),
        }
    }
    if declared.is_some_and(|length| length != body.len() as u64) {
        return Err(UpdateError::Truncated);
    }
    Ok(body)
}

fn cut_short(declared: Option<u64>, received: usize) -> UpdateError {
    match declared {
        Some(length) if (received as u64) < length => UpdateError::Truncated,
        _ => UpdateError::Network,
    }
}

/// Streams the asset into `temp`, hashing as it goes. Checks the digest and
/// sets the mode before returning the digest. The caller renames and cleans up.
async fn stream_asset<F>(
    client: &reqwest::Client,
    asset: &UpdateAsset,
    expected: &str,
    target: &Path,
    temp: &Path,
    progress: &mut F,
) -> Result<String, UpdateError>
where
    F: FnMut(DownloadProgress),
{
    let mut response = client
        .get(&asset.url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .map_err(|_| UpdateError::DownloadUnavailable)?;
    if !response.status().is_success() {
        return Err(status_error(response.status()));
    }
    let declared = response.content_length();
    if declared.is_some_and(|length| length > MAX_ASSET_BYTES) {
        return Err(UpdateError::TooLarge);
    }

    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
        .await
        .map_err(|_| UpdateError::Save)?;
    let mut hasher = Sha256::new();
    let mut received: u64 = 0;
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                received += chunk.len() as u64;
                if received > MAX_ASSET_BYTES {
                    return Err(UpdateError::TooLarge);
                }
                hasher.update(&chunk);
                file.write_all(&chunk)
                    .await
                    .map_err(|_| UpdateError::Save)?;
                progress(DownloadProgress {
                    received,
                    total: asset.size,
                });
            }
            Ok(None) => break,
            Err(_) => return Err(cut_short(declared, received as usize)),
        }
    }
    if declared.is_some_and(|length| length != received) {
        return Err(UpdateError::Truncated);
    }
    let digest = hex::encode(hasher.finalize());
    if !digest.eq_ignore_ascii_case(expected) {
        return Err(UpdateError::ChecksumMismatch);
    }
    file.flush().await.map_err(|_| UpdateError::Save)?;
    file.sync_all().await.map_err(|_| UpdateError::Save)?;
    drop(file);
    apply_mode(temp, target)?;
    Ok(digest)
}

/// Keeps the mode of the file being replaced; a new file is 0755 on Unix.
#[cfg(unix)]
fn apply_mode(temp: &Path, target: &Path) -> Result<(), UpdateError> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(target)
        .map(|metadata| metadata.permissions().mode() & 0o777)
        .unwrap_or(0o755);
    std::fs::set_permissions(temp, std::fs::Permissions::from_mode(mode))
        .map_err(|_| UpdateError::Save)
}

#[cfg(not(unix))]
fn apply_mode(_temp: &Path, _target: &Path) -> Result<(), UpdateError> {
    Ok(())
}
