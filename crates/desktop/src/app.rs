//! egui/eframe front end for Open Deck.
//!
//! The GUI only polls `std::sync::mpsc` channels and paints; all host work
//! happens on the background runtime thread owned by `HostRuntime`. Health
//! checks and the Linux fix run on their own threads through `ChecksCard`.
//!
//! This file owns the state and the layout choice. The cards are drawn by
//! `left_column`, `right_column`, `checks`, `devices_card` and `settings_card`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, ViewportCommand};

use crate::checks::ChecksCard;
use crate::device_model::{now_unix_ms, replaced_line};
use crate::devices_card::{DeviceAction, DevicesState, RemovalState};
use crate::helpers::{QrMatrix, load_paired_devices};
use crate::host::{HostEvent, HostInfo, HostRuntime, LaunchConfig, UiApproval};
use crate::macros::view::MacrosView;
use crate::pages_view::PagesView;
use crate::right_column::{
    self, ApprovalDisplay, LinkCopy, PairingAction, PairingView, QrMode, copied_note_active,
};
use crate::screens;
use crate::sections::{self, Section};
use crate::settings;
use crate::settings_card::SettingsCard;
use crate::sidebar::{self, SidebarStatus, SidebarView};
use crate::theme::{self, bg, danger, success, warning};
use crate::update_ui::UpdateUi;
use crate::widgets::load_brand_mark;

const REPAINT_INTERVAL: Duration = Duration::from_millis(150);
const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const PAIRED_FEEDBACK_DURATION: Duration = Duration::from_secs(6);
const REMOVED_FEEDBACK_DURATION: Duration = Duration::from_secs(4);
/// Padding between the sidebar and the page, on every side.
pub(crate) const PAGE_MARGIN: i8 = 24;

// Only one screen exists at a time, so the size gap costs nothing; boxing
// `HostInfo` would touch every match on `Screen::Running`.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Screen {
    Starting,
    Running(HostInfo),
    Error { message: String },
}

pub struct DeckApp {
    pub(crate) launch: LaunchConfig,
    /// The Open Deck mark as an egui texture, uploaded once at start-up.
    pub(crate) brand: egui::TextureHandle,
    pub(crate) screen: Screen,
    pub(crate) host: Option<HostRuntime>,
    pub(crate) events_rx: Option<Receiver<HostEvent>>,
    pub(crate) approvals_rx: Option<Receiver<UiApproval>>,
    pub(crate) pending: VecDeque<UiApproval>,
    pub(crate) uri: Option<String>,
    pub(crate) browser_url: Option<String>,
    pub(crate) qr_cache: Option<(String, Result<QrMatrix, String>)>,
    pub(crate) browser_qr_cache: Option<(String, Result<QrMatrix, String>)>,
    /// Whether the QR shows the browser link. Ignored when browsers are not allowed.
    pub(crate) show_browser_code: bool,
    /// The "Allow browsers to connect" setting, read at start-up; it applies on the next start.
    pub(crate) browsers_allowed: bool,
    pub(crate) devices: DevicesState,
    pub(crate) just_paired: Option<(String, Instant)>,
    /// The Copy button pressed last, and when, for its inline "Copied" note.
    pub(crate) link_copied: Option<(LinkCopy, Instant)>,
    pub(crate) scroll_to_approval: bool,
    pub(crate) checks: ChecksCard,
    pub(crate) settings: SettingsCard,
    pub(crate) updates: UpdateUi,
    /// The section shown while the host runs. Starting and error screens ignore it.
    pub(crate) section: Section,
    pub(crate) macros: MacrosView,
    pub(crate) pages: PagesView,
    pub(crate) removal: RemovalState,
    /// Set by Quit so the window is allowed to close instead of minimising.
    pub(crate) quitting: bool,
    /// `--minimized` asks for the window to start minimised; sent on the first frame.
    pub(crate) minimize_on_first_frame: bool,
}

impl DeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: LaunchConfig) -> Self {
        let theme_id = settings::load(&launch.data_dir).theme_id;
        theme::install(&cc.egui_ctx, &theme_id);
        let settings = SettingsCard::load(&launch.data_dir);
        let section = Section::from_id(settings.last_section()).unwrap_or(Section::Connect);
        let minimized = launch.minimized;
        let browsers_allowed = settings::load(&launch.data_dir).web_enabled;
        let updates = UpdateUi::new(&launch.data_dir, settings.auto_update_check());
        let brand = load_brand_mark(&cc.egui_ctx);
        crate::scroll::apply(&cc.egui_ctx);
        let mut app = Self {
            launch,
            brand,
            screen: Screen::Starting,
            host: None,
            events_rx: None,
            approvals_rx: None,
            pending: VecDeque::new(),
            uri: None,
            browser_url: None,
            qr_cache: None,
            browser_qr_cache: None,
            show_browser_code: false,
            browsers_allowed,
            devices: DevicesState::default(),
            just_paired: None,
            link_copied: None,
            scroll_to_approval: false,
            checks: ChecksCard::new(),
            settings,
            updates,
            section,
            macros: MacrosView::new(),
            pages: PagesView::default(),
            removal: RemovalState::default(),
            quitting: false,
            minimize_on_first_frame: minimized,
        };
        app.restart_host();
        app
    }

    /// Deny pending approvals (closing a dropped reply also denies), stop the
    /// host thread, and release the listener port.
    pub(crate) fn shutdown_host(&mut self) {
        for approval in self.pending.drain(..) {
            let _ = approval.reply.send(false);
        }
        self.events_rx = None;
        self.approvals_rx = None;
        if let Some(host) = self.host.take() {
            host.stop();
        }
    }

    /// Start a fresh host attempt with the same launch configuration. Config
    /// and macros files are re-read by the host thread, so Retry picks up
    /// edits such as a changed bind address.
    pub(crate) fn restart_host(&mut self) {
        self.shutdown_host();
        self.checks.on_host_restart();
        self.screen = Screen::Starting;
        self.uri = None;
        self.browser_url = None;
        self.qr_cache = None;
        self.browser_qr_cache = None;
        self.devices = DevicesState::default();
        self.just_paired = None;
        self.link_copied = None;
        self.scroll_to_approval = false;
        self.removal = RemovalState::default();
        self.pages = PagesView::default();

        let (events_tx, events_rx) = channel::<HostEvent>();
        let (approvals_tx, approvals_rx) = channel::<UiApproval>();
        match HostRuntime::spawn(self.launch.clone(), events_tx, approvals_tx) {
            Ok(host) => {
                self.events_rx = Some(events_rx);
                self.approvals_rx = Some(approvals_rx);
                self.host = Some(host);
            }
            Err(message) => {
                self.screen = Screen::Error { message };
            }
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        self.updates.poll();
        let mut events = Vec::new();
        if let Some(rx) = &self.events_rx {
            while let Ok(event) = rx.try_recv() {
                events.push(event);
            }
        }
        let had_events = !events.is_empty();
        for event in events {
            self.handle_event(event);
        }

        let mut approvals = Vec::new();
        if let Some(rx) = &self.approvals_rx {
            while let Ok(approval) = rx.try_recv() {
                approvals.push(approval);
            }
        }
        let had_approvals = !approvals.is_empty();
        for approval in approvals {
            if matches!(self.screen, Screen::Running(_)) {
                if self.pending.is_empty() {
                    // Bring the request card into view even if the user had
                    // scrolled down to the link or paired devices.
                    self.scroll_to_approval = true;
                }
                self.pending.push_back(approval);
            } else {
                let _ = approval.reply.send(false);
            }
        }
        if had_events || had_approvals {
            ctx.request_repaint();
        }

        let now = Instant::now();
        if matches!(self.screen, Screen::Running(_))
            && self.devices.refresh_at.is_some_and(|at| now >= at)
        {
            self.refresh_devices(true);
        }
        if matches!(self.screen, Screen::Running(_))
            && self
                .devices
                .last_loaded
                .is_none_or(|at| now.duration_since(at) >= DEVICE_POLL_INTERVAL)
        {
            self.refresh_devices(true);
        }
        if self
            .link_copied
            .is_some_and(|(_, at)| !copied_note_active(Some(at), now))
        {
            self.link_copied = None;
        }
        if self
            .just_paired
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) >= PAIRED_FEEDBACK_DURATION)
        {
            self.just_paired = None;
        }
        if self
            .removal
            .notice
            .as_ref()
            .is_some_and(|(_, at)| now.duration_since(*at) >= REMOVED_FEEDBACK_DURATION)
        {
            self.removal.notice = None;
        }
        if self
            .removal
            .pending
            .as_ref()
            .is_some_and(|id| !self.devices.devices.iter().any(|device| &device.id == id))
        {
            self.removal.pending = None;
        }
        self.removal.fit_to_device_count(self.devices.devices.len());

        let info = match &self.screen {
            Screen::Running(info) => Some(info),
            _ => None,
        };
        if self.checks.update(ctx, info, now) {
            self.restart_host();
        }
    }

    fn handle_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Ready(info) => {
                self.uri = Some(info.initial_uri.clone());
                self.browser_url = info.initial_browser_url.clone();
                self.screen = Screen::Running(info);
                self.just_paired = None;
                self.devices = DevicesState::default();
                self.refresh_devices(false);
                self.checks.schedule_now();
            }
            HostEvent::PairingCode { uri, browser_url } => {
                if matches!(self.screen, Screen::Running(_)) {
                    self.uri = Some(uri);
                    self.browser_url = browser_url;
                }
            }
            HostEvent::Fatal(message) => {
                if !matches!(self.screen, Screen::Error { .. }) {
                    for approval in self.pending.drain(..) {
                        let _ = approval.reply.send(false);
                    }
                    self.uri = None;
                    self.browser_url = None;
                    self.qr_cache = None;
                    self.browser_qr_cache = None;
                    self.screen = Screen::Error { message };
                }
            }
        }
    }

    /// Ctrl+Q quits. Closing the window is cancelled and minimises it when the
    /// keep-running setting is on; with it off, the window closes as before.
    fn handle_window_events(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.minimize_on_first_frame) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
        if let Some(section) = sections::take_shortcut(ctx) {
            self.select_section(section);
        }
        let quit_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Q);
        if ctx.input_mut(|input| input.consume_shortcut(&quit_shortcut)) {
            self.request_quit(ctx);
        }
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested && !self.quitting && self.settings.keep_running_on_close() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    }

    /// Shows `section` and remembers it for the next start. Unsaved page changes
    /// keep the Pages section open, with a line saying so.
    pub(crate) fn select_section(&mut self, section: Section) {
        if self.section == Section::Pages && section != Section::Pages && !self.pages.can_leave() {
            return;
        }
        self.section = section;
        self.settings.remember_section(section.id());
    }

    pub(crate) fn request_quit(&mut self, ctx: &egui::Context) {
        self.quitting = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn remove_device(&mut self, device_id: &str) {
        let name = self
            .devices
            .devices
            .iter()
            .find(|device| device.id == device_id)
            .map(|device| device.name.clone())
            .unwrap_or_else(|| "this phone".to_string());
        self.removal.pending = None;
        let result = match &self.host {
            Some(host) => host.revoke_device(device_id),
            None => Err("Open Deck is not running.".to_string()),
        };
        match result {
            Ok(_) => {
                self.removal.row_removed(&name, Instant::now());
                self.refresh_devices(false);
            }
            Err(error) => {
                self.removal
                    .row_failed(format!("Couldn't remove {name}: {error}"));
            }
        }
    }

    fn remove_all_devices(&mut self) {
        let result = match &self.host {
            Some(host) => host.revoke_all_devices(),
            None => Err("Open Deck is not running.".to_string()),
        };
        match result {
            Ok(count) => {
                self.removal.all_removed(count, Instant::now());
                self.refresh_devices(false);
            }
            Err(error) => {
                self.removal
                    .all_failed(format!("Couldn't remove the phones: {error}"));
            }
        }
    }

    /// Removes the older copies of phones listed more than once. The newest
    /// sighting of each phone stays.
    fn remove_duplicates(&mut self) {
        let result = match &self.host {
            Some(host) => host.remove_older_duplicates(),
            None => Err("Open Deck is not running.".to_string()),
        };
        match result {
            Ok(count) => {
                if count > 0 {
                    let noun = if count == 1 { "copy" } else { "copies" };
                    self.removal.notice =
                        Some((format!("Removed {count} older {noun}"), Instant::now()));
                }
                self.refresh_devices(false);
            }
            Err(error) => {
                self.removal.error = Some(format!("Couldn't remove the older copies: {error}"));
            }
        }
    }

    fn refresh_devices(&mut self, announce_new: bool) {
        let data_dir = match &self.screen {
            Screen::Running(info) => PathBuf::from(&info.data_dir),
            _ => return,
        };
        let now = Instant::now();
        match load_paired_devices(&data_dir) {
            Ok(list) => {
                if announce_new && self.devices.loaded_once {
                    for device in &list {
                        if !self.devices.known_ids.iter().any(|id| id == &device.id) {
                            self.just_paired = Some((device.name.clone(), now));
                        }
                    }
                }
                self.devices.known_ids = list.iter().map(|device| device.id.clone()).collect();
                self.devices.devices = list;
                self.devices.error = None;
                self.devices.loaded_once = true;
            }
            Err(error) => {
                self.devices.error = Some(error);
                self.devices.loaded_once = true;
            }
        }
        self.devices.last_loaded = Some(now);
        self.devices.refresh_at = None;
    }

    fn respond_approval(&mut self, approve: bool) {
        if let Some(approval) = self.pending.pop_front() {
            let sent = approval.reply.send(approve).is_ok();
            if approve && sent {
                // The device is persisted right after approval; re-read soon so
                // the paired list reflects it without waiting a full second.
                self.devices.refresh_at = Some(Instant::now() + Duration::from_millis(300));
            }
        }
    }

    pub(crate) fn ensure_qr(&mut self) {
        self.qr_cache = refreshed_matrix(self.qr_cache.take(), self.uri.as_deref());
        self.browser_qr_cache = refreshed_matrix(self.browser_qr_cache.take(), self.browser_link());
    }

    /// The browser link, when browsers are allowed and the host has one.
    pub(crate) fn browser_link(&self) -> Option<&str> {
        self.browser_url
            .as_deref()
            .filter(|_| self.browsers_allowed)
    }

    /// The code the QR shows. Falls back to the phone code when no browser link exists.
    pub(crate) fn qr_mode(&self) -> QrMode {
        if self.show_browser_code && self.browser_link().is_some() {
            QrMode::Browser
        } else {
            QrMode::Phone
        }
    }

    /// The pairing card's view of the current code. `ensure_qr` runs first every
    /// frame, so the cache always matches the current link.
    pub(crate) fn pairing_view<'a>(&'a self, info: &'a HostInfo) -> PairingView<'a> {
        let mode = self.qr_mode();
        let code = match mode {
            QrMode::Phone => cached_code(self.uri.as_deref(), self.qr_cache.as_ref()),
            QrMode::Browser => cached_code(self.browser_link(), self.browser_qr_cache.as_ref()),
        };
        PairingView {
            info,
            code,
            mode,
            browser_ready: self.browser_link().is_some(),
            copied: self.copied_link(Instant::now()),
        }
    }

    /// Which link's Copy note is due at `now`.
    pub(crate) fn copied_link(&self, now: Instant) -> Option<LinkCopy> {
        self.link_copied
            .filter(|(_, at)| copied_note_active(Some(*at), now))
            .map(|(link, _)| link)
    }

    /// Applies a Copy press (copies the link and starts its note) or the browser toggle.
    pub(crate) fn pairing_action(&mut self, ctx: &egui::Context, action: PairingAction) {
        match action {
            PairingAction::Copy(link) => {
                let text = match link {
                    LinkCopy::Phone => self.uri.clone(),
                    LinkCopy::Browser => self.browser_link().map(str::to_string),
                };
                if let Some(text) = text {
                    ctx.copy_text(text);
                    self.link_copied = Some((link, Instant::now()));
                }
            }
            PairingAction::ToggleMode => self.show_browser_code = !self.show_browser_code,
        }
    }

    /// Draws the pairing request for the front request, if one is waiting, and
    /// applies the decision.
    pub(crate) fn approval_slot(&mut self, ui: &mut egui::Ui) {
        let Some(front) = self.pending.front() else {
            return;
        };
        let now = now_unix_ms();
        let display = ApprovalDisplay {
            device_name: front.device_name.clone(),
            address: front.address.clone(),
            scopes: front.scopes.clone(),
            browser: front.browser,
            replaces: front
                .replaces
                .as_ref()
                .map(|(name, seen)| replaced_line(name, *seen, now)),
        };
        let more_waiting = self.pending.len().saturating_sub(1);
        let decision =
            right_column::approval(ui, &display, more_waiting, &mut self.scroll_to_approval);
        if let Some(decision) = decision {
            self.respond_approval(decision);
        }
    }

    pub(crate) fn apply_device_action(&mut self, action: DeviceAction) {
        match action {
            DeviceAction::None => {}
            DeviceAction::Ask(id) => self.removal.ask_row(id),
            DeviceAction::Cancel => self.removal.cancel_row(),
            DeviceAction::Remove(id) => self.remove_device(&id),
            DeviceAction::AskAll => self.removal.ask_all(),
            DeviceAction::CancelAll => self.removal.cancel_all(),
            DeviceAction::RemoveAll => self.remove_all_devices(),
            DeviceAction::RemoveDuplicates => self.remove_duplicates(),
        }
    }

    /// The sidebar status: the word and dot for the host and its checks.
    fn sidebar_status(&self) -> SidebarStatus {
        let starting = matches!(self.screen, Screen::Starting);
        let running = matches!(self.screen, Screen::Running(_));
        let show_network = match &self.screen {
            Screen::Running(info) => screens::network_problem_shown(info),
            _ => true,
        };
        let needs_attention = self.checks.needs_attention(show_network);
        let color = match (starting, running, needs_attention) {
            (true, _, _) => warning(),
            (false, true, false) => success(),
            (false, true, true) => warning(),
            (false, false, _) => danger(),
        };
        SidebarStatus {
            word: sidebar::status_word(starting, running, needs_attention),
            color,
        }
    }

    /// The window: the sidebar on the left, the page beside it.
    fn show_window(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let outcome = {
            let view = SidebarView {
                section: self.section,
                brand: &self.brand,
                status: self.sidebar_status(),
                window_width: ui.available_width(),
            };
            sidebar::show(ui, &view)
        };
        if let Some(section) = outcome.picked {
            self.select_section(section);
        }
        if outcome.quit {
            self.request_quit(ctx);
        }
        let page_frame = egui::Frame::NONE
            .fill(bg())
            .inner_margin(egui::Margin::same(PAGE_MARGIN));
        egui::CentralPanel::default()
            .frame(page_frame)
            .show(ui, |ui| {
                self.show_update_banner(ui, ctx);
                self.render_content(ui, ctx);
            });
    }
}

impl eframe::App for DeckApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.handle_window_events(&ctx);
        // Poll timers a few times per second so refreshed QR codes, approval
        // requests, and the paired-device list show up promptly without a
        // busy loop.
        ctx.request_repaint_after(REPAINT_INTERVAL);
        self.ensure_qr();
        self.show_window(ui, &ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown_host();
    }
}

impl Drop for DeckApp {
    fn drop(&mut self) {
        self.shutdown_host();
    }
}

/// Refreshes a cached QR matrix when its link changed; `None` when there is no link.
fn refreshed_matrix(
    cache: Option<(String, Result<QrMatrix, String>)>,
    uri: Option<&str>,
) -> Option<(String, Result<QrMatrix, String>)> {
    let uri = uri?;
    match cache {
        Some((cached, matrix)) if cached == uri => Some((cached, matrix)),
        _ => Some((uri.to_string(), QrMatrix::from_uri(uri))),
    }
}

/// The link and its matrix when the cache holds the current link.
fn cached_code<'a>(
    uri: Option<&'a str>,
    cache: Option<&'a (String, Result<QrMatrix, String>)>,
) -> Option<(&'a str, &'a Result<QrMatrix, String>)> {
    let uri = uri?;
    let (cached, matrix) = cache?;
    (cached.as_str() == uri).then_some((uri, matrix))
}
