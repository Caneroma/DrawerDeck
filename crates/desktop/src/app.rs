//! egui/eframe front end for Deck Host.
//!
//! The GUI only polls `std::sync::mpsc` channels and paints; all host work
//! happens on the background runtime thread owned by `HostRuntime`. Health
//! checks and the Linux fix run on their own threads through `ChecksCard`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, Key, KeyboardShortcut, Layout, Margin, Modifiers, Rect,
    RichText, Sense, Stroke, ViewportCommand, pos2, vec2,
};

use crate::checks::ChecksCard;
use crate::devices_card::{self, DeviceAction, DevicesState, RemovalState};
use crate::helpers::{
    QrLayout, QrMatrix, access_labels, load_paired_devices, mode_label, plan_qr_layout,
};
use crate::host::{HostEvent, HostInfo, HostRuntime, LaunchConfig, UiApproval};
use crate::settings_card::SettingsCard;
use crate::theme::{
    self, AMBER, AMBER_EDGE, AMBER_WASH, BODY, CREAM, DANGER, DANGER_EDGE, INK, LIME, MUTED, WELL,
    display,
};
use crate::widgets::{
    Tone, brand_mark, card, detail_row, loopback_banner, micro_label, mode_chip, muted_wrapped,
    pill_button, remaining_column, section_title, status_dot, status_pill, step_row, well_text,
    well_text_selectable,
};

const REPAINT_INTERVAL: Duration = Duration::from_millis(150);
const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_secs(2);
const PAIRED_FEEDBACK_DURATION: Duration = Duration::from_secs(6);
const REMOVED_FEEDBACK_DURATION: Duration = Duration::from_secs(4);
const CONTENT_MAX_WIDTH: f32 = 680.0;
const OUTER_MARGIN: i8 = 16;
const BACKGROUND_NOTE: &str =
    "Deck Host keeps running in the background. Quit from here to stop it.";
const STOPS_ON_CLOSE_NOTE: &str = "Closing this window stops the host.";

enum Screen {
    Starting,
    Running(HostInfo),
    Error { message: String },
}

pub struct DeckApp {
    launch: LaunchConfig,
    screen: Screen,
    host: Option<HostRuntime>,
    events_rx: Option<Receiver<HostEvent>>,
    approvals_rx: Option<Receiver<UiApproval>>,
    pending: VecDeque<UiApproval>,
    uri: Option<String>,
    qr_cache: Option<(String, Result<QrMatrix, String>)>,
    devices: DevicesState,
    just_paired: Option<(String, Instant)>,
    copied_at: Option<Instant>,
    scroll_to_approval: bool,
    checks: ChecksCard,
    settings: SettingsCard,
    removal: RemovalState,
    /// Set by Quit so the window is allowed to close instead of minimising.
    quitting: bool,
    /// Set after the first minimise; the footer then explains the background run.
    background_note_shown: bool,
    /// `--minimized` asks for the window to start minimised; sent on the first frame.
    minimize_on_first_frame: bool,
}

impl DeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: LaunchConfig) -> Self {
        theme::install(&cc.egui_ctx);
        let settings = SettingsCard::load(&launch.data_dir);
        let minimized = launch.minimized;
        let mut app = Self {
            launch,
            screen: Screen::Starting,
            host: None,
            events_rx: None,
            approvals_rx: None,
            pending: VecDeque::new(),
            uri: None,
            qr_cache: None,
            devices: DevicesState::default(),
            just_paired: None,
            copied_at: None,
            scroll_to_approval: false,
            checks: ChecksCard::new(),
            settings,
            removal: RemovalState::default(),
            quitting: false,
            background_note_shown: false,
            minimize_on_first_frame: minimized,
        };
        app.restart_host();
        app
    }

    /// Deny pending approvals (closing a dropped reply also denies), stop the
    /// host thread, and release the listener port.
    fn shutdown_host(&mut self) {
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
    fn restart_host(&mut self) {
        self.shutdown_host();
        self.checks.on_host_restart();
        self.screen = Screen::Starting;
        self.uri = None;
        self.qr_cache = None;
        self.devices = DevicesState::default();
        self.just_paired = None;
        self.copied_at = None;
        self.scroll_to_approval = false;
        self.removal = RemovalState::default();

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
            .copied_at
            .is_some_and(|at| now.duration_since(at) >= COPIED_FEEDBACK_DURATION)
        {
            self.copied_at = None;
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
                self.screen = Screen::Running(info);
                self.just_paired = None;
                self.devices = DevicesState::default();
                self.refresh_devices(false);
                self.checks.schedule_now();
            }
            HostEvent::PairingCode { uri } => {
                if matches!(self.screen, Screen::Running(_)) {
                    self.uri = Some(uri);
                }
            }
            HostEvent::Fatal(message) => {
                if !matches!(self.screen, Screen::Error { .. }) {
                    for approval in self.pending.drain(..) {
                        let _ = approval.reply.send(false);
                    }
                    self.uri = None;
                    self.qr_cache = None;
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
        let quit_shortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Q);
        if ctx.input_mut(|input| input.consume_shortcut(&quit_shortcut)) {
            self.request_quit(ctx);
        }
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if close_requested && !self.quitting && self.settings.keep_running_on_close() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            self.background_note_shown = true;
        }
    }

    fn request_quit(&mut self, ctx: &egui::Context) {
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
            None => Err("Deck Host is not running.".to_string()),
        };
        match result {
            Ok(_) => {
                self.removal.error = None;
                self.removal.notice = Some((name, Instant::now()));
                self.refresh_devices(false);
            }
            Err(error) => {
                self.removal.notice = None;
                self.removal.error = Some(format!("Couldn't remove {name}: {error}"));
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

    fn ensure_qr(&mut self) {
        let Some(uri) = self.uri.clone() else {
            self.qr_cache = None;
            return;
        };
        let stale = self
            .qr_cache
            .as_ref()
            .is_none_or(|(cached, _)| cached != &uri);
        if stale {
            let matrix = QrMatrix::from_uri(&uri);
            self.qr_cache = Some((uri, matrix));
        }
    }

    fn header(&self, ui: &mut egui::Ui) {
        let (pill_label, pill_dot, status_word, status_word_color) = match &self.screen {
            Screen::Starting => ("Starting", AMBER, "Starting…", AMBER),
            Screen::Running(_) => ("Running", LIME, "Running", CREAM),
            Screen::Error { .. } => ("Stopped", DANGER, "Not running", DANGER),
        };
        let host_name = match &self.screen {
            Screen::Running(info) => info.host_name.as_str(),
            _ => "Deck Host",
        };

        ui.horizontal(|ui| {
            brand_mark(ui);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add_space(3.0);
                let brand_label = micro_label(ui, "DECK HOST", MUTED);
                if let Screen::Running(info) = &self.screen {
                    brand_label.on_hover_text(format!(
                        "Host id: {}\nSHA-256 fingerprint: {}",
                        info.host_id, info.fingerprint
                    ));
                }
                ui.label(
                    RichText::new("Connect your phone to this PC")
                        .size(12.5)
                        .color(MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                ui.add_space(4.0);
                status_pill(ui, pill_label, pill_dot, CREAM);
            });
        });
        ui.add_space(8.0);
        ui.add(egui::Label::new(RichText::new(host_name).font(display(30.0)).color(CREAM)).wrap());
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            status_dot(ui, pill_dot, 4.0);
            ui.label(
                RichText::new(status_word)
                    .size(13.5)
                    .color(status_word_color),
            );
            if let Screen::Running(info) = &self.screen
                && let Some(primary) = info.addresses.first()
            {
                ui.label(
                    RichText::new(primary)
                        .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                        .color(CREAM),
                );
                if info.addresses.len() > 1 {
                    ui.label(
                        RichText::new(format!("+{} more", info.addresses.len() - 1))
                            .size(12.5)
                            .color(MUTED),
                    );
                }
            }
        });
        let (mode, dev) = match &self.screen {
            Screen::Running(info) => (Some(info.mode_label.as_str()), info.dev),
            Screen::Starting if self.launch.dev => (Some(mode_label(true)), true),
            _ => (None, self.launch.dev),
        };
        if let Some(mode) = mode {
            ui.add_space(8.0);
            mode_chip(ui, mode, if dev { AMBER } else { LIME });
        }
    }

    fn render_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // The centering wrapper zeroes horizontal item spacing only for its
        // own layout; restore the normal gap for cards and rows inside.
        ui.spacing_mut().item_spacing.x = 8.0;
        self.ensure_qr();
        self.header(ui);
        ui.add_space(14.0);
        match &self.screen {
            Screen::Starting => {
                self.render_starting(ui);
                self.checks.show(ui, false);
            }
            Screen::Running(info) => {
                let info = info.clone();
                self.render_running(ui, &info, ctx);
            }
            Screen::Error { message } => {
                let message = message.clone();
                self.render_error(ui, &message, ctx);
            }
        }
        ui.add_space(10.0);
        self.footer(ui, ctx);
        ui.add_space(4.0);
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let note = if !self.settings.keep_running_on_close() {
            Some(STOPS_ON_CLOSE_NOTE)
        } else if self.background_note_shown {
            Some(BACKGROUND_NOTE)
        } else {
            None
        };
        let mut quit = false;
        ui.vertical_centered(|ui| {
            if pill_button(ui, "Quit Deck Host", Tone::Quiet, vec2(184.0, 40.0)).clicked() {
                quit = true;
            }
            if let Some(note) = note {
                ui.add_space(6.0);
                ui.label(RichText::new(note).size(12.0).color(MUTED));
            }
        });
        if quit {
            self.request_quit(ctx);
        }
    }

    fn render_starting(&self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(24.0).color(LIME));
                ui.add_space(2.0);
                remaining_column(ui, |ui| {
                    section_title(ui, "Starting Deck Host…");
                    muted_wrapped(ui, "Opening the pairing service and PC sensors.");
                });
            });
            ui.add_space(8.0);
            detail_row(ui, "Data dir", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(self.launch.data_dir.display().to_string())
                            .monospace()
                            .size(12.0)
                            .color(BODY),
                    )
                    .wrap(),
                );
            });
        });
    }

    fn render_running(&mut self, ui: &mut egui::Ui, info: &HostInfo, ctx: &egui::Context) {
        if let Some(front) = self.pending.front() {
            let display = ApprovalDisplay {
                device_name: front.device_name.clone(),
                address: front.address.clone(),
                scopes: front.scopes.clone(),
            };
            let more_waiting = self.pending.len().saturating_sub(1);
            let (decision, card_rect) = approval_card(ui, &display, more_waiting);
            if self.scroll_to_approval {
                ui.scroll_to_rect(card_rect, Some(Align::TOP));
                self.scroll_to_approval = false;
            }
            if let Some(decision) = decision {
                self.respond_approval(decision);
            }
        }
        self.checks.show(ui, true);
        self.pairing_card(ui, info, ctx);
        self.devices_card(ui);
        self.settings.show(ui);
    }

    fn pairing_card(&mut self, ui: &mut egui::Ui, info: &HostInfo, ctx: &egui::Context) {
        let Some(uri) = self.uri.clone() else {
            card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_title(ui, "Pair a phone");
                muted_wrapped(ui, "Generating a fresh pairing code…");
            });
            return;
        };
        let matrix = self
            .qr_cache
            .as_ref()
            .and_then(|(cached, result)| (cached == &uri).then(|| result.clone()))
            .unwrap_or_else(|| QrMatrix::from_uri(&uri));
        let copied = self.copied_at.is_some();
        let mut copy_clicked = false;

        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_title(ui, "Pair a phone");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Code refreshes every {}s", info.refresh_secs))
                            .size(12.0)
                            .color(MUTED),
                    );
                });
            });

            if info.bind_is_loopback {
                loopback_banner(ui);
            } else if !info.dev {
                muted_wrapped(
                    ui,
                    &format!(
                        "Use the same Wi-Fi/LAN as your phone. Allow TCP {} on private networks if your firewall asks.",
                        info.port
                    ),
                );
            }

            ui.add_space(6.0);
            match &matrix {
                Ok(matrix) => {
                    let avail = ui.available_width();
                    let layout = plan_qr_layout(matrix.size(), avail);
                    let side = layout.outer_px as f32;
                    let (row_rect, _) = ui.allocate_exact_size(vec2(avail, side), Sense::hover());
                    let qr_rect = Rect::from_center_size(row_rect.center(), vec2(side, side));
                    paint_qr(ui.painter(), qr_rect, matrix, &layout);
                }
                Err(error) => {
                    well_text(
                        ui,
                        &format!("Couldn't render the pairing QR code: {error}"),
                        DANGER,
                    );
                }
            }

            ui.add_space(10.0);
            step_row(ui, 1, "Open Deck on your phone and tap Scan QR on PC.");
            step_row(ui, 2, "Scan this code, or copy and paste the pairing link below.");
            step_row(ui, 3, "Approve the pairing request that appears in this window.");

            ui.add_space(10.0);
            well_text_selectable(ui, &uri, BODY);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let label = if copied { "Copied" } else { "Copy link" };
                if pill_button(ui, label, Tone::Primary, vec2(136.0, 40.0)).clicked() {
                    copy_clicked = true;
                }
                if copied {
                    ui.label(RichText::new("Pairing link copied to clipboard").size(12.5).color(MUTED));
                }
            });
            ui.add_space(4.0);
            muted_wrapped(
                ui,
                &format!(
                    "A fresh code appears automatically every {} seconds (each code is valid for {} seconds). Each code is single-use.",
                    info.refresh_secs, info.ttl_secs
                ),
            );
        });

        if copy_clicked {
            ctx.copy_text(uri);
            self.copied_at = Some(Instant::now());
        }
    }

    fn devices_card(&mut self, ui: &mut egui::Ui) {
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.as_str());
        let action = devices_card::show(ui, &self.devices, &self.removal, just_paired);
        match action {
            DeviceAction::None => {}
            DeviceAction::Ask(id) => {
                self.removal.pending = Some(id);
                self.removal.error = None;
            }
            DeviceAction::Cancel => self.removal.pending = None,
            DeviceAction::Remove(id) => self.remove_device(&id),
        }
    }

    fn render_error(&mut self, ui: &mut egui::Ui, message: &str, ctx: &egui::Context) {
        let mut restart = false;
        let mut quit = false;
        card().stroke(Stroke::new(1.0, DANGER_EDGE)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, DANGER, 4.5);
                ui.label(
                    RichText::new("Couldn't start Deck Host")
                        .font(display(22.0))
                        .color(CREAM),
                );
            });
            muted_wrapped(
                ui,
                "Deck Host is not running. Fix the problem below, then choose Retry.",
            );
            ui.add_space(4.0);
            well_text_selectable(ui, message, DANGER);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if pill_button(ui, "Retry", Tone::Primary, vec2(128.0, 44.0)).clicked() {
                    restart = true;
                }
                if pill_button(ui, "Quit", Tone::Quiet, vec2(104.0, 44.0)).clicked() {
                    quit = true;
                }
            });
        });
        if restart {
            self.restart_host();
        }
        if quit {
            self.request_quit(ctx);
        }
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

        let panel_frame = egui::Frame::NONE
            .fill(INK)
            .inner_margin(Margin::same(OUTER_MARGIN));
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        let content_w = ui.available_width().min(CONTENT_MAX_WIDTH);
                        ui.with_layout(Layout::top_down(Align::Center), |ui| {
                            ui.allocate_ui_with_layout(
                                vec2(content_w, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(content_w);
                                    self.render_content(ui, &ctx);
                                },
                            );
                        });
                    });
            });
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

struct ApprovalDisplay {
    device_name: String,
    address: String,
    scopes: Vec<deck_protocol::Scope>,
}

/// Draw the pairing request card. Returns `Some(true)` for Approve and
/// `Some(false)` for Deny; never decides on its own.
fn approval_card(
    ui: &mut egui::Ui,
    approval: &ApprovalDisplay,
    more_waiting: usize,
) -> (Option<bool>, Rect) {
    let mut decision = None;
    let response = egui::Frame::NONE
        .fill(AMBER_WASH)
        .stroke(Stroke::new(1.5, AMBER))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, AMBER, 4.0);
                micro_label(ui, "PAIRING REQUEST", AMBER);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("Waiting for your decision").size(12.5).color(AMBER));
                });
            });
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new("Pairing request").font(display(22.0)).color(CREAM)).wrap());
            ui.add_space(8.0);

            detail_row(ui, "Device", |ui| {
                ui.add(
                    egui::Label::new(RichText::new(&approval.device_name).size(14.0).color(CREAM))
                        .wrap(),
                );
            });
            detail_row(ui, "Address", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&approval.address)
                            .monospace()
                            .size(12.5)
                            .color(CREAM),
                    )
                    .wrap(),
                );
            });
            detail_row(ui, "Access", |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for label in access_labels(&approval.scopes) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        status_dot(ui, BODY, 3.0);
                        ui.label(RichText::new(label).size(13.5).color(CREAM));
                    });
                }
            });

            ui.add_space(12.0);
            egui::Frame::NONE
                .fill(WELL)
                .stroke(Stroke::new(1.0, AMBER_EDGE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        ui.vertical(|ui| {
                            ui.add_space(5.0);
                            status_dot(ui, AMBER, 3.5);
                        });
                        remaining_column(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Only approve if you just scanned or pasted a pairing code from this PC.",
                                    )
                                    .size(13.0)
                                    .color(CREAM),
                                )
                                .wrap(),
                            );
                        });
                    });
                });

            ui.add_space(12.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let button_w = ((avail - gap) * 0.5).max(110.0);
            let button_size = vec2(button_w, 46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if pill_button(ui, "Approve", Tone::Primary, button_size).clicked() {
                    decision = Some(true);
                }
                if pill_button(ui, "Deny", Tone::Danger, button_size).clicked() {
                    decision = Some(false);
                }
            });
            if more_waiting > 0 {
                let label = if more_waiting == 1 {
                    "1 more request is waiting.".to_string()
                } else {
                    format!("{more_waiting} more requests are waiting.")
                };
                ui.add_space(4.0);
                ui.label(RichText::new(label).size(12.5).color(MUTED));
            }
        });
    (decision, response.response.rect)
}

fn paint_qr(painter: &egui::Painter, rect: Rect, matrix: &QrMatrix, layout: &QrLayout) {
    // Snap the white tile and every module run to whole logical pixels so
    // modules stay crisp; the quiet zone is at least QR_QUIET_ZONE modules.
    let origin = pos2(rect.min.x.round(), rect.min.y.round());
    let outer = layout.outer_px as f32;
    painter.rect_filled(
        Rect::from_min_size(origin, vec2(outer, outer)),
        CornerRadius::same(12),
        Color32::WHITE,
    );
    let cell = layout.cell_px as f32;
    let inset = (layout.pad_px + layout.quiet_px) as f32;
    let module_origin = origin + vec2(inset, inset);
    for run in matrix.row_runs() {
        let min = module_origin + vec2(run.col as f32 * cell, run.row as f32 * cell);
        let rect = Rect::from_min_size(min, vec2(run.len as f32 * cell, cell));
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
    }
}
