//! Update checks for the PC app. The app asks GitHub for the latest release,
//! reports a newer version, and can download an asset only after its hash is
//! in a `SHA256SUMS` file whose signature verifies against the public key
//! embedded in this build. Nothing is installed or run here; callers decide.

mod download;
mod error;
mod http;
mod release;
mod state;
mod verify;
mod version;

use std::path::{Path, PathBuf};

pub use download::DownloadProgress;
pub use error::UpdateError;
pub use state::UpdateState;
pub use version::Version;

use release::{plain_notes, wanted_asset_names};
use verify::TrustAnchor;

/// Repository the release check reads. Overridable at build time.
pub const UPDATE_REPO: &str = match option_env!("OPEN_DECK_UPDATE_REPO") {
    Some(repo) => repo,
    None => "Caneroma/deck",
};
const API_BASE: &str = "https://api.github.com";
const EMBEDDED_KEY_PEM: &str = include_str!("update_key.pem");

/// `Automatic` runs at most once per 24 hours. `Manual` always asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckMode {
    Automatic,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The latest stable release is not newer than this build.
    UpToDate,
    /// A newer stable release exists.
    Available(UpdateInfo),
    /// An automatic check ran within the last 24 hours; no request was made.
    Skipped,
}

/// A newer release. `notes` is plain text of at most 600 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub html_url: String,
    pub assets: Vec<UpdateAsset>,
}

impl UpdateInfo {
    /// The asset this build can install itself: the Windows setup for Windows,
    /// the AppImage when running from one. `None` otherwise (link to the page).
    pub fn platform_asset(&self) -> Option<&UpdateAsset> {
        let name = if cfg!(windows) {
            "DeckHost-Setup.exe"
        } else if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
            "DeckHost-x86_64.AppImage"
        } else {
            return None;
        };
        self.assets.iter().find(|asset| asset.name == name)
    }
}

/// One file of a release. The download URL is kept private and was checked
/// against the host allow list when the release was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateAsset {
    pub name: String,
    pub size: u64,
    url: String,
}

/// Asks GitHub for the latest release and downloads verified assets.
pub struct UpdateChecker {
    data_dir: PathBuf,
    api_base: String,
    plain_loopback: bool,
    trust: Result<TrustAnchor, UpdateError>,
    client: reqwest::Client,
}

impl UpdateChecker {
    /// Production checker: GitHub over https, trust from the embedded key.
    /// Builds without network access; the key is checked when downloading.
    pub fn new(data_dir: impl Into<PathBuf>) -> Result<Self, UpdateError> {
        Self::build(data_dir.into(), API_BASE, false, EMBEDDED_KEY_PEM)
    }

    /// Test-only constructor: a local plain-http server stands in for GitHub
    /// and `trust_pem` replaces the embedded key. Not for production use.
    #[doc(hidden)]
    pub fn with_test_endpoints(
        data_dir: impl Into<PathBuf>,
        api_base: &str,
        trust_pem: &str,
    ) -> Result<Self, UpdateError> {
        Self::build(data_dir.into(), api_base, true, trust_pem)
    }

    fn build(
        data_dir: PathBuf,
        api_base: &str,
        plain_loopback: bool,
        trust_pem: &str,
    ) -> Result<Self, UpdateError> {
        Ok(Self {
            data_dir,
            api_base: api_base.trim_end_matches('/').to_owned(),
            plain_loopback,
            trust: TrustAnchor::from_pem(trust_pem),
            client: http::client(plain_loopback)?,
        })
    }

    /// Reads the latest release. An automatic check that ran within 24 hours
    /// returns `Skipped`. Every attempt that reaches the network counts.
    pub async fn check(&self, mode: CheckMode) -> Result<CheckOutcome, UpdateError> {
        let mut saved = state::load(&self.data_dir);
        let now = state::unix_now();
        if mode == CheckMode::Automatic && !state::auto_check_due(&saved, now) {
            return Ok(CheckOutcome::Skipped);
        }
        saved.last_check_unix = Some(now);
        state::save(&self.data_dir, &saved)?;

        let release = self.fetch_latest().await?;
        if release.draft || release.prerelease {
            return Ok(CheckOutcome::UpToDate);
        }
        let latest = match Version::parse(&release.tag_name) {
            Some(version) => version,
            // Pre-release tags such as v1.3.0-rc1 are ignored, not errors.
            None if release.tag_name.contains(['-', '+']) => return Ok(CheckOutcome::UpToDate),
            None => return Err(UpdateError::BadRelease),
        };
        let version = latest.to_string();
        saved.last_seen_version = Some(version.clone());
        state::save(&self.data_dir, &saved)?;
        if latest <= Version::current() {
            return Ok(CheckOutcome::UpToDate);
        }

        let wanted = wanted_asset_names(&version);
        let mut assets = Vec::new();
        for asset in release
            .assets
            .iter()
            .filter(|asset| wanted.contains(&asset.name))
        {
            let url = reqwest::Url::parse(&asset.browser_download_url)
                .map_err(|_| UpdateError::DisallowedSource)?;
            if !http::url_allowed(&url, self.plain_loopback) {
                return Err(UpdateError::DisallowedSource);
            }
            assets.push(UpdateAsset {
                name: asset.name.clone(),
                size: asset.size,
                url: asset.browser_download_url.clone(),
            });
        }
        Ok(CheckOutcome::Available(UpdateInfo {
            version,
            notes: plain_notes(release.body.as_deref().unwrap_or("")),
            html_url: format!(
                "https://github.com/{UPDATE_REPO}/releases/tag/{}",
                release.tag_name
            ),
            assets,
        }))
    }

    async fn fetch_latest(&self) -> Result<release::ReleaseJson, UpdateError> {
        let url = format!("{}/repos/{UPDATE_REPO}/releases/latest", self.api_base);
        let response = self
            .client
            .get(&url)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .map_err(|_| UpdateError::Network)?;
        let status = response.status();
        if status == reqwest::StatusCode::FORBIDDEN
            || status == reqwest::StatusCode::TOO_MANY_REQUESTS
        {
            return Err(UpdateError::RateLimited);
        }
        if !status.is_success() {
            tracing::debug!(
                status = status.as_u16(),
                "update check answered without a release"
            );
            return Err(UpdateError::Unavailable);
        }
        let bytes = response.bytes().await.map_err(|_| UpdateError::Network)?;
        release::parse(&bytes)
    }

    /// Downloads `asset_name` from `info` into `target` (replacing it atomically)
    /// after its hash is checked against the signed `SHA256SUMS`. Returns `target`.
    /// `progress` is called for each chunk. Fails closed while the embedded key
    /// is the placeholder.
    pub async fn download_verified<F>(
        &self,
        info: &UpdateInfo,
        asset_name: &str,
        target: &Path,
        progress: F,
    ) -> Result<PathBuf, UpdateError>
    where
        F: FnMut(DownloadProgress) + Send,
    {
        let trust = self.trust.as_ref().map_err(Clone::clone)?;
        download::download_verified(&self.client, trust, info, asset_name, target, progress).await
    }

    /// False while the embedded signing key is the placeholder. Such a build
    /// still reads releases, but every download fails closed.
    pub fn is_configured(&self) -> bool {
        self.trust.is_ok()
    }

    /// The persisted check state (last check, last seen and dismissed versions).
    pub fn state(&self) -> Result<UpdateState, UpdateError> {
        Ok(state::load(&self.data_dir))
    }

    /// Remembers that the person dismissed the notice for `version`.
    pub fn dismiss(&self, version: &str) -> Result<(), UpdateError> {
        let mut saved = state::load(&self.data_dir);
        saved.dismissed_version = Some(version.to_owned());
        state::save(&self.data_dir, &saved)
    }
}
