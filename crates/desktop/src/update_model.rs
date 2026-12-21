//! Update state for the banner, the sidebar dot and the Updates section. Pure:
//! no egui types and no I/O. The window feeds it results and reads it back to draw.

use std::path::PathBuf;

use deck_host::update::{
    CheckOutcome, DownloadProgress, Install, UpdateError, UpdateInfo, Verified,
};

/// Where a release page may point. Only GitHub release pages are opened.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/";
const RELEASE_PAGE_MAX_LEN: usize = 300;
/// Lines of release notes the Updates section shows.
pub const NOTES_LINES: usize = 20;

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
    /// The verified AppImage is being put in place of the running one.
    Installing,
    /// The AppImage was replaced; restart to run the new version.
    ReadyToRestart,
    /// The Windows installer is downloaded; it runs only after a confirm click.
    ReadyToRun,
    /// Linux package or tarball: the file is saved here for the person to install.
    Saved(PathBuf),
    Failed(String),
}

/// What "Download" does for the release on this install.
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
    /// The newest release seen. Kept until a check says otherwise.
    pub latest: Option<UpdateInfo>,
    /// "Later" hides the banner until the next launch.
    pub dismissed: bool,
    /// The Windows installer's confirm line is showing.
    pub confirm_install: bool,
    /// When the last check ran (Unix seconds).
    pub last_checked_unix: Option<u64>,
    /// The version being downloaded or installed.
    pub target_version: Option<String>,
    /// The verified download waiting for its install step.
    pub verified: Option<Verified>,
}

impl UpdateModel {
    pub fn new() -> Self {
        Self::default()
    }

    /// The banner's release: only while an offer is waiting and not dismissed.
    pub fn banner(&self) -> Option<&UpdateInfo> {
        if self.dismissed || self.status != Status::Available {
            return None;
        }
        self.latest.as_ref()
    }

    /// The sidebar dot: a newer release with its signed checksum list is known.
    pub fn update_dot(&self) -> bool {
        self.status != Status::NotConfigured
            && self
                .latest
                .as_ref()
                .is_some_and(UpdateInfo::has_signed_checksums)
    }

    pub fn dismiss_banner(&mut self) {
        self.dismissed = true;
    }

    pub fn set_not_configured(&mut self) {
        self.status = Status::NotConfigured;
    }

    pub fn set_last_checked(&mut self, unix: Option<u64>) {
        self.last_checked_unix = unix;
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

    /// What the main button does: download when the release lists this
    /// install's file, otherwise open the release page.
    pub fn primary_action(has_file: bool) -> UpdateAction {
        if has_file {
            UpdateAction::Download
        } else {
            UpdateAction::OpenReleasePage
        }
    }

    /// The main button's words. A saved file is not installed by the window.
    pub fn primary_label(install: &Install, has_file: bool) -> &'static str {
        match (install, has_file) {
            (_, false) => "Download from GitHub",
            (Install::SaveOnly, true) => "Download",
            (_, true) => "Download and install",
        }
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

    /// The plain line under the check button, or `None` before any check.
    pub fn result_line(&self) -> Option<String> {
        let version = self.target_version.as_deref().unwrap_or_default();
        let offered = self.latest.as_ref().map(|info| info.version.as_str());
        match &self.status {
            Status::NotConfigured => Some(NOT_CONFIGURED_LINE.to_string()),
            Status::Idle => None,
            Status::Checking => Some("Checking for updates...".to_string()),
            Status::UpToDate => Some("You're up to date".to_string()),
            Status::Available => offered.map(|v| format!("Version {v} is available")),
            Status::Downloading(_) => Some(format!("Downloading version {version}...")),
            Status::Installing => Some(format!("Installing version {version}...")),
            Status::ReadyToRestart => Some(format!(
                "Version {version} is installed. Restart Open Deck to use it."
            )),
            Status::ReadyToRun => Some(format!(
                "Version {version} is downloaded. Install it when you are ready."
            )),
            Status::Saved(path) => Some(format!(
                "Version {version} was saved to {}. Install it from there, then restart Open Deck.",
                path.display()
            )),
            Status::Failed(message) => Some(message.clone()),
        }
    }
}

pub const NOT_CONFIGURED_LINE: &str = "Updates are not set up in this build yet.";

/// The banner's sentence for a release.
pub fn banner_title(info: &UpdateInfo) -> String {
    format!("Open Deck {} is available", info.version)
}

/// The first lines of the release notes, with trailing blank lines dropped.
pub fn notes_preview(notes: &str) -> String {
    let lines: Vec<&str> = notes.lines().take(NOTES_LINES).collect();
    lines.join("\n").trim_end().to_string()
}

/// "Last checked" for the Updates section, from a Unix time and the current one.
pub fn checked_line(last: Option<u64>, now: u64) -> String {
    let Some(last) = last else {
        return "Last checked: never".to_string();
    };
    let minutes = now.saturating_sub(last) / 60;
    let when = match minutes {
        0 => "just now".to_string(),
        1 => "1 minute ago".to_string(),
        2..=59 => format!("{minutes} minutes ago"),
        _ => match minutes / 60 {
            1 => "1 hour ago".to_string(),
            hours @ 2..=23 => format!("{hours} hours ago"),
            _ => match minutes / (60 * 24) {
                1 => "1 day ago".to_string(),
                days => format!("{days} days ago"),
            },
        },
    };
    format!("Last checked: {when}")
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

    fn verified(name: &str) -> Verified {
        Verified {
            path: PathBuf::from("/data/updates").join(name),
            sha256: "ab".repeat(32),
        }
    }

    fn appimage() -> Install {
        Install::ReplaceAppImage {
            path: PathBuf::from("/opt/DeckHost.AppImage"),
        }
    }

    #[test]
    fn a_new_model_is_idle_with_no_banner_and_no_dot() {
        let model = UpdateModel::new();
        assert_eq!(model.status, Status::Idle);
        assert!(model.banner().is_none());
        assert!(!model.update_dot());
        assert!(model.result_line().is_none());
    }

    #[test]
    fn an_available_release_shows_the_banner() {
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
        assert!(model.banner().is_none());
        assert!(model.latest.is_none());
        assert_eq!(model.result_line().as_deref(), Some("You're up to date"));
    }

    #[test]
    fn later_hides_the_banner_and_keeps_the_offer() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.dismiss_banner();
        assert!(model.banner().is_none());
        assert_eq!(model.status, Status::Available);
        assert!(model.latest.is_some());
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
    fn not_configured_is_calm_text_with_no_banner_and_no_check() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        model.apply_check(true, Err(UpdateError::NotConfigured));
        assert_eq!(model.status, Status::NotConfigured);
        assert!(model.banner().is_none());
        assert!(!model.update_dot());
        assert_eq!(
            model.result_line().as_deref(),
            Some("Updates are not set up in this build yet.")
        );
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
        model.on_download(&appimage(), Ok(verified("DeckHost-x86_64.AppImage")));
        assert_eq!(model.status, Status::Installing);
        assert!(model.is_busy());
        assert_eq!(
            model.result_line().as_deref(),
            Some("Installing version 1.2.0...")
        );
        model.on_installed(Ok(PathBuf::from("/opt/DeckHost.AppImage.previous")));
        assert_eq!(model.status, Status::ReadyToRestart);
        assert!(model.verified.is_none());
        assert_eq!(
            model.result_line().as_deref(),
            Some("Version 1.2.0 is installed. Restart Open Deck to use it.")
        );
    }

    #[test]
    fn a_failed_install_keeps_the_plain_message() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(&appimage(), Ok(verified("DeckHost-x86_64.AppImage")));
        model.on_installed(Err(UpdateError::Replace));
        assert_eq!(
            model.result_line().as_deref(),
            Some("The new version could not be put in place, so the current version was kept.")
        );
    }

    #[test]
    fn a_windows_installer_waits_for_a_confirm_click() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(&Install::RunInstaller, Ok(verified("DeckHost-Setup.exe")));
        assert_eq!(model.status, Status::ReadyToRun);
        assert!(!model.confirm_install);
        model.ask_install();
        assert!(model.confirm_install);
        model.cancel_install();
        assert!(!model.confirm_install);
    }

    #[test]
    fn a_package_or_tarball_is_saved_with_a_line_saying_where() {
        let mut model = UpdateModel::new();
        model.apply_check(false, Ok(CheckOutcome::Available(info("1.2.0"))));
        model.begin_download();
        model.on_download(
            &Install::SaveOnly,
            Ok(verified("deck-host-1.2.0-linux-x86_64.tar.gz")),
        );
        assert_eq!(
            model.status,
            Status::Saved(PathBuf::from(
                "/data/updates/deck-host-1.2.0-linux-x86_64.tar.gz"
            ))
        );
        assert_eq!(
            model.result_line().as_deref(),
            Some(
                "Version 1.2.0 was saved to /data/updates/deck-host-1.2.0-linux-x86_64.tar.gz. Install it from there, then restart Open Deck."
            )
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
    fn a_failed_download_can_be_tried_again() {
        let mut model = UpdateModel::new();
        model.apply_check(false, available("1.2.0"));
        assert!(model.begin_download());
        model.on_download(&appimage(), Err(UpdateError::DownloadUnavailable));
        assert!(model.begin_download());
        assert!(model.is_busy());
    }

    #[test]
    fn primary_action_and_label_depend_on_the_file_and_the_install() {
        assert_eq!(UpdateModel::primary_action(true), UpdateAction::Download);
        assert_eq!(
            UpdateModel::primary_action(false),
            UpdateAction::OpenReleasePage
        );
        assert_eq!(
            UpdateModel::primary_label(&appimage(), true),
            "Download and install"
        );
        assert_eq!(
            UpdateModel::primary_label(&Install::RunInstaller, true),
            "Download and install"
        );
        assert_eq!(
            UpdateModel::primary_label(&Install::SaveOnly, true),
            "Download"
        );
        assert_eq!(
            UpdateModel::primary_label(&Install::SaveOnly, false),
            "Download from GitHub"
        );
    }

    #[test]
    fn notes_preview_keeps_twenty_lines() {
        let notes: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let preview = notes_preview(&notes);
        assert_eq!(preview.lines().count(), NOTES_LINES);
        assert!(preview.starts_with("line 1\n"));
        assert!(preview.ends_with("line 20"));
        assert_eq!(notes_preview("one\n\n\n"), "one");
        assert_eq!(notes_preview(""), "");
    }

    #[test]
    fn checked_line_reads_plainly() {
        let now = 1_000_000;
        assert_eq!(checked_line(None, now), "Last checked: never");
        assert_eq!(checked_line(Some(now), now), "Last checked: just now");
        assert_eq!(checked_line(Some(now + 90), now), "Last checked: just now");
        assert_eq!(
            checked_line(Some(now - 60), now),
            "Last checked: 1 minute ago"
        );
        assert_eq!(
            checked_line(Some(now - 5 * 60), now),
            "Last checked: 5 minutes ago"
        );
        assert_eq!(
            checked_line(Some(now - 3600), now),
            "Last checked: 1 hour ago"
        );
        assert_eq!(
            checked_line(Some(now - 5 * 3600), now),
            "Last checked: 5 hours ago"
        );
        assert_eq!(
            checked_line(Some(now - 86400), now),
            "Last checked: 1 day ago"
        );
        assert_eq!(
            checked_line(Some(now - 3 * 86400), now),
            "Last checked: 3 days ago"
        );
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
