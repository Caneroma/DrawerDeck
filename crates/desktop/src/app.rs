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

use eframe::egui::{
    self, Align, Key, KeyboardShortcut, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke,
    UiBuilder, ViewportCommand, pos2, vec2,
};

use crate::checks::ChecksCard;
use crate::devices_card::{DeviceAction, DevicesState, RemovalState};
use crate::helpers::{QrMatrix, load_paired_devices};
use crate::host::{HostEvent, HostInfo, HostRuntime, LaunchConfig, UiApproval};
use crate::layout::{COLUMN_GAP, LayoutMode, column_widths, layout_mode};
use crate::left_column::{self, LeftColumn};
use crate::macros::view::MacrosView;
use crate::pages_layout::pages_max_width;
use crate::pages_view::PagesView;
use crate::right_column::{self, ApprovalDisplay, LinkCopy, PairingLayout, PairingView};
use crate::sections::{self, Section};
use crate::settings;
use crate::settings_card::SettingsCard;
use crate::theme::{self, accent, bg, body, danger, danger_edge, display, muted};
use crate::widgets::{
    Tone, card, detail_row, load_brand_mark, muted_wrapped, pill_button, remaining_column,
    section_title, status_dot, well_text_selectable,
};

const REPAINT_INTERVAL: Duration = Duration::from_millis(150);
const DEVICE_POLL_INTERVAL: Duration = Duration::from_secs(1);
const COPIED_FEEDBACK_DURATION: Duration = Duration::from_secs(2);
const PAIRED_FEEDBACK_DURATION: Duration = Duration::from_secs(6);
const REMOVED_FEEDBACK_DURATION: Duration = Duration::from_secs(4);
const CONTENT_MAX_WIDTH: f32 = 680.0;
const OUTER_MARGIN: i8 = 16;
/// Outer padding of the wide window, matching the gap between its columns.
const WIDE_OUTER_MARGIN: i8 = 20;
/// Widest starting or error card in the wide window.
const WIDE_CENTRED_MAX_WIDTH: f32 = 640.0;
/// Widest Settings column in the wide window.
const WIDE_SINGLE_MAX_WIDTH: f32 = 680.0;
const BACKGROUND_NOTE: &str =
    "Open Deck keeps running in the background. Quit from here to stop it.";
const STOPS_ON_CLOSE_NOTE: &str = "Closing this window stops the host.";

// Only one screen exists at a time, so the size gap costs nothing; boxing
// `HostInfo` would touch every match on `Screen::Running`.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Screen {
    Starting,
    Running(HostInfo),
    Error { message: String },
}

pub struct DeckApp {
    launch: LaunchConfig,
    /// The Open Deck mark as an egui texture, uploaded once at start-up.
    brand: egui::TextureHandle,
    screen: Screen,
    host: Option<HostRuntime>,
    events_rx: Option<Receiver<HostEvent>>,
    approvals_rx: Option<Receiver<UiApproval>>,
    pending: VecDeque<UiApproval>,
    uri: Option<String>,
    browser_url: Option<String>,
    qr_cache: Option<(String, Result<QrMatrix, String>)>,
    devices: DevicesState,
    just_paired: Option<(String, Instant)>,
    copied_at: Option<Instant>,
    scroll_to_approval: bool,
    checks: ChecksCard,
    settings: SettingsCard,
    /// The section shown while the host runs. Starting and error screens ignore it.
    section: Section,
    macros: MacrosView,
    pages: PagesView,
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
        let theme_id = settings::load(&launch.data_dir).theme_id;
        theme::install(&cc.egui_ctx, &theme_id);
        let settings = SettingsCard::load(&launch.data_dir);
        let section = Section::from_id(settings.last_section()).unwrap_or(Section::Connect);
        let minimized = launch.minimized;
        let brand = load_brand_mark(&cc.egui_ctx);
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
            devices: DevicesState::default(),
            just_paired: None,
            copied_at: None,
            scroll_to_approval: false,
            checks: ChecksCard::new(),
            settings,
            section,
            macros: MacrosView::new(),
            pages: PagesView::default(),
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
        self.browser_url = None;
        self.qr_cache = None;
        self.devices = DevicesState::default();
        self.just_paired = None;
        self.copied_at = None;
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
            self.background_note_shown = true;
        }
    }

    /// Shows `section` and remembers it for the next start. Unsaved page changes
    /// keep the Pages section open, with a line saying so.
    fn select_section(&mut self, section: Section) {
        if self.section == Section::Pages && section != Section::Pages && !self.pages.can_leave() {
            return;
        }
        self.section = section;
        self.settings.remember_section(section.id());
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

    /// The pairing link and its QR matrix. `ensure_qr` runs first every frame,
    /// so the cache always matches the current link.
    fn pairing_code(&self) -> Option<(&str, &Result<QrMatrix, String>)> {
        let uri = self.uri.as_deref()?;
        let (cached, matrix) = self.qr_cache.as_ref()?;
        (cached.as_str() == uri).then_some((uri, matrix))
    }

    fn copy_link(&mut self, ctx: &egui::Context, link: LinkCopy) {
        let text = match link {
            LinkCopy::Phone => self.uri.clone(),
            LinkCopy::Browser => self.browser_url.clone(),
        };
        if let Some(text) = text {
            ctx.copy_text(text);
            self.copied_at = Some(Instant::now());
        }
    }

    fn footer_note(&self) -> Option<&'static str> {
        if !self.settings.keep_running_on_close() {
            Some(STOPS_ON_CLOSE_NOTE)
        } else if self.background_note_shown {
            Some(BACKGROUND_NOTE)
        } else {
            None
        }
    }

    /// Draws the pairing request for the front request, if one is waiting, and
    /// applies the decision.
    fn approval_slot(&mut self, ui: &mut egui::Ui) {
        let Some(front) = self.pending.front() else {
            return;
        };
        let display = ApprovalDisplay {
            device_name: front.device_name.clone(),
            address: front.address.clone(),
            scopes: front.scopes.clone(),
            browser: front.browser,
        };
        let more_waiting = self.pending.len().saturating_sub(1);
        let decision =
            right_column::approval(ui, &display, more_waiting, &mut self.scroll_to_approval);
        if let Some(decision) = decision {
            self.respond_approval(decision);
        }
    }

    fn apply_device_action(&mut self, action: DeviceAction) {
        match action {
            DeviceAction::None => {}
            DeviceAction::Ask(id) => self.removal.ask_row(id),
            DeviceAction::Cancel => self.removal.cancel_row(),
            DeviceAction::Remove(id) => self.remove_device(&id),
            DeviceAction::AskAll => self.removal.ask_all(),
            DeviceAction::CancelAll => self.removal.cancel_all(),
            DeviceAction::RemoveAll => self.remove_all_devices(),
        }
    }

    /// Header, then the state's body: the starting card, the running cards in
    /// narrow order, or the error card.
    fn render_screen(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.spacing_mut().item_spacing.x = 8.0;
        let running = matches!(self.screen, Screen::Running(_));
        if running && self.section != Section::Connect {
            left_column::compact_bar(ui, &self.screen, &self.brand, None);
            ui.add_space(12.0);
        } else {
            left_column::header(ui, &self.screen, self.launch.dev, &self.brand);
            ui.add_space(14.0);
        }
        if running {
            if let Some(section) = sections::switcher(ui, self.section) {
                self.select_section(section);
            }
            ui.add_space(14.0);
        }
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
    }

    /// Narrow window: the whole screen in one centred column.
    fn render_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.render_screen(ui, ctx);
        ui.add_space(10.0);
        self.footer(ui, ctx);
        ui.add_space(4.0);
    }

    /// Narrow footer: Quit centred, with the closing note under it.
    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let note = self.footer_note();
        let mut quit = false;
        ui.vertical_centered(|ui| {
            if pill_button(ui, "Quit Open Deck", Tone::Quiet, vec2(184.0, 40.0)).clicked() {
                quit = true;
            }
            if let Some(note) = note {
                ui.add_space(6.0);
                ui.label(RichText::new(note).size(12.0).color(muted()));
            }
        });
        if quit {
            self.request_quit(ctx);
        }
    }

    /// Wide window footer: the note on the left, Quit on the right.
    fn footer_wide(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let note = self.footer_note();
        let mut quit = false;
        ui.horizontal(|ui| {
            if let Some(note) = note {
                ui.label(RichText::new(note).size(12.0).color(muted()));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "Quit Open Deck", Tone::Quiet, vec2(184.0, 40.0)).clicked() {
                    quit = true;
                }
            });
        });
        if quit {
            self.request_quit(ctx);
        }
    }

    fn render_starting(&self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(24.0).color(accent()));
                ui.add_space(2.0);
                remaining_column(ui, |ui| {
                    section_title(ui, "Starting Open Deck…");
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
                            .color(body()),
                    )
                    .wrap(),
                );
            });
        });
    }

    /// Narrow running body. Connect: Checks, pairing, paired devices. Settings:
    /// the settings card. Macros: the list, or the editor full width.
    fn render_running(&mut self, ui: &mut egui::Ui, info: &HostInfo, ctx: &egui::Context) {
        self.approval_slot(ui);
        match self.section {
            Section::Connect => {
                self.checks.show(ui, true);
                let view = PairingView {
                    info,
                    code: self.pairing_code(),
                    browser_url: self.browser_url.as_deref(),
                    copied: self.copied_at.is_some(),
                };
                if let Some(link) = right_column::pairing_card(ui, view, PairingLayout::Stacked) {
                    self.copy_link(ctx, link);
                }
                self.devices_card(ui);
            }
            Section::Settings => self.settings.show(ui, &info.host_name),
            Section::Macros => {
                let runtime = self.runtime_handle();
                self.macros.set_runtime(runtime);
                if let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) {
                    self.macros.narrow(ui, handles);
                }
            }
            Section::Pages => {
                if let Some(store) = self.host.as_ref().and_then(HostRuntime::layout) {
                    self.pages.show(ui, store);
                }
            }
        }
    }

    fn runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        self.host.as_ref().and_then(HostRuntime::runtime_handle)
    }

    fn devices_card(&mut self, ui: &mut egui::Ui) {
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.as_str());
        let action = crate::devices_card::show(ui, &self.devices, &self.removal, just_paired);
        self.apply_device_action(action);
    }

    fn render_error(&mut self, ui: &mut egui::Ui, message: &str, ctx: &egui::Context) {
        let mut restart = false;
        let mut quit = false;
        card()
            .stroke(Stroke::new(1.0, danger_edge()))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    status_dot(ui, danger(), 4.5);
                    ui.label(
                        RichText::new("Couldn't start Open Deck")
                            .font(display(22.0))
                            .color(theme::text()),
                    );
                });
                muted_wrapped(
                    ui,
                    "Open Deck is not running. Fix the problem below, then choose Retry.",
                );
                ui.add_space(4.0);
                well_text_selectable(ui, message, danger());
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

    /// Narrow layout: the single scrolling column that has been the window since
    /// the first release.
    fn show_narrow(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let panel_frame = egui::Frame::NONE
            .fill(bg())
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
                        let max_width = if self.section == Section::Pages {
                            pages_max_width(LayoutMode::Narrow)
                        } else {
                            CONTENT_MAX_WIDTH
                        };
                        centred_column(ui, max_width, |ui| {
                            self.render_content(ui, ctx);
                        });
                    });
            });
    }

    /// Wide layout: the footer spans the window. Outside Connect a compact bar
    /// with the mark, name, switcher and status runs across the top. Connect and
    /// Macros use two columns; Settings and Pages use one centred column.
    fn show_wide(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let footer_frame = egui::Frame::NONE
            .fill(bg())
            .inner_margin(Margin::symmetric(WIDE_OUTER_MARGIN, 12));
        egui::Panel::bottom("deck_footer")
            .frame(footer_frame)
            .show_separator_line(false)
            .show(ui, |ui| self.footer_wide(ui, ctx));

        if matches!(self.screen, Screen::Running(_)) && self.section != Section::Connect {
            let bar_frame = egui::Frame::NONE
                .fill(bg())
                .inner_margin(Margin::symmetric(WIDE_OUTER_MARGIN, 12));
            let picked = egui::Panel::top("deck_top_bar")
                .frame(bar_frame)
                .show_separator_line(false)
                .show(ui, |ui| {
                    left_column::compact_bar(ui, &self.screen, &self.brand, Some(self.section))
                })
                .inner;
            if let Some(section) = picked {
                self.select_section(section);
            }
        }

        let panel_frame = egui::Frame::NONE
            .fill(bg())
            .inner_margin(Margin::same(WIDE_OUTER_MARGIN));
        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ui, |ui| match &self.screen {
                Screen::Running(info)
                    if matches!(self.section, Section::Connect | Section::Macros) =>
                {
                    let info = info.clone();
                    self.wide_columns(ui, ctx, &info);
                }
                Screen::Running(info) => {
                    let info = info.clone();
                    self.wide_single(ui, ctx, &info);
                }
                _ => self.wide_centred(ui, ctx),
            });
    }

    /// Starting and error states in the wide window: one card column, centred.
    fn wide_centred(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(ui, |ui| {
                centred_column(ui, WIDE_CENTRED_MAX_WIDTH, |ui| {
                    self.render_screen(ui, ctx);
                });
            });
    }

    /// Settings and Pages in the wide window: one column, centred. Pages uses
    /// the page column width; Settings is narrower, like a form.
    fn wide_single(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        let max_width = if self.section == Section::Pages {
            pages_max_width(LayoutMode::Wide)
        } else {
            WIDE_SINGLE_MAX_WIDTH
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(ui, |ui| {
                centred_column(ui, max_width, |ui| {
                    self.render_running(ui, info, ctx);
                });
            });
    }

    /// Running state in the wide window. Left: header and the section's list or
    /// cards. Right: approval, then pairing or the macro editor. Each column
    /// scrolls on its own.
    fn wide_columns(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        let rect = ui.max_rect();
        ui.allocate_rect(rect, Sense::hover());
        let (left_width, right_width) = column_widths(rect.width(), COLUMN_GAP);
        let left_rect = Rect::from_min_size(rect.min, vec2(left_width, rect.height()));
        let right_rect = Rect::from_min_size(
            pos2(rect.min.x + left_width + COLUMN_GAP, rect.min.y),
            vec2(right_width, rect.height()),
        );
        let viewport_height = rect.height();

        let mut left = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_left_column")
                .max_rect(left_rect),
        );
        let runtime = self.runtime_handle();
        self.macros.set_runtime(runtime);
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.as_str());
        let (picked, device_action) = egui::ScrollArea::vertical()
            .id_salt("wide_left_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(&mut left, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let outcome = left_column::show(
                    ui,
                    LeftColumn {
                        screen: &self.screen,
                        launch_dev: self.launch.dev,
                        section: self.section,
                        checks: &mut self.checks,
                        settings: &mut self.settings,
                        devices: &self.devices,
                        removal: &self.removal,
                        just_paired,
                        brand: &self.brand,
                    },
                );
                if self.section == Section::Macros
                    && let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros)
                {
                    self.macros.list_column(ui, handles);
                }
                outcome
            })
            .inner;
        if let Some(section) = picked {
            self.select_section(section);
        }
        self.apply_device_action(device_action);

        let mut right = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_right_column")
                .max_rect(right_rect),
        );
        let copy_clicked = egui::ScrollArea::vertical()
            .id_salt("wide_right_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(&mut right, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                self.approval_slot(ui);
                if self.section == Section::Macros {
                    if let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) {
                        self.macros.editor_column(ui, handles);
                    }
                    return None;
                }
                let view = PairingView {
                    info,
                    code: self.pairing_code(),
                    browser_url: self.browser_url.as_deref(),
                    copied: self.copied_at.is_some(),
                };
                right_column::pairing_card(ui, view, PairingLayout::Wide { viewport_height })
            })
            .inner;
        if let Some(link) = copy_clicked {
            self.copy_link(ctx, link);
        }
    }
}

/// Centres a column of at most `max_width` pixels inside the available width.
fn centred_column(ui: &mut egui::Ui, max_width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    let content_w = ui.available_width().min(max_width);
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.allocate_ui_with_layout(vec2(content_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.set_width(content_w);
            add_contents(ui);
        });
    });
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

        match layout_mode(ui.available_width()) {
            LayoutMode::Narrow => self.show_narrow(ui, &ctx),
            LayoutMode::Wide => self.show_wide(ui, &ctx),
        }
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
