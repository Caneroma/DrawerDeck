//! What the page beside the sidebar draws: the section header and the body of
//! each section, and the starting and error cards. `app.rs` owns the state and
//! the host events; this file decides the layout for each section.

use eframe::egui::{self, Align, Layout, Rect, RichText, Sense, Stroke, UiBuilder, pos2, vec2};

use crate::app::{DeckApp, Screen};
use crate::device_model::now_unix_ms;
use crate::devices_card::{self, DeviceAction};
use crate::host::{HostInfo, HostRuntime};
use crate::layout::{COLUMN_GAP, LayoutMode, column_widths, layout_mode};
use crate::pages_layout::pages_max_width;
use crate::right_column::{self, PairingLayout};
use crate::sections::Section;
use crate::settings_card::SettingsView;
use crate::support_details::Details;
use crate::theme::{self, accent, danger, danger_edge, display};
use crate::widgets::{
    Tone, card, detail_row, muted_wrapped, page_header, pill_button, remaining_column,
    section_title, status_dot, well_text_selectable,
};

/// Widest single column of Connect, Macros, Settings and the starting card.
const COLUMN_MAX_WIDTH: f32 = 680.0;
/// Widest starting or error card.
const STATUS_CARD_MAX_WIDTH: f32 = 640.0;
/// Space between the section header and the body.
const HEADER_GAP: f32 = 24.0;

impl DeckApp {
    /// The page for the state: the starting card, the error card, or the section.
    pub(crate) fn render_content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match &self.screen {
            Screen::Starting => {
                scroll_column(ui, STATUS_CARD_MAX_WIDTH, |ui| self.render_starting(ui));
            }
            Screen::Error { message } => {
                let message = message.clone();
                scroll_column(ui, STATUS_CARD_MAX_WIDTH, |ui| {
                    self.render_error(ui, &message, ctx);
                });
            }
            Screen::Running(info) => {
                let info = info.clone();
                self.render_section(ui, ctx, &info);
            }
        }
    }

    /// The section header, then the section body in the layout its width gets.
    fn render_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        let section = self.section;
        let wide = layout_mode(ui.available_width()) == LayoutMode::Wide
            && matches!(section, Section::Connect | Section::Macros);
        let max_width = match section {
            Section::Pages => pages_max_width(layout_mode(ui.available_width())),
            _ if wide => f32::INFINITY,
            _ => COLUMN_MAX_WIDTH,
        };
        centred_column(ui, max_width, |ui| {
            page_header(ui, section.title(), section.sentence());
        });
        ui.add_space(HEADER_GAP);
        if wide {
            self.wide_columns(ui, ctx, info);
        } else {
            let viewport_height = ui.available_height();
            scroll_column(ui, max_width, |ui| {
                self.section_body(ui, ctx, info, viewport_height)
            });
        }
    }

    /// One column of a section: a pending pairing request, then the section.
    /// Connect: Checks banner, pairing and paired devices. Macros: the list.
    /// Pages: the page card. Settings: the settings card.
    fn section_body(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        info: &HostInfo,
        viewport_height: f32,
    ) {
        // A pairing request waits here whatever section is open, so it is never hidden.
        self.approval_slot(ui);
        match self.section {
            Section::Connect => {
                self.checks
                    .show(ui, info.bind_is_loopback, network_problem_shown(info));
                let view = self.pairing_view(info);
                let layout = PairingLayout::Stacked { viewport_height };
                let action = right_column::pairing_card(ui, view, layout);
                if let Some(action) = action {
                    self.pairing_action(ctx, action);
                }
                self.devices_card(ui);
            }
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
            Section::Settings => {
                let details = support_details_for(info);
                let view = SettingsView {
                    host_name: &info.host_name,
                    details: &details,
                    dev: info.dev,
                };
                self.settings.show(ui, &view);
            }
            Section::Updates => self.updates_section(ui, ctx),
        }
    }

    /// Connect and Macros in two independently scrolling columns. Connect: the
    /// Checks banner and paired devices on the left; approval and pairing on the
    /// right. Macros: the button list on the left and the editor on the right.
    fn wide_columns(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, info: &HostInfo) {
        let rect: Rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let (left_width, right_width) = column_widths(rect.width(), COLUMN_GAP);
        let left_rect = Rect::from_min_size(rect.min, vec2(left_width, rect.height()));
        let right_rect = Rect::from_min_size(
            pos2(rect.min.x + left_width + COLUMN_GAP, rect.min.y),
            vec2(right_width, rect.height()),
        );
        let viewport_height = rect.height();
        let macros_section = self.section == Section::Macros;

        let mut left = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_left_column")
                .max_rect(left_rect),
        );
        let runtime = self.runtime_handle();
        self.macros.set_runtime(runtime);
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.as_str());
        let device_action = scroll_area("wide_left_scroll", &mut left, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if macros_section {
                if let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) {
                    self.macros.list_column(ui, handles);
                }
                return DeviceAction::None;
            }
            self.checks
                .show(ui, info.bind_is_loopback, network_problem_shown(info));
            devices_card::show(ui, &self.devices, &self.removal, just_paired, now_unix_ms())
        });
        self.apply_device_action(device_action);

        let mut right = ui.new_child(
            UiBuilder::new()
                .id_salt("wide_right_column")
                .max_rect(right_rect),
        );
        let action = scroll_area("wide_right_scroll", &mut right, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            self.approval_slot(ui);
            if macros_section {
                if let Some(handles) = self.host.as_ref().and_then(HostRuntime::macros) {
                    self.macros.editor_column(ui, handles);
                }
                return None;
            }
            let view = self.pairing_view(info);
            right_column::pairing_card(ui, view, PairingLayout::Wide { viewport_height })
        });
        if let Some(action) = action {
            self.pairing_action(ctx, action);
        }
    }

    pub(crate) fn runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        self.host.as_ref().and_then(HostRuntime::runtime_handle)
    }

    pub(crate) fn devices_card(&mut self, ui: &mut egui::Ui) {
        let just_paired = self.just_paired.as_ref().map(|(name, _)| name.as_str());
        let action =
            devices_card::show(ui, &self.devices, &self.removal, just_paired, now_unix_ms());
        self.apply_device_action(action);
    }

    fn render_starting(&self, ui: &mut egui::Ui) {
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(24.0).color(accent()));
                ui.add_space(2.0);
                remaining_column(ui, |ui| {
                    section_title(ui, "Starting Open Deck…");
                    muted_wrapped(ui, "Getting Open Deck ready on this PC.");
                });
            });
            ui.add_space(8.0);
            detail_row(ui, "Folder", |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(self.launch.data_dir.display().to_string())
                            .monospace()
                            .size(12.0)
                            .color(theme::body()),
                    )
                    .wrap(),
                );
            });
        });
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
}

/// The support details the Settings card shows, from the running host.
/// The network problem is shown only when no LAN address is known and the host
/// is not in dev mode.
pub(crate) fn network_problem_shown(info: &HostInfo) -> bool {
    info.addresses.is_empty() && !info.dev
}

fn support_details_for(info: &HostInfo) -> Details {
    Details {
        addresses: info.addresses.clone(),
        port: info.port,
        data_dir: info.data_dir.clone(),
    }
}

/// A vertical scroll area whose content is one column of at most `max_width`.
fn scroll_column(ui: &mut egui::Ui, max_width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .scroll_bar_visibility(
            egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
        )
        .show(ui, |ui| centred_column(ui, max_width, add_contents));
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

/// Centres a column of at most `max_width` pixels inside the available width.
pub(crate) fn centred_column(
    ui: &mut egui::Ui,
    max_width: f32,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let content_w = ui.available_width().min(max_width);
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.allocate_ui_with_layout(vec2(content_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.set_width(content_w);
            add_contents(ui);
        });
    });
}
