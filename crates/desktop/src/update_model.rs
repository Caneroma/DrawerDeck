//! Update state for the banner and the Settings "Updates" group. Pure: no egui
//! types and no I/O. The window feeds it results and reads it back to draw.

use std::path::PathBuf;

use deck_host::update::{CheckOutcome, DownloadProgress, UpdateError, UpdateInfo};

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
    /// A newer release is in `UpdateModel::latest`.
    Available,
    Downloading(DownloadProgress),
    /// An AppImage replaced itself with the new version; restart on click.
    ReadyToRestart,
    /// The Windows installer is downloaded; it runs only after a confirm click.
    ReadyToRun,
    Failed(String),
}

/// What "Update" does for the release on this install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    /// Download the verified file for this install.
    Download,
    /// Open the release page in the browser.
    OpenReleasePage,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateModel {
    pub status: Status,
    /// The newest release seen, kept while the banner or the group needs it.
    pub latest: Option<UpdateInfo>,
    /// "Remind me later" hides the banner until the next launch.
    pub dismissed: bool,
    /// The "What's new" notes are open.
    pub notes_open: bool,
    /// The Windows installer's confirm line is showing.
    pub confirm_install: bool,
}

impl UpdateModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// The banner's release, when there is one to show.
    pub fn banner(&self) -> Option<&UpdateInfo> {
        if self.dismissed || self.status == Status::NotConfigured {
            return None;
        }
        self.latest.as_ref()
    }

    pub fn dismiss_banner(&mut self) {
        self.dismissed = true;
    }

    pub fn set_not_configured(&mut self) {
        self.status = Status::NotConfigured;
    }

    /// Whether a check is running or a download is in progress.
    pub fn is_busy(&self) -> bool {
        matches!(self.status, Status::Checking | Status::Downloading(_))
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
    /// ones show the plain error sentence.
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
            Err(error) => {
                if manual {
                    self.status = Status::Failed(error.to_string());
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
                | Status::Failed(_)
        )
    }

    /// The action the main button performs for this install.
    pub fn primary_action(has_installer: bool) -> UpdateAction {
        if has_installer {
            UpdateAction::Download
        } else {
            UpdateAction::OpenReleasePage
        }
    }

    /// Starts a download of the offered release. Returns false when none is offered.
    pub fn begin_download(&mut self) -> bool {
        if self.status != Status::Available || self.latest.is_none() {
            return false;
        }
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

    /// Applies a finished download. `replaces_app` is true for an AppImage,
    /// which then offers a restart; otherwise the file is an installer to run.
    pub fn on_download(&mut self, replaces_app: bool, result: Result<PathBuf, UpdateError>) {
        self.confirm_install = false;
        self.status = match result {
            Ok(_) if replaces_app => Status::ReadyToRestart,
            Ok(_) => Status::ReadyToRun,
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

    pub fn toggle_notes(&mut self) {
        self.notes_open = !self.notes_open;
    }

    /// The plain line under the check button, or `None` before any check.
    pub fn result_line(&self) -> Option<String> {
        let version = self.latest.as_ref().map(|info| info.version.as_str());
        match &self.status {
            Status::NotConfigured => Some(NOT_CONFIGURED_LINE.to_string()),
            Status::Idle => None,
            Status::Checking => Some("Checking for updates...".to_string()),
            Status::UpToDate => Some("You're up to date".to_string()),
            Status::Available => version.map(|v| format!("Version {v} is available")),
            Status::Downloading(_) => version.map(|v| format!("Downloading version {v}...")),
            Status::ReadyToRestart => {
                version.map(|v| format!("Version {v} is ready. Restart Open Deck to use it."))
            }
            Status::ReadyToRun => version
                .map(|v| format!("Version {v} is downloaded. Install it when you are ready.")),
            Status::Failed(message) => Some(message.clone()),
        }
    }
}

pub const NOT_CONFIGURED_LINE: &str = "Updates aren't set up in this build";

/// The banner's sentence for a release.
pub fn banner_title(info: &UpdateInfo) -> String {
    format!("Open Deck {} is available", info.version)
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

/// Automatic checks run only when the config file and the window setting both allow them.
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
            html_url: format!("https://github.com/Caneroma/deck/releases/tag/v{version}"),
            assets: Vec::new(),
        }
    }

    fn available(version: &str) -> Result<CheckOutcome, UpdateError> {
        Ok(CheckOutcome::Available(info(version)))
    }

    #[test]
    fn a_new_model_is_idle_with_no_banner() {
        let model = UpdateModel::new();
        assert_eq!(model.status, Status::Idle);
        assert!(model.banner().is_none());
        assert!(model.result_line().is_none());
    }

    #[test]
    fn an_available_release_shows_the_banner_and_its_line() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        model.apply_check(true, available("1.2.0"));
        assert_eq!(model.status, Status::Available);
        assert_eq!(model.banner().map(|i| i.version.as_str()), Some("1.2.0"));
        assert_eq!(
            model.result_line().as_deref(),
            Some("Version 1.2.0 is available")
        );
        assert_eq!(
            banner_title(model.banner().expect("banner")),
            "Open Deck 1.2.0 is available"
        );
    }

    #[test]
    fn up_to_date_clears_an_old_offer() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.apply_check(true, Ok(CheckOutcome::UpToDate));
        assert_eq!(model.status, Status::UpToDate);
        assert!(model.banner().is_none());
        assert_eq!(model.result_line().as_deref(), Some("You're up to date"));
    }

    #[test]
    fn later_hides_the_banner_but_keeps_the_offer() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.dismiss_banner();
        assert!(model.banner().is_none());
        assert_eq!(
            model.latest.as_ref().map(|i| i.version.as_str()),
            Some("1.2.0")
        );
        assert_eq!(model.status, Status::Available);
    }

    #[test]
    fn manual_failure_shows_the_plain_sentence_and_auto_failure_stays_quiet() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        model.apply_check(true, Err(UpdateError::Network));
        assert_eq!(
            model.result_line().as_deref(),
            Some("Couldn't reach the update server. Check the connection and try again.")
        );

        let mut quiet = UpdateModel::new();
        quiet.apply_check(false, Err(UpdateError::Network));
        assert_eq!(quiet.status, Status::Idle);
        assert!(quiet.result_line().is_none());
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
    fn not_configured_shows_plain_words_and_no_banner() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.apply_check(true, Err(UpdateError::NotConfigured));
        assert_eq!(model.status, Status::NotConfigured);
        assert!(model.banner().is_none());
        assert_eq!(model.result_line().as_deref(), Some(NOT_CONFIGURED_LINE));
        assert!(!model.begin_check());
        model.apply_check(true, available("1.3.0"));
        assert_eq!(model.status, Status::NotConfigured);
        assert!(model.banner().is_none());
    }

    #[test]
    fn checks_do_not_overlap() {
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        assert!(!model.begin_check());
        assert!(model.is_busy());
    }

    #[test]
    fn download_progress_and_completion_for_an_appimage() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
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
        model.on_download(true, Ok(PathBuf::from("/x/DeckHost-x86_64.AppImage")));
        assert_eq!(model.status, Status::ReadyToRestart);
        assert_eq!(
            model.result_line().as_deref(),
            Some("Version 1.2.0 is ready. Restart Open Deck to use it.")
        );
    }

    #[test]
    fn a_windows_installer_waits_for_a_confirm_click() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.begin_download();
        model.on_download(false, Ok(PathBuf::from("/d/DeckHost-Setup.exe")));
        assert_eq!(model.status, Status::ReadyToRun);
        assert!(!model.confirm_install);
        model.ask_install();
        assert!(model.confirm_install);
        model.cancel_install();
        assert!(!model.confirm_install);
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
        model.on_download(true, Err(UpdateError::ChecksumMismatch));
        assert_eq!(
            model.result_line().as_deref(),
            Some("The download does not match the signed checksum, so nothing was installed.")
        );
    }

    #[test]
    fn download_needs_an_offer_first() {
        let mut model = UpdateModel::new();
        assert!(!model.begin_download());
    }

    #[test]
    fn primary_action_depends_on_the_installer_for_this_install() {
        assert_eq!(UpdateModel::primary_action(true), UpdateAction::Download);
        assert_eq!(
            UpdateModel::primary_action(false),
            UpdateAction::OpenReleasePage
        );
    }

    #[test]
    fn notes_toggle() {
        let mut model = UpdateModel::new();
        model.toggle_notes();
        assert!(model.notes_open);
        model.toggle_notes();
        assert!(!model.notes_open);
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
            "https://github.com/Caneroma/deck/releases/tag/v1.2.0"
        ));
        assert!(!is_release_page("http://github.com/Caneroma/deck"));
        assert!(!is_release_page("https://example.com/Caneroma/deck"));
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
