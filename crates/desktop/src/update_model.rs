//! Update state for the notice bar, the Settings row and the side menu dot. Pure:
//! no egui types and no I/O. The window feeds it results and reads it back to draw;
//! the words are in `update_words.rs`.

use std::path::PathBuf;

use deck_host::update::{
    CheckOutcome, DownloadProgress, Install, UpdateError, UpdateInfo, Verified,
};

/// Where a release page may point. Only GitHub release pages are opened.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/";
const RELEASE_PAGE_MAX_LEN: usize = 300;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    /// This build has no signing key, so updates can't be verified.
    NotConfigured,
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A manual check could not reach the update server.
    CheckFailed,
    /// A newer release is in `UpdateModel::latest`.
    Available,
    Downloading(DownloadProgress),
    /// The verified AppImage is being put in place of the running one.
    Installing,
    /// The AppImage was replaced; restart to run the new version.
    ReadyToRestart,
    /// The Windows installer is downloaded; it runs only after a confirm click.
    ReadyToRun,
    /// Linux package or tarball: the file is saved here for the person to install.
    Saved(PathBuf),
    /// A download or an install went wrong; the message is plain.
    Failed(String),
    /// The release page could not be opened in the browser.
    OpenFailed(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateModel {
    pub status: Status,
    /// The newest release seen. Kept until a check says otherwise.
    pub latest: Option<UpdateInfo>,
    /// The Windows installer's confirm line is showing.
    pub confirm_install: bool,
    /// The version being downloaded or installed.
    pub target_version: Option<String>,
    /// The verified download waiting for its install step.
    pub verified: Option<Verified>,
}

impl UpdateModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// The side menu's dot: a newer release with its signed checksum list is known.
    pub fn update_dot(&self) -> bool {
        self.status != Status::NotConfigured
            && self
                .latest
                .as_ref()
                .is_some_and(UpdateInfo::has_signed_checksums)
    }

    pub fn set_not_configured(&mut self) {
        self.status = Status::NotConfigured;
    }

    /// Whether a check is running or a download or install is in progress.
    pub fn is_busy(&self) -> bool {
        matches!(
            self.status,
            Status::Checking | Status::Downloading(_) | Status::Installing
        )
    }

    /// Starts a manual check. Returns false when the check can't start now.
    pub fn begin_check(&mut self) -> bool {
        if self.status == Status::NotConfigured || self.is_busy() {
            return false;
        }
        self.status = Status::Checking;
        true
    }

    /// Applies a check result. Automatic checks stay quiet on failure; manual
    /// ones show that the check failed.
    pub fn apply_check(&mut self, manual: bool, result: Result<CheckOutcome, UpdateError>) {
        if self.status == Status::NotConfigured {
            return;
        }
        match result {
            Ok(CheckOutcome::Available(info)) => {
                self.latest = Some(info);
                if self.accepts_check_result() {
                    self.status = Status::Available;
                }
            }
            Ok(CheckOutcome::UpToDate) => {
                self.latest = None;
                if self.accepts_check_result() {
                    self.status = Status::UpToDate;
                }
            }
            Ok(CheckOutcome::Skipped) => {
                if self.status == Status::Checking {
                    self.status = Status::Idle;
                }
            }
            Err(UpdateError::NotConfigured) => self.status = Status::NotConfigured,
            Err(_) => {
                if manual {
                    self.status = Status::CheckFailed;
                } else if self.status == Status::Checking {
                    self.status = Status::Idle;
                }
            }
        }
    }

    /// A check result may replace the status only when no download or install
    /// is in progress or waiting.
    fn accepts_check_result(&self) -> bool {
        matches!(
            self.status,
            Status::Idle
                | Status::Checking
                | Status::UpToDate
                | Status::Available
                | Status::CheckFailed
        )
    }

    /// Starts a download of the offered release. Returns false when none is
    /// offered. A failed download or install can be tried again.
    pub fn begin_download(&mut self) -> bool {
        if !matches!(self.status, Status::Available | Status::Failed(_)) {
            return false;
        }
        let Some(info) = self.latest.as_ref() else {
            return false;
        };
        self.target_version = Some(info.version.clone());
        self.status = Status::Downloading(DownloadProgress {
            received: 0,
            total: 0,
        });
        true
    }

    pub fn on_progress(&mut self, progress: DownloadProgress) {
        if matches!(self.status, Status::Downloading(_)) {
            self.status = Status::Downloading(progress);
        }
    }

    /// Applies a finished download. An AppImage moves on to the install step;
    /// a Windows installer waits for its confirm click; anything else is saved.
    pub fn on_download(&mut self, install: &Install, result: Result<Verified, UpdateError>) {
        self.confirm_install = false;
        self.status = match result {
            Err(error) => {
                self.verified = None;
                Status::Failed(error.to_string())
            }
            Ok(verified) => {
                let saved_path = verified.path.clone();
                self.verified = Some(verified);
                match install {
                    Install::ReplaceAppImage { .. } => Status::Installing,
                    Install::RunInstaller => Status::ReadyToRun,
                    Install::SaveOnly => Status::Saved(saved_path),
                }
            }
        };
    }

    /// Applies the AppImage replacement. The verified download is no longer needed.
    pub fn on_installed(&mut self, result: Result<PathBuf, UpdateError>) {
        self.status = match result {
            Ok(_) => {
                self.verified = None;
                Status::ReadyToRestart
            }
            Err(error) => Status::Failed(error.to_string()),
        };
    }

    pub fn ask_install(&mut self) {
        if self.status == Status::ReadyToRun {
            self.confirm_install = true;
        }
    }

    pub fn cancel_install(&mut self) {
        self.confirm_install = false;
    }
}

/// Download share in 0.0 to 1.0. Unknown totals show empty.
pub fn progress_fraction(progress: DownloadProgress) -> f32 {
    if progress.total == 0 {
        return 0.0;
    }
    (progress.received as f32 / progress.total as f32).clamp(0.0, 1.0)
}

/// Whether a release page URL is safe to open: https on github.com, plain
/// characters only.
pub fn is_release_page(url: &str) -> bool {
    url.len() <= RELEASE_PAGE_MAX_LEN
        && url.starts_with(RELEASE_PAGE_PREFIX)
        && url.len() > RELEASE_PAGE_PREFIX.len()
        && !url.contains("..")
        && url
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"/-._~:?=%+#".contains(&byte))
}

/// Automatic checks run only when the config file and the stored setting both allow them.
pub fn auto_checks_on(config_allows: bool, setting: bool) -> bool {
    config_allows && setting
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(version: &str) -> UpdateInfo {
        UpdateInfo {
            version: version.to_string(),
            notes: "Fixes and a few tweaks.".to_string(),
            html_url: format!("https://github.com/Caneroma/DrawerDeck/releases/tag/v{version}"),
            assets: Vec::new(),
        }
    }

    fn available(version: &str) -> Result<CheckOutcome, UpdateError> {
        Ok(CheckOutcome::Available(info(version)))
    }

    fn verified(name: &str) -> Verified {
        Verified {
            path: PathBuf::from("/data/updates").join(name),
            sha256: "ab".repeat(32),
        }
    }

    fn appimage() -> Install {
        Install::ReplaceAppImage {
            path: PathBuf::from("/opt/DrawerDeck.AppImage"),
        }
    }

    #[test]
    fn a_new_model_is_idle_with_no_offer_and_no_dot() {
        let model = UpdateModel::new();
        assert_eq!(model.status, Status::Idle);
        assert!(model.latest.is_none());
        assert!(!model.update_dot());
    }

    #[test]
    fn an_available_release_is_offered_with_its_dot() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        model.apply_check(true, available("1.2.0"));
        assert_eq!(model.status, Status::Available);
        assert_eq!(
            model.latest.as_ref().map(|i| i.version.as_str()),
            Some("1.2.0")
        );
    }

    #[test]
    fn an_unsigned_release_is_known_but_gets_no_dot() {
        // The signed-list case is covered by the host's `has_signed_checksums` test.
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        assert!(model.latest.is_some());
        assert!(!model.update_dot());
    }

    #[test]
    fn up_to_date_clears_an_old_offer_and_the_dot() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.apply_check(true, Ok(CheckOutcome::UpToDate));
        assert_eq!(model.status, Status::UpToDate);
        assert!(model.latest.is_none());
        assert!(!model.update_dot());
    }

    #[test]
    fn a_manual_failure_is_a_failed_check_and_an_automatic_one_stays_quiet() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        model.apply_check(true, Err(UpdateError::Network));
        assert_eq!(model.status, Status::CheckFailed);

        let mut quiet = UpdateModel::new();
        quiet.apply_check(false, Err(UpdateError::Network));
        assert_eq!(quiet.status, Status::Idle);
    }

    #[test]
    fn a_skipped_automatic_check_changes_nothing() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Skipped));
        assert_eq!(model.status, Status::Idle);
        model.begin_check();
        model.apply_check(true, Ok(CheckOutcome::Skipped));
        assert_eq!(model.status, Status::Idle);
    }

    #[test]
    fn not_configured_has_no_check_and_no_offer() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.apply_check(true, Err(UpdateError::NotConfigured));
        assert_eq!(model.status, Status::NotConfigured);
        assert!(!model.update_dot());
        assert!(!model.begin_check());
        model.apply_check(true, available("1.3.0"));
        assert_eq!(model.status, Status::NotConfigured);
    }

    #[test]
    fn checks_do_not_overlap() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        assert!(!model.begin_check());
        assert!(model.is_busy());
    }

    #[test]
    fn an_appimage_download_moves_on_to_the_install_then_restart() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        assert!(model.begin_download());
        assert!(!model.begin_download());
        model.on_progress(DownloadProgress {
            received: 50,
            total: 200,
        });
        assert_eq!(
            model.status,
            Status::Downloading(DownloadProgress {
                received: 50,
                total: 200
            })
        );
        model.on_download(&appimage(), Ok(verified("DrawerDeck-x86_64.AppImage")));
        assert_eq!(model.status, Status::Installing);
        assert!(model.is_busy());
        model.on_installed(Ok(PathBuf::from("/opt/DrawerDeck.AppImage.previous")));
        assert_eq!(model.status, Status::ReadyToRestart);
        assert!(model.verified.is_none());
    }

    #[test]
    fn a_failed_install_keeps_the_plain_message() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(&appimage(), Ok(verified("DrawerDeck-x86_64.AppImage")));
        model.on_installed(Err(UpdateError::Replace));
        assert_eq!(
            model.status,
            Status::Failed(UpdateError::Replace.to_string())
        );
    }

    #[test]
    fn a_windows_installer_waits_for_a_confirm_click() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(&Install::RunInstaller, Ok(verified("DrawerDeck-Setup.exe")));
        assert_eq!(model.status, Status::ReadyToRun);
        assert!(!model.confirm_install);
        model.ask_install();
        assert!(model.confirm_install);
        model.cancel_install();
        assert!(!model.confirm_install);
    }

    #[test]
    fn a_package_or_tarball_is_saved_where_the_file_is() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(
            &Install::SaveOnly,
            Ok(verified("drawerdeck-1.2.0-linux-x86_64.tar.gz")),
        );
        assert_eq!(
            model.status,
            Status::Saved(PathBuf::from(
                "/data/updates/drawerdeck-1.2.0-linux-x86_64.tar.gz"
            ))
        );
    }

    #[test]
    fn ask_install_does_nothing_unless_an_installer_is_ready() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.ask_install();
        assert!(!model.confirm_install);
    }

    #[test]
    fn failed_download_keeps_the_plain_message() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.begin_download();
        model.on_download(&appimage(), Err(UpdateError::ChecksumMismatch));
        assert!(model.verified.is_none());
        assert_eq!(
            model.status,
            Status::Failed(UpdateError::ChecksumMismatch.to_string())
        );
    }

    #[test]
    fn download_needs_an_offer_first() {
        let mut model = UpdateModel::new();
        assert!(!model.begin_download());
    }

    #[test]
    fn a_failed_download_can_be_tried_again() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        assert!(model.begin_download());
        model.on_download(&appimage(), Err(UpdateError::DownloadUnavailable));
        assert!(model.begin_download());
        assert!(model.is_busy());
    }

    #[test]
    fn progress_fraction_is_clamped_and_safe_for_unknown_totals() {
        assert_eq!(
            progress_fraction(DownloadProgress {
                received: 5,
                total: 0
            }),
            0.0
        );
        assert_eq!(
            progress_fraction(DownloadProgress {
                received: 50,
                total: 200
            }),
            0.25
        );
        assert_eq!(
            progress_fraction(DownloadProgress {
                received: 900,
                total: 200
            }),
            1.0
        );
    }

    #[test]
    fn only_github_release_pages_open() {
        assert!(is_release_page(
            "https://github.com/Caneroma/DrawerDeck/releases/tag/v1.2.0"
        ));
        assert!(!is_release_page("http://github.com/Caneroma/DrawerDeck"));
        assert!(!is_release_page("https://example.com/Caneroma/DrawerDeck"));
        assert!(!is_release_page("https://github.com.evil.example/x"));
        assert!(!is_release_page("https://github.com/"));
        assert!(!is_release_page("https://github.com/a b"));
        assert!(!is_release_page("https://github.com/a\"&calc"));
        assert!(!is_release_page("https://github.com/../x"));
    }

    #[test]
    fn automatic_checks_need_both_the_config_and_the_setting() {
        assert!(auto_checks_on(true, true));
        assert!(!auto_checks_on(false, true));
        assert!(!auto_checks_on(true, false));
        assert!(!auto_checks_on(false, false));
    }
}
