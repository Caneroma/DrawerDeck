//! The glue between the window and the update worker: what the Settings row and
//! the notice bar ask for (`update_words.rs`). Nothing here installs anything
//! without a click: Install starts the download, an AppImage swap follows that
//! same click, and a Windows installer runs only after its own confirm click.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use eframe::egui;

use deck_host::config::HostConfig;
use deck_host::update::{
    Install, UpdateChecker, UpdateError, Verified, Version, detect_install, recheck,
};

use crate::app::DeckApp;
use crate::update_model::{Status, UpdateModel, auto_checks_on, is_release_page};
use crate::update_words::{self, BarView, MenuView, RowView};
use crate::update_worker::{Command as WorkerCommand, Event, UpdateWorker};

/// What a press on the Settings row or on the notice bar asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// A manual check for a newer version.
    Check,
    /// Download the offered file (and install it, where this install can).
    Download,
    /// Open the release page in the browser.
    OpenPage,
    Restart,
    AskInstall,
    CancelInstall,
    RunInstaller,
    /// Opens the list of this version and the one before ("What is new").
    WhatsNew,
}

/// Reads the `[update]` section of `config.toml` without creating the file.
/// A missing or unreadable file allows checks, as the host does by default.
pub fn config_allows_checks(data_dir: &Path) -> bool {
    std::fs::read_to_string(data_dir.join("config.toml"))
        .ok()
        .and_then(|text| HostConfig::from_toml(&text).ok())
        .is_none_or(|config| config.update.check)
}

pub struct UpdateUi {
    pub model: UpdateModel,
    data_dir: PathBuf,
    worker: Option<UpdateWorker>,
    /// How this install takes a verified file. Fixed at start-up.
    pub install: Install,
    /// Debug builds only: whether the pretended release has this install's file.
    #[cfg(debug_assertions)]
    fake_has_file: Option<bool>,
}

impl UpdateUi {
    /// `setting` is the stored "check automatically" value; the config file can still turn checks off.
    pub fn new(data_dir: &Path, setting: bool) -> Self {
        // The worker reads this before each automatic check.
        let auto = Arc::new(AtomicBool::new(auto_checks_on(
            config_allows_checks(data_dir),
            setting,
        )));
        let worker = UpdateWorker::spawn(data_dir.to_path_buf(), auto);
        let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
        let install = detect_install(cfg!(windows), appimage.as_deref());
        let mut ui = Self {
            model: UpdateModel::new(),
            data_dir: data_dir.to_path_buf(),
            worker,
            install,
            #[cfg(debug_assertions)]
            fake_has_file: None,
        };
        // A placeholder signing key still reads releases, but nothing can be
        // verified, so the window says so calmly and offers no update.
        let configured = UpdateChecker::new(data_dir).map_or(true, |c| c.is_configured());
        if !configured {
            ui.model.set_not_configured();
        }
        ui.apply_fake_offer();
        ui
    }

    /// Test-only: in a debug build `OPEN_DECK_UPDATE_FAKE` pretends a state without a
    /// network request, so the Settings row and the notice can be looked at. The value
    /// is `VERSION` and optional `:` parts: `file` (the release lists this install's
    /// file), `appimage` (this install replaces an AppImage), then one of `loading`,
    /// `restart`, `failed`, `checkfailed`, `uptodate`.
    /// Without a part the release is offered. Release builds ignore the variable.
    fn apply_fake_offer(&mut self) {
        #[cfg(debug_assertions)]
        if let Some(value) = std::env::var("OPEN_DECK_UPDATE_FAKE")
            .ok()
            .filter(|value| !value.trim().is_empty())
        {
            let mut parts = value.split(':').map(str::trim);
            let version = parts.next().unwrap_or_default().to_string();
            let parts: Vec<String> = parts.map(str::to_string).collect();
            let has = |word: &str| parts.iter().any(|part| part == word);
            self.fake_has_file = Some(has("file"));
            if has("appimage") {
                self.install = Install::ReplaceAppImage {
                    path: PathBuf::from("/tmp/DrawerDeck-fake.AppImage"),
                };
            }
            self.model.latest = Some(deck_host::update::UpdateInfo {
                html_url: format!("https://github.com/Caneroma/DrawerDeck/releases/tag/v{version}"),
                version: version.clone(),
                notes: "Fixes the pairing list and makes the window quieter.".to_string(),
                assets: Vec::new(),
            });
            self.model.target_version = Some(version);
            self.model.status = if has("loading") {
                Status::Downloading(deck_host::update::DownloadProgress {
                    received: 6_000_000,
                    total: 11_000_000,
                })
            } else if has("restart") {
                Status::ReadyToRestart
            } else if has("failed") {
                Status::Failed(
                    "Couldn't reach the update server. Check the connection and try again."
                        .to_string(),
                )
            } else if has("checkfailed") {
                Status::CheckFailed
            } else if has("uptodate") {
                self.model.latest = None;
                Status::UpToDate
            } else {
                Status::Available
            };
        }
    }

    /// Applies what the worker reported since the last frame.
    pub fn poll(&mut self) {
        let events = match &self.worker {
            Some(worker) => worker.drain(),
            None => return,
        };
        for event in events {
            match event {
                Event::Checked { manual, result } => self.model.apply_check(manual, result),
                Event::Progress(progress) => self.model.on_progress(progress),
                Event::Downloaded(result) => {
                    self.model.on_download(&self.install, result);
                    if self.model.status == Status::Installing {
                        self.start_install();
                    }
                }
                Event::Installed(result) => self.model.on_installed(result),
            }
        }
    }

    /// True when the offered release lists the file this install takes.
    pub fn has_file(&self) -> bool {
        #[cfg(debug_assertions)]
        if let Some(fake) = self.fake_has_file {
            return fake;
        }
        self.model
            .latest
            .as_ref()
            .is_some_and(|info| info.install_asset(&self.install).is_some())
    }

    /// The Settings row for the update, as its words and buttons stand now.
    pub fn settings_row(&self) -> RowView {
        update_words::row(
            &self.model,
            &self.install,
            self.has_file(),
            &Version::current().to_string(),
        )
    }

    /// What the side menu says above Quit, from the same state as the Settings row.
    pub fn menu(&self) -> MenuView {
        update_words::menu(
            &self.model,
            &self.install,
            self.has_file(),
            &Version::current().to_string(),
        )
    }

    /// The notice bar for the update, when its state has one.
    pub fn bar(&self) -> Option<BarView> {
        update_words::bar(&self.model, &self.install, self.has_file())
    }

    /// The AppImage path to restart into, when this install replaces one.
    pub fn replaced_app(&self) -> Option<PathBuf> {
        match &self.install {
            Install::ReplaceAppImage { path } => Some(path.clone()),
            _ => None,
        }
    }

    /// Starts a manual check, unless one is already running.
    pub fn check(&mut self) {
        if !self.model.begin_check() {
            return;
        }
        match &self.worker {
            Some(worker) => worker.send(WorkerCommand::CheckNow),
            None => self.model.status = Status::CheckFailed,
        }
    }

    /// Starts the download of the offered file into the updates folder.
    pub fn download(&mut self) {
        let Some(info) = self.model.latest.clone() else {
            return;
        };
        let Some(asset) = info
            .install_asset(&self.install)
            .map(|asset| asset.name.clone())
        else {
            return;
        };
        if !self.model.begin_download() {
            return;
        }
        let updates_dir = self.data_dir.join("updates");
        if let Err(error) = std::fs::create_dir_all(&updates_dir) {
            tracing::debug!(%error, "update folder could not be created");
            self.model
                .on_download(&self.install, Err(UpdateError::Save));
            return;
        }
        let target = updates_dir.join(&asset);
        match &self.worker {
            Some(worker) => worker.send(WorkerCommand::Download {
                info,
                asset,
                target,
            }),
            None => self
                .model
                .on_download(&self.install, Err(UpdateError::Internal)),
        }
    }

    /// Puts the verified AppImage in place of the running one, on the worker.
    fn start_install(&mut self) {
        let Some(appimage) = self.replaced_app() else {
            return;
        };
        let Some(verified) = self.model.verified.clone() else {
            self.model.on_installed(Err(UpdateError::Replace));
            return;
        };
        match &self.worker {
            Some(worker) => worker.send(WorkerCommand::InstallAppImage { verified, appimage }),
            None => self.model.on_installed(Err(UpdateError::Internal)),
        }
    }

    /// The verified file waiting for the Windows confirm click, with its version.
    pub fn installer(&self) -> Option<(Verified, String)> {
        let verified = self.model.verified.clone()?;
        let version = self.model.target_version.clone().unwrap_or_default();
        Some((verified, version))
    }
}

/// Opens a GitHub release page in the system browser. The URL is checked first
/// and is passed as one argument, never through a shell.
pub fn open_release_page(url: &str) -> bool {
    if !is_release_page(url) {
        return false;
    }
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    } else {
        let mut command = Command::new("xdg-open");
        command.arg(url);
        command
    };
    // No console window for the `cmd` that starts the browser on Windows.
    deck_host::process_tree::quiet(&mut command);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

/// Starts a file on its own, detached. No shell and no arguments beyond the path.
pub fn start_detached(path: &Path, args: &[std::ffi::OsString]) -> bool {
    Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

impl DeckApp {
    /// Handles a press on the Settings row or the notice bar. Starting another
    /// process or closing the window happens here, after the press.
    pub(crate) fn update_action(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::Check => self.updates.check(),
            UiAction::Download => self.updates.download(),
            UiAction::OpenPage => {
                if let Some(info) = &self.updates.model.latest
                    && !open_release_page(&info.html_url)
                {
                    self.updates.model.status = Status::OpenFailed(
                        "Couldn't open the browser. Open the release page on GitHub yourself."
                            .to_string(),
                    );
                }
            }
            UiAction::AskInstall => self.updates.model.ask_install(),
            UiAction::CancelInstall => self.updates.model.cancel_install(),
            UiAction::Restart => self.restart_into_new_app(ctx),
            UiAction::RunInstaller => self.run_installer(ctx),
            UiAction::WhatsNew => self.open_whats_new_from_settings(),
        }
    }

    /// AppImage: start the new file, then exit this one. The host stops first so
    /// the new one can take the port. If the start fails, the host comes back.
    fn restart_into_new_app(&mut self, ctx: &egui::Context) {
        let Some(path) = self.updates.replaced_app() else {
            return;
        };
        self.shutdown_host();
        // Or the new copy would hand itself over to this one and end.
        self.shell.release_name();
        if start_detached(&path, &[]) {
            self.request_quit(ctx);
        } else {
            self.shell.claim_name();
            self.restart_host();
            self.updates.model.status = Status::Failed(
                "Couldn't restart DrawerDeck. Start it again from the new file.".to_string(),
            );
        }
    }

    /// Windows: check the installer's hash again, run it after the confirm
    /// click, then close.
    fn run_installer(&mut self, ctx: &egui::Context) {
        let Some((verified, version)) = self.updates.installer() else {
            return;
        };
        self.updates.model.confirm_install = false;
        let expected = Install::RunInstaller.asset_name(&version);
        if let Err(error) = recheck(&verified, &expected) {
            self.updates.model.status = Status::Failed(error.to_string());
            return;
        }
        if start_detached(&verified.path, &[]) {
            self.request_quit(ctx);
        } else {
            self.updates.model.status = Status::Failed(
                "Couldn't start the installer. Run it from the updates folder in your data folder."
                    .to_string(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_file_with_update_check_off_turns_checks_off() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(config_allows_checks(dir.path()));
        std::fs::write(dir.path().join("config.toml"), "[update]\ncheck = false\n").expect("write");
        assert!(!config_allows_checks(dir.path()));
        std::fs::write(dir.path().join("config.toml"), "this is not toml = [").expect("write");
        assert!(config_allows_checks(dir.path()));
    }

    #[test]
    fn reading_the_config_does_not_create_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(config_allows_checks(dir.path()));
        assert!(!dir.path().join("config.toml").exists());
    }

    #[test]
    fn release_page_opener_refuses_other_hosts_without_starting_anything() {
        assert!(!open_release_page("https://example.com/evil"));
        assert!(!open_release_page("https://github.com/a\"&calc"));
    }

    /// Serves one HTTP answer with `body` on a loopback port, the way the
    /// release API would. Returns the base address.
    fn fake_release_server(body: &'static str) -> String {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = listener.local_addr().expect("address");
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{address}")
    }

    #[test]
    fn a_check_against_a_release_server_offers_the_newer_version() {
        use deck_host::update::{CheckMode, UpdateChecker};
        let base = fake_release_server(
            r#"{"tag_name":"v9.0.0","body":"Better lists.","draft":false,"prerelease":false,"assets":[]}"#,
        );
        let dir = tempfile::tempdir().expect("temp dir");
        let checker = UpdateChecker::with_test_endpoints(dir.path(), &base, "").expect("checker");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let mut model = UpdateModel::new();
        assert!(model.begin_check());
        let result = runtime.block_on(checker.check(CheckMode::Manual));
        model.apply_check(true, result);

        assert_eq!(model.status, Status::Available);
        assert_eq!(
            model.latest.as_ref().map(|info| info.version.as_str()),
            Some("9.0.0")
        );
    }
}
