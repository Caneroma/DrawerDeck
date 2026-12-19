//! egui/eframe front end for Deck Host.
//!
//! The GUI only polls `std::sync::mpsc` channels and paints; all host work
//! happens on the background runtime thread owned by `HostRuntime`.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, Margin, Rect, RichText,
    Sense, Stroke, StrokeKind, TextStyle, Vec2, pos2, vec2,
};

use crate::helpers::{
    PairedDevice, QrLayout, QrMatrix, access_labels, format_paired_date, load_paired_devices,
    mode_label, plan_qr_layout,
};
use crate::host::{HostEvent, HostInfo, HostRuntime, LaunchConfig, UiApproval};

// Deck palette: near-black backdrop, layered blue-black surfaces, one teal
// signal accent, semantic colors reserved for state.
const BG: Color32 = Color32::from_rgb(0x0A, 0x0F, 0x14);
const SURFACE: Color32 = Color32::from_rgb(0x12, 0x1A, 0x22);
const RAISED: Color32 = Color32::from_rgb(0x1B, 0x26, 0x30);
const RAISED_HOVER: Color32 = Color32::from_rgb(0x25, 0x34, 0x41);
const RAISED_PRESSED: Color32 = Color32::from_rgb(0x13, 0x1D, 0x26);
const WELL: Color32 = Color32::from_rgb(0x0B, 0x11, 0x17);
const BORDER: Color32 = Color32::from_rgb(0x26, 0x34, 0x40);
const BORDER_SOFT: Color32 = Color32::from_rgb(0x1C, 0x28, 0x33);
const TEAL: Color32 = Color32::from_rgb(0x5E, 0xEA, 0xD4);
const TEAL_HOVER: Color32 = Color32::from_rgb(0x80, 0xF3, 0xE2);
const TEAL_PRESSED: Color32 = Color32::from_rgb(0x3F, 0xC9, 0xB5);
const TEAL_INK: Color32 = Color32::from_rgb(0x04, 0x25, 0x21);
const TEXT: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF3);
const BODY: Color32 = Color32::from_rgb(0xC9, 0xD5, 0xE0);
const MUTED: Color32 = Color32::from_rgb(0x8B, 0x9A, 0xA8);
const FAINT: Color32 = Color32::from_rgb(0x64, 0x74, 0x83);
const SUCCESS: Color32 = Color32::from_rgb(0x34, 0xD3, 0x99);
const AMBER: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
const DANGER_TEXT: Color32 = Color32::from_rgb(0xFC, 0xA5, 0xA5);
const DANGER_BG: Color32 = Color32::from_rgb(0x3A, 0x1C, 0x20);
const DANGER_HOVER: Color32 = Color32::from_rgb(0x4D, 0x25, 0x2B);
const DANGER_PRESSED: Color32 = Color32::from_rgb(0x2C, 0x14, 0x17);
const DANGER_BORDER: Color32 = Color32::from_rgb(0x70, 0x2C, 0x33);

const REPAINT_INTERVAL: Duration = Duration::from_millis(150);
const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_secs(2);
const PAIRED_FEEDBACK_DURATION: Duration = Duration::from_secs(6);

/// Apply the Deck dark theme and typography to both light/dark style slots.
pub fn install_style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        );
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(14.0, 8.0);
        style.spacing.interact_size = vec2(48.0, 36.0);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.animation_time = 0.12;

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.override_text_color = Some(TEXT);
        visuals.weak_text_color = Some(MUTED);
        visuals.panel_fill = BG;
        visuals.window_fill = SURFACE;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.window_corner_radius = CornerRadius::same(18);
        visuals.extreme_bg_color = WELL;
        visuals.text_edit_bg_color = Some(WELL);
        visuals.faint_bg_color = SURFACE;
        visuals.hyperlink_color = TEAL;
        visuals.warn_fg_color = AMBER;
        visuals.error_fg_color = DANGER_TEXT;
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x5E, 0xEA, 0xD4, 70);
        visuals.selection.stroke = Stroke::new(1.0, TEAL);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = SURFACE;
        widgets.noninteractive.weak_bg_fill = SURFACE;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.noninteractive.corner_radius = CornerRadius::same(12);

        widgets.inactive.bg_fill = RAISED;
        widgets.inactive.weak_bg_fill = RAISED;
        widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.inactive.corner_radius = CornerRadius::same(12);
        widgets.inactive.expansion = 0.0;

        widgets.hovered.bg_fill = RAISED_HOVER;
        widgets.hovered.weak_bg_fill = RAISED_HOVER;
        widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x38, 0x4C, 0x5C));
        widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.hovered.corner_radius = CornerRadius::same(12);
        widgets.hovered.expansion = 0.0;

        widgets.active.bg_fill = RAISED_PRESSED;
        widgets.active.weak_bg_fill = RAISED_PRESSED;
        widgets.active.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.active.corner_radius = CornerRadius::same(12);
        widgets.active.expansion = 0.0;

        widgets.open.bg_fill = RAISED;
        widgets.open.weak_bg_fill = RAISED;
        widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.open.fg_stroke = Stroke::new(1.0, TEXT);
        widgets.open.corner_radius = CornerRadius::same(12);
        widgets.open.expansion = 0.0;
    });
}

enum Screen {
    Starting,
    Running(HostInfo),
    Error { message: String },
}

#[derive(Default)]
struct DevicesState {
    devices: Vec<PairedDevice>,
    error: Option<String>,
    last_loaded: Option<Instant>,
    refresh_at: Option<Instant>,
    known_ids: Vec<String>,
    loaded_once: bool,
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
}

impl DeckApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: LaunchConfig) -> Self {
        install_style(&cc.egui_ctx);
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
        self.screen = Screen::Starting;
        self.uri = None;
        self.qr_cache = None;
        self.devices = DevicesState::default();
        self.just_paired = None;
        self.copied_at = None;
        self.scroll_to_approval = false;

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
    }

    fn handle_event(&mut self, event: HostEvent) {
        match event {
            HostEvent::Ready(info) => {
                self.uri = Some(info.initial_uri.clone());
                self.screen = Screen::Running(info);
                self.just_paired = None;
                self.devices = DevicesState::default();
                self.refresh_devices(false);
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
        let (pill_label, pill_dot, pill_text, status_word, status_color) = match &self.screen {
            Screen::Starting => ("Starting", AMBER, AMBER, "Starting…", AMBER),
            Screen::Running(_) => ("Running", SUCCESS, SUCCESS, "Running", SUCCESS),
            Screen::Error { .. } => ("Stopped", DANGER, DANGER_TEXT, "Not running", DANGER_TEXT),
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
                let brand_label = ui.label(
                    RichText::new("DECK HOST")
                        .size(11.5)
                        .color(TEAL)
                        .extra_letter_spacing(2.2),
                );
                if let Screen::Running(info) = &self.screen {
                    brand_label.on_hover_text(format!(
                        "Host id: {}\nSHA-256 fingerprint: {}",
                        info.host_id, info.fingerprint
                    ));
                }
                ui.label(
                    RichText::new("Connect your phone to this PC")
                        .size(12.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                ui.add_space(4.0);
                status_pill(ui, pill_label, pill_dot, pill_text);
            });
        });
        ui.add_space(2.0);
        ui.add(egui::Label::new(RichText::new(host_name).size(28.0).color(TEXT)).wrap());
        ui.add_space(2.0);
        ui.horizontal_top(|ui| {
            status_dot(ui, status_color, 4.0);
            ui.label(RichText::new(status_word).size(13.5).color(status_color));
            if let Screen::Running(info) = &self.screen
                && let Some(primary) = info.addresses.first()
            {
                ui.label(RichText::new(primary).monospace().size(13.0).color(TEXT));
                if info.addresses.len() > 1 {
                    ui.label(
                        RichText::new(format!("+{} more", info.addresses.len() - 1))
                            .size(12.0)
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
            ui.add_space(1.0);
            mode_chip(ui, mode, dev);
        }
    }

    fn render_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // The centering wrapper zeroes horizontal item spacing only for its
        // own layout; restore the normal gap for cards and rows inside.
        ui.spacing_mut().item_spacing.x = 8.0;
        self.ensure_qr();
        self.header(ui);
        ui.add_space(6.0);
        match &self.screen {
            Screen::Starting => self.render_starting(ui),
            Screen::Running(info) => {
                let info = info.clone();
                self.render_running(ui, &info, ctx);
            }
            Screen::Error { message } => {
                let message = message.clone();
                self.render_error(ui, &message, ctx);
            }
        }
        ui.add_space(6.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Closing this window stops the host.")
                    .size(12.0)
                    .color(MUTED),
            );
        });
        ui.add_space(4.0);
    }

    fn render_starting(&self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(24.0).color(TEAL));
                ui.add_space(2.0);
                remaining_column(ui, |ui| {
                    ui.label(RichText::new("Starting Deck Host…").size(20.0).color(TEXT));
                    ui.add(
                        egui::Label::new(
                            RichText::new("Opening the pairing service and PC sensors.")
                                .size(13.0)
                                .color(MUTED),
                        )
                        .wrap(),
                    );
                });
            });
            ui.add_space(6.0);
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
        self.pairing_card(ui, info, ctx);
        self.devices_card(ui, info);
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
                            .size(11.5)
                            .color(FAINT),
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

            ui.add_space(2.0);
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
                        DANGER_TEXT,
                    );
                }
            }

            ui.add_space(6.0);
            step_row(ui, 1, "Open Deck on your phone and tap Scan QR on PC.");
            step_row(ui, 2, "Scan this code, or copy and paste the pairing link below.");
            step_row(ui, 3, "Approve the pairing request that appears in this window.");

            ui.add_space(6.0);
            well_text_selectable(ui, &uri, BODY);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = if copied { "Copied" } else { "Copy link" };
                let text_color = if copied { SUCCESS } else { TEXT };
                let response = styled_button(
                    ui,
                    label,
                    text_color,
                    RAISED,
                    RAISED_HOVER,
                    RAISED_PRESSED,
                    Stroke::new(1.0, BORDER),
                    vec2(124.0, 38.0),
                    13.5,
                );
                if response.clicked() {
                    copy_clicked = true;
                }
                if copied {
                    ui.label(
                        RichText::new("Pairing link copied to clipboard")
                            .size(12.0)
                            .color(MUTED),
                    );
                }
            });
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

    fn devices_card(&mut self, ui: &mut egui::Ui, _info: &HostInfo) {
        let devices = &self.devices;
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.clone());
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_title(ui, "Paired devices");
                if !devices.devices.is_empty() {
                    count_badge(ui, devices.devices.len());
                }
            });
            if let Some(name) = &just_paired {
                ui.label(
                    RichText::new(format!("Paired {name}"))
                        .size(13.0)
                        .color(SUCCESS),
                );
            }
            if let Some(error) = &devices.error {
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Couldn't read paired devices: {error}"))
                            .size(12.5)
                            .color(DANGER_TEXT),
                    )
                    .wrap(),
                );
            }
            if devices.devices.is_empty() {
                if devices.error.is_none() {
                    ui.label(
                        RichText::new("No phones paired yet.")
                            .size(13.5)
                            .color(MUTED),
                    );
                }
            } else {
                for device in &devices.devices {
                    device_row(ui, device);
                }
            }
        });
    }

    fn render_error(&mut self, ui: &mut egui::Ui, message: &str, ctx: &egui::Context) {
        let mut restart = false;
        let mut quit = false;
        card()
            .fill(SURFACE)
            .stroke(Stroke::new(1.0, Color32::from_rgb(0x4A, 0x24, 0x29)))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_dot(ui, DANGER, 4.5);
                    ui.label(
                        RichText::new("Couldn't start Deck Host")
                            .size(22.0)
                            .color(TEXT),
                    );
                });
                muted_wrapped(
                    ui,
                    "Deck Host is not running. Fix the problem below, then choose Retry.",
                );
                ui.add_space(2.0);
                well_text_selectable(ui, message, DANGER_TEXT);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if styled_button(
                        ui,
                        "Retry",
                        TEAL_INK,
                        TEAL,
                        TEAL_HOVER,
                        TEAL_PRESSED,
                        Stroke::NONE,
                        vec2(128.0, 44.0),
                        14.5,
                    )
                    .clicked()
                    {
                        restart = true;
                    }
                    if styled_button(
                        ui,
                        "Quit",
                        TEXT,
                        RAISED,
                        RAISED_HOVER,
                        RAISED_PRESSED,
                        Stroke::new(1.0, BORDER),
                        vec2(104.0, 44.0),
                        14.5,
                    )
                    .clicked()
                    {
                        quit = true;
                    }
                });
            });
        if restart {
            self.restart_host();
        }
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for DeckApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        // Poll timers a few times per second so refreshed QR codes, approval
        // requests, and the paired-device list show up promptly without a
        // busy loop.
        ctx.request_repaint_after(REPAINT_INTERVAL);

        let panel_frame = egui::Frame::NONE
            .fill(BG)
            .inner_margin(Margin::symmetric(22, 18));
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(
                        egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {
                        let avail = ui.available_width();
                        let content_w = avail.min(680.0);
                        let offset = ((avail - content_w) * 0.5).max(0.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(offset);
                            ui.vertical(|ui| {
                                ui.set_width(content_w);
                                self.render_content(ui, &ctx);
                            });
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
        .fill(Color32::from_rgb(0x16, 0x21, 0x2A))
        .stroke(Stroke::new(1.5, AMBER))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                status_dot(ui, AMBER, 4.0);
                ui.label(
                    RichText::new("PAIRING REQUEST")
                        .size(11.5)
                        .color(AMBER)
                        .extra_letter_spacing(1.8),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new("Waiting for your decision")
                            .size(12.0)
                            .color(AMBER),
                    );
                });
            });
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new("Pairing request").size(21.0).color(TEXT)).wrap());
            ui.add_space(2.0);

            detail_row(ui, "Device", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&approval.device_name)
                            .size(14.0)
                            .color(TEXT),
                    )
                    .wrap(),
                );
            });
            detail_row(ui, "Address", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&approval.address)
                            .monospace()
                            .size(12.5)
                            .color(TEXT),
                    )
                    .wrap(),
                );
            });
            detail_row(ui, "Access", |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for label in access_labels(&approval.scopes) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        status_dot(ui, TEAL, 3.0);
                        ui.label(RichText::new(label).size(13.5).color(TEXT));
                    });
                }
            });

            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(Color32::from_rgb(0x20, 0x1D, 0x13))
                .stroke(Stroke::new(1.0, Color32::from_rgb(0x4E, 0x40, 0x18)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        status_dot(ui, AMBER, 3.5);
                        remaining_column(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Only approve if you just scanned or pasted a pairing code from this PC.",
                                    )
                                    .size(13.0)
                                    .color(TEXT),
                                )
                                .wrap(),
                            );
                        });
                    });
                });

            ui.add_space(10.0);
            let avail = ui.available_width();
            let gap = 10.0;
            let button_w = ((avail - gap) * 0.5).max(110.0);
            let button_size = vec2(button_w, 46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if styled_button(
                    ui,
                    "Approve",
                    TEAL_INK,
                    TEAL,
                    TEAL_HOVER,
                    TEAL_PRESSED,
                    Stroke::NONE,
                    button_size,
                    15.0,
                )
                .clicked()
                {
                    decision = Some(true);
                }
                if styled_button(
                    ui,
                    "Deny",
                    DANGER_TEXT,
                    DANGER_BG,
                    DANGER_HOVER,
                    DANGER_PRESSED,
                    Stroke::new(1.0, DANGER_BORDER),
                    button_size,
                    15.0,
                )
                .clicked()
                {
                    decision = Some(false);
                }
            });
            if more_waiting > 0 {
                let label = if more_waiting == 1 {
                    "1 more request is waiting.".to_string()
                } else {
                    format!("{more_waiting} more requests are waiting.")
                };
                ui.label(RichText::new(label).size(12.0).color(MUTED));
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

fn card() -> egui::Frame {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(18))
        .inner_margin(Margin::same(20))
}

fn brand_mark(ui: &mut egui::Ui) {
    let side = 40.0;
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let painter = ui.painter();
    let tile = Rect::from_min_size(rect.min, vec2(side, side));
    painter.rect_filled(
        tile,
        CornerRadius::same(12),
        Color32::from_rgb(0x10, 0x1D, 0x27),
    );
    painter.rect_stroke(
        tile,
        CornerRadius::same(12),
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x5E, 0xEA, 0xD4, 96)),
        StrokeKind::Inside,
    );
    for (offset_y, width, alpha) in [
        (10.0_f32, 20.0_f32, 255_u8),
        (17.0, 20.0, 190),
        (24.0, 12.0, 130),
    ] {
        let bar = Rect::from_min_size(rect.min + vec2(10.0, offset_y), vec2(width, 4.5));
        let color = Color32::from_rgba_unmultiplied(0x5E, 0xEA, 0xD4, alpha);
        painter.rect_filled(bar, CornerRadius::same(2), color);
    }
}

fn status_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let extent = radius * 2.0 + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(extent, extent), Sense::hover());
    ui.painter().circle_filled(rect.center(), radius, color);
}

fn status_pill(ui: &mut egui::Ui, label: &str, dot: Color32, text: Color32) {
    egui::Frame::NONE
        .fill(RAISED)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                status_dot(ui, dot, 3.5);
                ui.label(RichText::new(label).size(12.5).color(text));
            });
        });
}

fn mode_chip(ui: &mut egui::Ui, text: &str, dev: bool) {
    egui::Frame::NONE
        .fill(Color32::from_rgb(0x0F, 0x17, 0x1F))
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                status_dot(ui, if dev { AMBER } else { TEAL }, 3.0);
                ui.label(RichText::new(text).size(12.0).color(BODY));
            });
        });
}

fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(18.0).color(TEXT));
}

fn count_badge(ui: &mut egui::Ui, count: usize) {
    egui::Frame::NONE
        .fill(RAISED)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(count.to_string()).size(11.5).color(MUTED));
        });
}

fn muted_wrapped(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(MUTED)).wrap());
}

/// Fill the remaining width of a horizontal row with top-aligned, wrapping
/// content.
fn remaining_column<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width().max(80.0);
    ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::LEFT), |ui| {
        ui.set_max_width(width);
        add_contents(ui)
    })
    .inner
}

fn detail_row(ui: &mut egui::Ui, label: &str, add_value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(vec2(62.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.add_space(1.0);
            ui.label(RichText::new(label).size(12.0).color(MUTED));
        });
        remaining_column(ui, add_value);
    });
}

fn step_row(ui: &mut egui::Ui, number: u32, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let side = 20.0;
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        {
            let painter = ui.painter();
            painter.circle_filled(
                rect.center(),
                side * 0.5,
                Color32::from_rgba_unmultiplied(0x5E, 0xEA, 0xD4, 28),
            );
            painter.circle_stroke(
                rect.center(),
                side * 0.5 - 0.5,
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x5E, 0xEA, 0xD4, 96)),
            );
            painter.text(
                rect.center() + vec2(0.0, 0.5),
                Align2::CENTER_CENTER,
                number.to_string(),
                FontId::new(11.0, FontFamily::Proportional),
                TEAL,
            );
        }
        remaining_column(ui, |ui| {
            ui.add_space(1.0);
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(BODY)).wrap());
        });
    });
}

fn loopback_banner(ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(Color32::from_rgb(0x22, 0x1D, 0x11))
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x58, 0x45, 0x17)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                status_dot(ui, AMBER, 3.5);
                remaining_column(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new("Loopback only — real phones can't reach this PC.")
                                .size(13.0)
                                .color(AMBER),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Set bind = \"0.0.0.0:47653\" in config.toml (or launch with --bind 0.0.0.0:47653), then restart Deck Host.",
                            )
                            .size(12.5)
                            .color(Color32::from_rgb(0xD9, 0xCB, 0xA6)),
                        )
                        .wrap(),
                    );
                });
            });
        });
}

/// Darker "well" for selectable monospace text such as the pairing link or an
/// error message.
fn well_text_selectable(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(WELL)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(text).monospace().size(11.5).color(color))
                    .selectable(true)
                    .wrap(),
            );
        });
}

fn well_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(WELL)
        .stroke(Stroke::new(1.0, BORDER_SOFT))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).size(12.5).color(color)).wrap());
        });
}

fn device_row(ui: &mut egui::Ui, device: &PairedDevice) {
    ui.horizontal(|ui| {
        status_dot(ui, SUCCESS, 3.5);
        ui.add(egui::Label::new(RichText::new(&device.name).size(14.0).color(TEXT)).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(date) = format_paired_date(device.paired_at_ms) {
                ui.label(
                    RichText::new(format!("Paired {date}"))
                        .monospace()
                        .size(11.0)
                        .color(MUTED),
                );
            }
        });
    });
}

/// Deck-styled button. Colors are applied to the scoped widget states so
/// egui's built-in hover/press feedback still applies (an explicit
/// `Button::fill` would disable it).
#[allow(clippy::too_many_arguments)]
fn styled_button(
    ui: &mut egui::Ui,
    label: &str,
    text_color: Color32,
    fill: Color32,
    hover: Color32,
    pressed: Color32,
    stroke: Stroke,
    min_size: Vec2,
    text_size: f32,
) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (state, background) in [
            (&mut widgets.inactive, fill),
            (&mut widgets.hovered, hover),
            (&mut widgets.active, pressed),
        ] {
            state.bg_fill = background;
            state.weak_bg_fill = background;
            state.bg_stroke = stroke;
            state.corner_radius = CornerRadius::same(12);
            state.expansion = 0.0;
        }
        ui.add(
            egui::Button::new(RichText::new(label).size(text_size).color(text_color))
                .min_size(min_size),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}
