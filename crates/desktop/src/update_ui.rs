//! The update banner above the page and the Settings "Updates" group. Draws
//! from `update_model` and turns clicks into actions. Nothing here installs
//! anything: a download only runs after a click, and the installer or restarted
//! AppImage only starts after its own click.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::{self, Align, CornerRadius, Layout, Margin, RichText, vec2};

use deck_host::config::HostConfig;
use deck_host::update::{UpdateChecker, UpdateInfo, Version};

use crate::app::DeckApp;
use crate::sections::Section;
use crate::switch::switch_row;
use crate::theme::{self, body, danger, muted, warning};
use crate::update_model::{
    self, UpdateAction, UpdateModel, auto_checks_on, banner_title, is_release_page,
    progress_fraction,
};
use crate::update_worker::{Command as WorkerCommand, Event, UpdateWorker};
use crate::widgets::{Tone, card, pill_button, section_title, well_text};

const BANNER_RADIUS: u8 = 16;
const BUTTON_HEIGHT: f32 = 40.0;
const ROW_GAP: f32 = 14.0;

/// What a click on the banner or the group asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UiAction {
    Check,
    SetAutoCheck(bool),
    Update,
    Later,
    WhatsNew,
    ToggleNotes,
    Restart,
    AskInstall,
    CancelInstall,
    RunInstaller,
}

/// Where an available release's file goes on this install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub asset: String,
    pub target: PathBuf,
    /// True for an AppImage, which replaces the running file and restarts.
    pub replaces_app: bool,
}

/// The file this install can take over, if the release has one.
pub fn plan_for(data_dir: &Path, info: &UpdateInfo) -> Option<Plan> {
    let asset = info.platform_asset()?;
    if cfg!(windows) {
        return Some(Plan {
            asset: asset.name.clone(),
            target: data_dir.join("updates").join(&asset.name),
            replaces_app: false,
        });
    }
    let target = std::env::var_os("APPIMAGE").map(PathBuf::from)?;
    Some(Plan {
        asset: asset.name.clone(),
        target,
        replaces_app: true,
    })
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
}

impl UpdateUi {
    pub fn new(data_dir: &Path, setting: bool) -> Self {
        let config_allows = config_allows_checks(data_dir);
        let auto = Arc::new(AtomicBool::new(auto_checks_on(config_allows, setting)));
        let worker = UpdateWorker::spawn(data_dir.to_path_buf(), Arc::clone(&auto));
        let mut ui = Self {
            model: UpdateModel::new(),
            data_dir: data_dir.to_path_buf(),
            worker,
            auto,
            config_allows,
        };
        // A placeholder signing key still reads releases, but nothing can be
        // verified, so the window says so and offers no banner.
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
            self.model.latest = Some(UpdateInfo {
                html_url: format!("https://github.com/Caneroma/deck/releases/tag/v{version}"),
                version,
                notes: "Fixes the pairing list and makes the window quieter.".to_string(),
                assets: Vec::new(),
            });
            self.model.status = update_model::Status::Available;
        }
    }

    /// Applies what the worker reported since the last frame.
    pub fn poll(&mut self) {
        let Some(worker) = &self.worker else {
            return;
        };
        for event in worker.drain() {
            match event {
                Event::Checked { manual, result } => self.model.apply_check(manual, result),
                Event::Progress(progress) => self.model.on_progress(progress),
                Event::Downloaded(result) => {
                    let replaces_app = self
                        .model
                        .latest
                        .as_ref()
                        .and_then(|info| plan_for(&self.data_dir, info))
                        .is_some_and(|plan| plan.replaces_app);
                    if let (true, Ok(path)) = (replaces_app, &result) {
                        make_executable(path);
                    }
                    self.model.on_download(replaces_app, result);
                }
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

    /// Starts a manual check, unless one is already running.
    fn check(&mut self) {
        if !self.model.begin_check() {
            return;
        }
        match &self.worker {
            Some(worker) => worker.send(WorkerCommand::CheckNow),
            None => {
                self.model.status =
                    update_model::Status::Failed("Couldn't start update checks.".to_string());
            }
        }
    }

    /// Starts the download for the offered release.
    fn download(&mut self) {
        let Some(info) = self.model.latest.clone() else {
            return;
        };
        let Some(plan) = plan_for(&self.data_dir, &info) else {
            return;
        };
        if !self.model.begin_download() {
            return;
        }
        if !plan.replaces_app
            && let Some(parent) = plan.target.parent()
            && let Err(error) = std::fs::create_dir_all(parent)
        {
            tracing::debug!(%error, "update folder could not be created");
            self.model
                .on_download(false, Err(deck_host::update::UpdateError::Save));
            return;
        }
        match &self.worker {
            Some(worker) => worker.send(WorkerCommand::Download {
                info,
                asset: plan.asset,
                target: plan.target,
            }),
            None => self
                .model
                .on_download(false, Err(deck_host::update::UpdateError::Internal)),
        }
    }

    /// The file to start after a click: the installer, or the replaced AppImage.
    pub fn launch_target(&self) -> Option<PathBuf> {
        let info = self.model.latest.as_ref()?;
        plan_for(&self.data_dir, info).map(|plan| plan.target)
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755));
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) {}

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
    /// Handles a banner or group click. Starting another process or closing
    /// the window happens here, after the click.
    pub(crate) fn update_action(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::Check => self.updates.check(),
            UiAction::SetAutoCheck(on) => {
                self.settings.set_auto_update_check(on);
                self.updates.set_auto(on);
            }
            UiAction::Update => {
                let has_file = self
                    .updates
                    .model
                    .latest
                    .as_ref()
                    .and_then(|info| plan_for(&self.updates.data_dir, info))
                    .is_some();
                match UpdateModel::primary_action(has_file) {
                    UpdateAction::Download => self.updates.download(),
                    UpdateAction::OpenReleasePage => {
                        if let Some(info) = &self.updates.model.latest
                            && !open_release_page(&info.html_url)
                        {
                            self.updates.model.status = update_model::Status::Failed(
                                "Couldn't open the browser. Open the release page on GitHub yourself."
                                    .to_string(),
                            );
                        }
                    }
                }
            }
            UiAction::Later => self.updates.model.dismiss_banner(),
            UiAction::WhatsNew => {
                self.updates.model.notes_open = true;
                self.select_section(Section::Settings);
            }
            UiAction::ToggleNotes => self.updates.model.toggle_notes(),
            UiAction::AskInstall => self.updates.model.ask_install(),
            UiAction::CancelInstall => self.updates.model.cancel_install(),
            UiAction::Restart => self.restart_into_new_app(ctx),
            UiAction::RunInstaller => self.run_installer(ctx),
        }
    }

    /// AppImage: start the new file, then exit this one. The host stops first so
    /// the new one can take the port. If the start fails, the host comes back.
    fn restart_into_new_app(&mut self, ctx: &egui::Context) {
        let Some(path) = self.updates.launch_target() else {
            return;
        };
        self.shutdown_host();
        if start_detached(&path, &[]) {
            self.request_quit(ctx);
        } else {
            self.restart_host();
            self.updates.model.status = update_model::Status::Failed(
                "Couldn't restart Open Deck. Start it again from the new file.".to_string(),
            );
        }
    }

    /// Windows: run the downloaded installer after the confirm click, then close.
    fn run_installer(&mut self, ctx: &egui::Context) {
        let Some(path) = self.updates.launch_target() else {
            return;
        };
        if start_detached(&path, &[]) {
            self.updates.model.confirm_install = false;
            self.request_quit(ctx);
        } else {
            self.updates.model.confirm_install = false;
            self.updates.model.status = update_model::Status::Failed(
                "Couldn't start the installer. Run it from the updates folder in your data folder."
                    .to_string(),
            );
        }
    }

    /// The banner above the page, in every section. Returns a click, if any.
    pub(crate) fn update_banner(&mut self, ui: &mut egui::Ui) -> Option<UiAction> {
        let info = self.updates.model.banner()?.clone();
        let busy = self.updates.model.is_busy();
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
                        if pill_button(ui, "What's new", Tone::Quiet, vec2(120.0, BUTTON_HEIGHT))
                            .clicked()
                        {
                            picked = Some(UiAction::WhatsNew);
                        }
                        ui.add_enabled_ui(!busy, |ui| {
                            if pill_button(ui, "Update", Tone::Primary, vec2(112.0, BUTTON_HEIGHT))
                                .clicked()
                            {
                                picked = Some(UiAction::Update);
                            }
                        });
                    });
                });
            });
        ui.add_space(16.0);
        picked
    }

    /// The Settings "Updates" group. Returns a click, if any.
    pub(crate) fn updates_group(&mut self, ui: &mut egui::Ui) -> Option<UiAction> {
        let mut picked = None;
        let has_file = self
            .updates
            .model
            .latest
            .as_ref()
            .and_then(|info| plan_for(&self.updates.data_dir, info))
            .is_some();
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Updates");
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("You have version {}", Version::current()))
                    .size(14.0)
                    .color(body()),
            );
            ui.add_space(ROW_GAP);

            let config_allows = self.updates.config_allows();
            let mut auto = self.settings.auto_update_check();
            let detail = if config_allows {
                "Checks GitHub about once a day while Open Deck is open. Nothing is installed without your click."
            } else {
                "Turned off in config.toml on this PC."
            };
            ui.add_enabled_ui(config_allows, |ui| {
                if switch_row(ui, "Check for updates automatically", detail, &mut auto) {
                    picked = Some(UiAction::SetAutoCheck(auto));
                }
            });
            ui.add_space(ROW_GAP);

            let model = &self.updates.model;
            let checkable = !model.is_busy() && model.status != update_model::Status::NotConfigured;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.add_enabled_ui(checkable, |ui| {
                    if pill_button(ui, "Check for updates", Tone::Quiet, vec2(200.0, BUTTON_HEIGHT))
                        .clicked()
                    {
                        picked = Some(UiAction::Check);
                    }
                });
            });
            if let Some(line) = model.result_line() {
                ui.add_space(8.0);
                let color = match model.status {
                    update_model::Status::Failed(_) => danger(),
                    update_model::Status::NotConfigured => warning(),
                    _ => body(),
                };
                ui.add(egui::Label::new(RichText::new(line).size(14.0).color(color)).wrap());
            }

            if let update_model::Status::Downloading(progress) = model.status {
                ui.add_space(ROW_GAP);
                let fraction = progress_fraction(progress);
                let percent = (fraction * 100.0).round() as u32;
                ui.add(
                    egui::ProgressBar::new(fraction)
                        .text(format!("Downloading {percent}%"))
                        .desired_width(ui.available_width().min(420.0)),
                );
            }

            if model.latest.is_some() {
                ui.add_space(ROW_GAP);
                if let Some(action) = update_actions(ui, model, has_file) {
                    picked = Some(action);
                }
            }

            if model.latest.is_some() && model.notes_open {
                ui.add_space(ROW_GAP);
                if let Some(info) = &model.latest {
                    well_text(ui, &info.notes, body());
                }
            }
            if model.latest.is_some() {
                ui.add_space(10.0);
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if model.notes_open {
                                "Hide what's new"
                            } else {
                                "What's new"
                            })
                            .size(13.5)
                            .color(muted()),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    picked = Some(UiAction::ToggleNotes);
                }
            }
        });
        picked
    }

    /// Settings' Updates group, drawn after the settings card.
    pub(crate) fn show_updates_group(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add_space(16.0);
        if let Some(action) = self.updates_group(ui) {
            self.update_action(ctx, action);
        }
    }

    /// The banner hook at the top of the page. Called every frame in every section.
    pub(crate) fn show_update_banner(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if let Some(action) = self.update_banner(ui) {
            self.update_action(ctx, action);
        }
    }
}

/// The primary action row for an offered release.
fn update_actions(ui: &mut egui::Ui, model: &UpdateModel, has_file: bool) -> Option<UiAction> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        match &model.status {
            update_model::Status::Available => {
                let (label, width) = if has_file {
                    ("Update now", 160.0)
                } else {
                    ("Download from GitHub", 220.0)
                };
                if pill_button(ui, label, Tone::Primary, vec2(width, BUTTON_HEIGHT)).clicked() {
                    picked = Some(UiAction::Update);
                }
            }
            update_model::Status::ReadyToRestart => {
                if pill_button(
                    ui,
                    "Restart Open Deck",
                    Tone::Primary,
                    vec2(200.0, BUTTON_HEIGHT),
                )
                .clicked()
                {
                    picked = Some(UiAction::Restart);
                }
            }
            update_model::Status::ReadyToRun if !model.confirm_install => {
                if pill_button(
                    ui,
                    "Install update",
                    Tone::Primary,
                    vec2(180.0, BUTTON_HEIGHT),
                )
                .clicked()
                {
                    picked = Some(UiAction::AskInstall);
                }
            }
            update_model::Status::ReadyToRun => {
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Open Deck will close and the installer will open. Continue?",
                        )
                        .size(14.0)
                        .color(body()),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                if pill_button(
                    ui,
                    "Run installer",
                    Tone::Primary,
                    vec2(180.0, BUTTON_HEIGHT),
                )
                .clicked()
                {
                    picked = Some(UiAction::RunInstaller);
                }
                if pill_button(ui, "Cancel", Tone::Quiet, vec2(120.0, BUTTON_HEIGHT)).clicked() {
                    picked = Some(UiAction::CancelInstall);
                }
            }
            _ => {}
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_without_files() -> UpdateInfo {
        UpdateInfo {
            version: "1.2.0".to_string(),
            notes: String::new(),
            html_url: "https://github.com/Caneroma/deck/releases/tag/v1.2.0".to_string(),
            assets: Vec::new(),
        }
    }

    #[test]
    fn a_release_without_this_installs_file_gets_no_plan() {
        let dir = tempfile::tempdir().expect("temp dir");
        assert!(plan_for(dir.path(), &release_without_files()).is_none());
    }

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
