//! What the page beside the sidebar draws: the section header and the body of
//! each section, and the starting and error cards. `app.rs` owns the state and
//! the host events; this file decides the layout for each section.

use std::time::Instant;

use eframe::egui::{self, Align, Id, Layout, Rect, Sense, UiBuilder, pos2, vec2};

use crate::app::{DeckApp, Screen};
use crate::device_model::now_unix_ms;
use crate::devices::{self, connect, request};
use crate::extras;
use crate::helpers::shown_request_name;
use crate::host::{HostInfo, HostRuntime};
use crate::look::notice::{self, Pressed};
use crate::notices::{self, Kind};
use crate::section_head::section_head;
use crate::sections::Section;
use crate::settings_section::SettingsView;
use crate::startup;

/// Widest single column of Settings and the starting card.
const COLUMN_MAX_WIDTH: f32 = 680.0;
/// The rows of the Pages section are 640px wide.
const EXTRAS_MAX_WIDTH: f32 = 640.0;
/// The Add a device card is 420px wide; "Your devices" takes the rest, 24px after it.
const ADD_CARD_WIDTH: f32 = 420.0;
const DEVICES_GAP: f32 = 24.0;
/// The narrowest "Your devices" column that still shows a row's name and Remove.
const DEVICES_LIST_MIN_WIDTH: f32 = 440.0;
/// Room above "Your devices" in the wide layout, so its heading lines up with "Add a device".
const WIDE_HEADING_TOP: f32 = 18.0;
/// Space between a section's head and its body (the mock's 16px).
const HEADER_GAP: f32 = 16.0;

/// Whether the window holds the info tiles' watch: while Your Decks is shown and the window is visible.
pub(crate) fn holds_info_watch(section: Section, visible: bool) -> bool {
    visible && section == Section::Decks
}

impl DeckApp {
    /// Holds the info tiles' watch while `holds_info_watch` says so, and lets it go when it does not.
    pub(crate) fn hold_info_watch(&mut self, visible: bool) {
        // The links of the Connections page are held by it, and only while it is seen.
        if !visible || self.section != Section::Connections {
            self.connections.watch.clear();
        }
        if !holds_info_watch(self.section, visible) {
            self.info_watch = None;
            return;
        }
        if self.info_watch.is_some() {
            return;
        }
        let service = self.host.as_ref().and_then(HostRuntime::infos);
        let runtime = self.runtime_handle();
        if let (Some(service), Some(runtime)) = (service, runtime) {
            let _enter = runtime.enter();
            self.info_watch = Some(service.watch_here());
        }
    }

    /// The page for the state: the starting words, the not-running words, or the section.
    pub(crate) fn render_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match &self.screen {
            Screen::Starting => {
                let now = Instant::now();
                if startup::starting_due(self.starting_since, now) {
                    startup::starting(ui);
                } else {
                    ctx.request_repaint_after(startup::START_DELAY);
                }
            }
            Screen::Error { message } => {
                let message = message.clone();
                match startup::not_running(ui, &message) {
                    Some(startup::StartAction::Quit) => self.request_quit(ctx),
                    Some(startup::StartAction::TryAgain) => self.restart_host(),
                    None => {}
                }
            }
            Screen::Running(info) => {
                let info = info.clone();
                self.render_section(ui, ctx, &info);
            }
        }
    }

    /// The section header, then the section body in the layout its width gets.
    fn render_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        // The guides of Connections cover the whole page, also a notice, as New button's sheet.
        let page = ui.available_rect_before_wrap().expand2(vec2(
            f32::from(crate::app::PAGE_MARGIN_SIDE),
            f32::from(crate::app::PAGE_MARGIN),
        ));
        if self.top_notice(ui, ctx, info) {
            // The section that was asked for is drawn from the next frame on.
            ui.ctx().request_repaint();
            return;
        }
        let section = self.section;
        // Devices takes two columns only when "Your devices" keeps room for its rows beside the card.
        let wide = section == Section::Devices
            && ui.available_width() >= ADD_CARD_WIDTH + DEVICES_GAP + DEVICES_LIST_MIN_WIDTH;
        let max_width = match section {
            Section::Pages => EXTRAS_MAX_WIDTH,
            _ if wide => f32::INFINITY,
            _ => COLUMN_MAX_WIDTH,
        };
        if section == Section::Decks {
            // Your Decks draws its own title, so that its column can start at the top.
            self.decks_body(ui, section.title(), section.sentence());
            return;
        }
        section_head(ui, section.title(), section.sentence(), |_| {});
        if section == Section::Connections {
            ui.add_space(HEADER_GAP);
            self.connections_body(ui, ctx, page);
            return;
        }
        // The layout puts its own item spacing after the head too: the gap is 16px in all.
        let own_spacing = if matches!(section, Section::Devices | Section::Pages) {
            ui.spacing().item_spacing.y
        } else {
            0.0
        };
        ui.add_space(HEADER_GAP - own_spacing);
        if wide {
            self.wide_columns(ui, ctx);
        } else {
            section_scroll(ui, max_width, |ui| self.section_body(ui, ctx, info));
        }
    }

    /// Your Decks: its title, the deck and the column lay out the whole page.
    fn decks_body(&mut self, ui: &mut egui::Ui, title: &str, line: &str) {
        let runtime = self.runtime_handle();
        self.buttons.blocked = self.quit_panel.is_open();
        let levels = self.host.as_ref().and_then(HostRuntime::levels);
        self.buttons.attach_levels(ui.ctx(), levels);
        self.buttons.infos = self.host.as_ref().and_then(HostRuntime::infos);
        // The lists and the games' pictures are read from the programs' links once the host runs.
        if let (Some(links), Some(runtime)) = (
            self.host.as_ref().and_then(HostRuntime::apps),
            self.runtime_handle(),
        ) {
            crate::buttons::way::app_pick::join(links, runtime, ui.ctx().clone());
        }
        self.buttons.layout = self.host.as_ref().and_then(HostRuntime::layout).cloned();
        if self.buttons.info_page_open() {
            self.refresh_info_page(ui.ctx());
        }
        if self.buttons.way_open() {
            self.refresh_connections(ui.ctx());
        }
        if let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) {
            self.buttons
                .show(ui, handles, runtime.as_ref(), title, line);
            self.remember_decks();
        }
        if let Some(section) = self.buttons.go_to.take() {
            self.show_section(section);
        }
    }

    /// The connections that are on, for the first page of the New button sheet: read while the sheet is open.
    fn refresh_connections(&mut self, ctx: &egui::Context) {
        use crate::buttons::way::connection;
        let handle = self.host.as_ref().and_then(HostRuntime::connections);
        let linked = self
            .host
            .as_ref()
            .and_then(HostRuntime::apps)
            .is_some_and(|apps| apps.discord_linked());
        let active = handle
            .as_ref()
            .map(|handle| connection::active_of(&handle.list(), &handle.programs(), linked))
            .unwrap_or_default();
        connection::set_active(active);
        // The preview of a release or workflow tile on its page reads the host's values.
        let service = self.host.as_ref().and_then(HostRuntime::infos);
        let runtime = self.runtime_handle();
        self.buttons
            .attach_info(service.as_ref(), runtime.as_ref(), ctx);
        if let (Some(handle), Some(runtime)) = (handle, self.runtime_handle()) {
            crate::connections::lists::join(handle, runtime, ctx.clone());
        }
    }

    /// What the info tile page shows of the PC: whether GitHub and the calendar are on,
    /// and the disks (read once, off the drawing).
    fn refresh_info_page(&mut self, ctx: &egui::Context) {
        use crate::buttons::way::info_page::{self, Links};
        let listed = self
            .host
            .as_ref()
            .and_then(HostRuntime::connections)
            .map(|handle| handle.list());
        info_page::set_links(listed.map(|listed| {
            let on = |id: &str| listed.iter().any(|item| item.id == id && item.on);
            Links {
                github: on(deck_host::connections::GITHUB),
                calendar: on(deck_host::connections::CALENDAR),
            }
        }));
        info_page::read_disks_once();
        let runtime = self.runtime_handle();
        let service = self.host.as_ref().and_then(HostRuntime::infos);
        self.buttons
            .attach_info(service.as_ref(), runtime.as_ref(), ctx);
    }

    /// The one notice on top of the open section. A request for Devices comes
    /// first, on every section but Devices; then the first thing that is wrong
    /// (`notices.rs`). Returns true when Look opened Devices.
    fn top_notice(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) -> bool {
        let request = (self.section != Section::Devices)
            .then(|| self.pending.front())
            .flatten()
            .map(|front| {
                request::notice(&shown_request_name(
                    &front.device_name,
                    &self.devices.devices,
                ))
            });
        let fix = notices::fake_step(self.checks.fix().clone());
        let facts = self.notice_facts(info);
        let (notice, kind) = match request {
            Some(notice) => (Some(notice), None),
            None => match notices::shown(&facts, &self.notices_later) {
                Some(kind) => {
                    let copied = self.checks.copied(std::time::Instant::now());
                    (Some(notices::build(kind, &facts, &fix, copied)), Some(kind))
                }
                None => (None, None),
            },
        };
        let pressed = notice::bar(ui, Id::NULL.with("section-notice"), notice.as_ref());
        match (kind, pressed) {
            (None, Some(Pressed::Button(0))) => {
                self.select_section(Section::Devices);
                true
            }
            (Some(kind), Some(pressed)) => {
                let command = notice.and_then(|notice| notice.command);
                self.press_notice(ctx, kind, pressed, command, info);
                false
            }
            _ => false,
        }
    }

    /// Applies a press on a notice: Later hides it until the next start, Open the
    /// folder opens the data folder, Allow and Try again start the permission step,
    /// Copy copies the command, OK records that the window's close was explained,
    /// and the update's buttons start their step.
    fn press_notice(
        &mut self,
        ctx: &egui::Context,
        kind: Kind,
        pressed: Pressed,
        command: Option<String>,
        info: &HostInfo,
    ) {
        match pressed {
            Pressed::Copy => {
                if let Some(command) = command {
                    self.checks.copy_command(ctx, &command);
                }
            }
            Pressed::Button(index) => {
                let facts = self.notice_facts(info);
                let fix = notices::fake_step(self.checks.fix().clone());
                match notices::choices(kind, &facts, &fix).get(index) {
                    Some(notices::Choice::Later) => self.notices_later.push(kind),
                    Some(notices::Choice::OpenFolder) => {
                        notices::open_folder(std::path::Path::new(&info.data_dir));
                    }
                    Some(notices::Choice::Allow | notices::Choice::TryAgain) => {
                        self.checks.allow_permission(&self.shell.waker);
                    }
                    Some(notices::Choice::Ok) => self.mark_kept_running_read(),
                    Some(notices::Choice::NotNow) => self.settings.mark_answer_offer_told(),
                    Some(notices::Choice::ShowMe) => {
                        self.settings.mark_answer_offer_told();
                        self.connections.wanted = Some(crate::connections::wanted::Wanted {
                            program: facts
                                .answer_offer
                                .map_or(notices::ANSWER_PROGRAMS[0], |offer| offer.program),
                            device: None,
                        });
                        self.select_section(Section::Connections);
                    }
                    Some(notices::Choice::Update(action)) => self.update_action(ctx, *action),
                    None => {}
                }
            }
        }
    }

    /// The offer to let a device answer an AI chat: one of Claude Code, OpenCode and Codex is found on this PC and on, a
    /// device is paired, no device can answer yet, and the offer was not answered before.
    fn answer_offer(&self) -> Option<notices::AnswerOffer> {
        if self.settings.answer_offer_told() || self.devices.devices.is_empty() {
            return None;
        }
        let handle = self.host.as_ref().and_then(HostRuntime::connections)?;
        let programs = handle.programs();
        let program = notices::offer_program(|name| {
            programs
                .iter()
                .any(|p| p.name == name && p.on && p.found != Some(false))
        })?;
        let asks = self.host.as_ref().and_then(HostRuntime::asks)?;
        if asks.devices().iter().any(|device| device.answers) {
            return None;
        }
        let tablets_only = self
            .devices
            .devices
            .iter()
            .all(|device| crate::device_model::picture_for(&device.name) == "device-tablet");
        Some(notices::AnswerOffer {
            tablets_only,
            program,
        })
    }

    /// What the notices are about right now, from the host, the checks, the
    /// permission step, the phones, the close button and the update.
    pub(crate) fn notice_facts(&self, info: &HostInfo) -> notices::Facts {
        let mut facts = notices::facts(
            info,
            self.checks.results().unwrap_or(&[]),
            self.checks.fix(),
            !self.devices.devices.is_empty(),
        );
        facts.kept_running = self.kept_running_due;
        facts.update = self.updates.bar();
        // The offer stands above Your Decks only.
        facts.answer_offer = (self.section == Section::Decks)
            .then(|| self.answer_offer())
            .flatten();
        facts
    }

    /// One column of a section. Devices: the Add a device card and "Your devices".
    /// Your Decks: drawn by `decks_body`. Pages: the phone's pages.
    /// Settings: the settings box, then Updates.
    fn section_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        match self.section {
            Section::Devices => {
                self.add_card(ui, ctx);
                ui.add_space(16.0);
                self.your_devices(ui);
            }
            // Drawn by `decks_body`, which `render_section` calls first.
            Section::Decks => {}
            Section::Pages => {
                if let Some(store) = self.host.as_ref().and_then(HostRuntime::layout) {
                    extras::show(ui, store, &mut self.extras);
                }
            }
            Section::Connections => {}
            Section::Settings => {
                let update = self.updates.settings_row();
                let view = SettingsView {
                    host_name: &info.host_name,
                    permission_missing: self.notice_facts(info).permission,
                    tray: self.shell.tray_ready(),
                    update: &update,
                };
                if let Some(action) = self.settings.show(ui, ctx, &view) {
                    self.settings_action(ctx, action);
                }
            }
        }
    }

    /// Devices in two independently scrolling columns: the Add a device card on
    /// the left, Your devices on the right.
    fn wide_columns(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let rect: Rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let left_width = ADD_CARD_WIDTH.min(rect.width());
        let right_width = (rect.width() - left_width - DEVICES_GAP).max(0.0);
        let left_rect = Rect::from_min_size(rect.min, vec2(left_width, rect.height()));
        let right_rect = Rect::from_min_size(
            pos2(rect.min.x + left_width + DEVICES_GAP, rect.min.y),
            vec2(right_width, rect.height()),
        );

        let mut left = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_left_column")
                .max_rect(left_rect),
        );
        let left_action = scroll_area("wide_left_scroll", &mut left, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            connect::add_card(ui, &self.pairing_view())
        });
        if let Some(action) = left_action {
            self.pairing_action(ctx, action);
        }

        let mut right = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_right_column")
                .max_rect(right_rect),
        );
        scroll_area("wide_right_scroll", &mut right, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            // The heading sits level with the title of the card beside it.
            ui.add_space(WIDE_HEADING_TOP);
            self.your_devices(ui);
        });
    }

    pub(crate) fn runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        self.host.as_ref().and_then(HostRuntime::runtime_handle)
    }

    /// The Add a device card. Copy link is the only button on it.
    pub(crate) fn add_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let action = connect::add_card(ui, &self.pairing_view());
        if let Some(action) = action {
            self.pairing_action(ctx, action);
        }
    }

    /// Connections: the list and the column of the chosen one, once the host runs.
    fn connections_body(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, page: Rect) {
        let Some(handle) = self.host.as_ref().and_then(HostRuntime::connections) else {
            return;
        };
        let asks = self.host.as_ref().and_then(HostRuntime::asks);
        let opencode = self.host.as_ref().and_then(HostRuntime::opencode);
        let apps = self.host.as_ref().and_then(HostRuntime::apps);
        // The sign-in and Disconnect of Discord spawn on the host's runtime from this frame.
        let runtime = self.runtime_handle();
        let _entered = runtime.as_ref().map(tokio::runtime::Handle::enter);
        let go = crate::connections::show(
            ui,
            ctx,
            page,
            &handle,
            asks.as_ref(),
            opencode.as_ref(),
            apps.as_ref(),
            &mut self.connections,
        );
        match go {
            Some(crate::connections::Go::Devices) => self.show_section(Section::Devices),
            Some(crate::connections::Go::MakeButton(words)) => {
                self.show_section(Section::Decks);
                self.buttons.open_way(ctx, words);
            }
            None => {}
        }
    }

    /// "Your devices": the notices, the waiting request on top, then one row per phone.
    pub(crate) fn your_devices(&mut self, ui: &mut egui::Ui) {
        devices::your_devices_heading(ui);
        self.approval_slot(ui);
        devices::your_devices_notices(ui, &self.removal);
        let action = devices::device_rows(ui, &self.devices, &self.removal, now_unix_ms());
        let ctx = ui.ctx().clone();
        self.apply_device_action(&ctx, action);
    }
}

/// A vertical scroll area whose content is one column of at most `max_width`.
/// A section's body in a scrolling column that starts at the left edge of the
/// content.
fn section_scroll(ui: &mut egui::Ui, max_width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(
            egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
        )
        .show(ui, |ui| {
            let content_w = ui.available_width().min(max_width);
            ui.allocate_ui_with_layout(vec2(content_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                ui.set_width(content_w);
                add_contents(ui);
            });
        });
}

/// A named scroll area inside a child column; returns what the content returns.
fn scroll_area<R>(
    id: &'static str,
    ui: &mut egui::Ui,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .scroll_bar_visibility(
            egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
        )
        .show(ui, add_contents)
        .inner
}

#[cfg(test)]
mod watch_tests {
    use super::*;

    #[test]
    fn the_watch_is_held_on_your_decks_while_the_window_is_visible_and_let_go_otherwise() {
        assert!(holds_info_watch(Section::Decks, true));
        assert!(
            !holds_info_watch(Section::Decks, false),
            "minimized or closed to the icon"
        );
        assert!(
            !holds_info_watch(Section::Connections, true),
            "another section"
        );
        assert!(
            !holds_info_watch(Section::Settings, true),
            "another section"
        );
    }
}
