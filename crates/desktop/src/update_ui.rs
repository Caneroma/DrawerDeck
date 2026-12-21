//! The update banner above the page, and the glue between the window and the
//! update worker. The Updates section is drawn in `updates_section.rs`. Nothing
//! here installs anything without a click: "Download and install" starts the
//! download, an AppImage swap follows that same click, and a Windows installer
//! runs only after its own confirm click.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Align, CornerRadius, Layout, Margin, RichText, vec2};

use deck_host::config::HostConfig;
use deck_host::update::{
    Install, UpdateChecker, UpdateError, Verified, detect_install, last_check_unix, recheck,
};

use crate::app::DeckApp;
use crate::sections::Section;
use crate::theme;
use crate::update_model::{
    Status, UpdateAction, UpdateModel, auto_checks_on, banner_title, is_release_page,
};
use crate::update_worker::{Command as WorkerCommand, Event, UpdateWorker};
use crate::widgets::{Tone, pill_button};

const BANNER_RADIUS: u8 = 16;
const BUTTON_HEIGHT: f32 = 40.0;

/// What a click on the banner or the Updates section asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    Check,
    SetAutoCheck(bool),
    /// Download the offered file (and install it, where this install can).
    Download,
    Later,
    OpenUpdates,
    Restart,
    AskInstall,
    CancelInstall,
    RunInstaller,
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
    /// Read by the worker before each automatic check.
    auto: Arc<AtomicBool>,
    /// The `[update]` setting in config.toml.
    config_allows: bool,
    /// How this install takes a verified file. Fixed at start-up.
    pub install: Install,
}

impl UpdateUi {
    pub fn new(data_dir: &Path, setting: bool) -> Self {
        let config_allows = config_allows_checks(data_dir);
        let auto = Arc::new(AtomicBool::new(auto_checks_on(config_allows, setting)));
        let worker = UpdateWorker::spawn(data_dir.to_path_buf(), Arc::clone(&auto));
        let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
        let install = detect_install(cfg!(windows), appimage.as_deref());
        let mut ui = Self {
            model: UpdateModel::new(),
            data_dir: data_dir.to_path_buf(),
            worker,
            auto,
            config_allows,
            install,
        };
        ui.model.set_last_checked(last_check_unix(data_dir));
        // A placeholder signing key still reads releases, but nothing can be
        // verified, so the window says so calmly and offers no banner.
        let configured = UpdateChecker::new(data_dir).map_or(true, |c| c.is_configured());
        if !configured {
            ui.model.set_not_configured();
        }
        ui.apply_fake_offer();
        ui
    }

    /// Test-only: `OPEN_DECK_UPDATE_FAKE=1.2.0` in a debug build offers that
    /// version without a network request, so the banner can be screenshot.
    /// Release builds ignore the variable.
    fn apply_fake_offer(&mut self) {
        #[cfg(debug_assertions)]
        if let Some(version) = std::env::var("OPEN_DECK_UPDATE_FAKE")
            .ok()
            .filter(|value| !value.trim().is_empty())
        {
            self.model.latest = Some(deck_host::update::UpdateInfo {
                html_url: format!("https://github.com/Caneroma/deck/releases/tag/v{version}"),
                version,
                notes: "Fixes the pairing list and makes the window quieter.".to_string(),
                assets: Vec::new(),
            });
            self.model.status = Status::Available;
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
                Event::Checked { manual, result } => {
                    self.model.apply_check(manual, result);
                    self.model.set_last_checked(last_check_unix(&self.data_dir));
                }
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

    /// Sets the automatic-check switch for the worker. Config can still turn it off.
    pub fn set_auto(&self, on: bool) {
        self.auto
            .store(auto_checks_on(self.config_allows, on), Ordering::Relaxed);
    }

    pub fn config_allows(&self) -> bool {
        self.config_allows
    }

    /// True when the offered release lists the file this install takes.
    pub fn has_file(&self) -> bool {
        self.model
            .latest
            .as_ref()
            .is_some_and(|info| info.install_asset(&self.install).is_some())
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
            None => {
                self.model.status = Status::Failed("Couldn't start update checks.".to_string());
            }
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
    /// Handles a banner or section click. Starting another process or closing
    /// the window happens here, after the click.
    pub(crate) fn update_action(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::Check => self.updates.check(),
            UiAction::SetAutoCheck(on) => {
                self.settings.set_auto_update_check(on);
                self.updates.set_auto(on);
            }
            UiAction::Download => match UpdateModel::primary_action(self.updates.has_file()) {
                UpdateAction::Download => self.updates.download(),
                UpdateAction::OpenReleasePage => {
                    if let Some(info) = &self.updates.model.latest
                        && !open_release_page(&info.html_url)
                    {
                        self.updates.model.status = Status::Failed(
                            "Couldn't open the browser. Open the release page on GitHub yourself."
                                .to_string(),
                        );
                    }
                }
            },
            UiAction::Later => self.updates.model.dismiss_banner(),
            UiAction::OpenUpdates => self.select_section(Section::Updates),
            UiAction::AskInstall => self.updates.model.ask_install(),
            UiAction::CancelInstall => self.updates.model.cancel_install(),
            UiAction::Restart => self.restart_into_new_app(ctx),
            UiAction::RunInstaller => self.run_installer(ctx),
        }
    }

    /// AppImage: start the new file, then exit this one. The host stops first so
    /// the new one can take the port. If the start fails, the host comes back.
    fn restart_into_new_app(&mut self, ctx: &egui::Context) {
        let Some(path) = self.updates.replaced_app() else {
            return;
        };
        self.shutdown_host();
        if start_detached(&path, &[]) {
            self.request_quit(ctx);
        } else {
            self.restart_host();
            self.updates.model.status = Status::Failed(
                "Couldn't restart Open Deck. Start it again from the new file.".to_string(),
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

    /// The banner above the page, in every section. Returns a click, if any.
    pub(crate) fn update_banner(&mut self, ui: &mut egui::Ui) -> Option<UiAction> {
        let info = self.updates.model.banner()?.clone();
        let mut picked = None;
        egui::Frame::NONE
            .fill(theme::raised())
            .stroke(egui::Stroke::new(1.0, theme::line()))
            .corner_radius(CornerRadius::same(BANNER_RADIUS))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    ui.label(
                        RichText::new(banner_title(&info))
                            .font(theme::display_medium(18.0))
                            .color(theme::text()),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if pill_button(ui, "Later", Tone::Quiet, vec2(96.0, BUTTON_HEIGHT))
                            .clicked()
                        {
                            picked = Some(UiAction::Later);
                        }
                        if pill_button(ui, "View update", Tone::Primary, vec2(132.0, BUTTON_HEIGHT))
                            .clicked()
                        {
                            picked = Some(UiAction::OpenUpdates);
                        }
                    });
                });
            });
        ui.add_space(16.0);
        picked
    }

    /// The banner hook at the top of the page. Called every frame in every section.
    pub(crate) fn show_update_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if let Some(action) = self.update_banner(ui) {
            self.update_action(ctx, action);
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
    fn a_check_against_a_release_server_shows_the_banner_until_later() {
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

        assert_eq!(
            model.banner().map(banner_title),
            Some("Open Deck 9.0.0 is available".to_string())
        );
        assert_eq!(
            model.result_line().as_deref(),
            Some("Version 9.0.0 is available")
        );
        model.dismiss_banner();
        assert!(model.banner().is_none());
        assert!(model.latest.is_some());
    }
}
