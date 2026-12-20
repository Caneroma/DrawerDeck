//! Control and status column: the brand header, the Checks card, the Settings
//! card and the paired devices. Narrow mode draws the header from here too, and
//! the other cards in its own order from app.rs.

use eframe::egui::{self, Align, Color32, Layout, RichText, vec2};

use crate::app::Screen;
use crate::checks::ChecksCard;
use crate::devices_card::{self, DeviceAction, DevicesState, RemovalState};
use crate::helpers::mode_label;
use crate::sections::{self, Section};
use crate::settings_card::SettingsCard;
use crate::theme::{self, accent, danger, display, muted, warning};
use crate::widgets::{brand_mark, micro_label, mode_chip, status_dot, status_pill};

/// Width of the section switcher on the compact bar.
const SWITCHER_WIDTH: f32 = 440.0;

/// Everything the wide left column reads or changes during one frame.
pub struct LeftColumn<'a> {
    pub screen: &'a Screen,
    pub launch_dev: bool,
    pub section: Section,
    pub checks: &'a mut ChecksCard,
    pub settings: &'a mut SettingsCard,
    pub devices: &'a DevicesState,
    pub removal: &'a RemovalState,
    pub just_paired: Option<&'a str>,
    pub brand: &'a egui::TextureHandle,
}

/// Draws the wide left column. On Connect it holds the big header, the section
/// switcher, the Checks card and the paired devices. The other sections use the
/// compact bar above the columns, so their left column holds only their own
/// cards: the settings card on Settings, the button list on Macros.
pub fn show(ui: &mut egui::Ui, column: LeftColumn<'_>) -> (Option<Section>, DeviceAction) {
    match column.section {
        Section::Connect => {
            header(ui, column.screen, column.launch_dev, column.brand);
            ui.add_space(14.0);
            let picked = sections::switcher(ui, column.section);
            ui.add_space(14.0);
            column.checks.show(ui, true);
            let device_action =
                devices_card::show(ui, column.devices, column.removal, column.just_paired);
            (picked, device_action)
        }
        Section::Settings => {
            column.settings.show(ui, host_name(column.screen));
            (None, DeviceAction::None)
        }
        Section::Macros | Section::Pages => (None, DeviceAction::None),
    }
}

/// Mark, PC name and status pill on one row. With `section` set (the wide
/// window outside Connect), the section switcher sits between the name and the
/// pill. Returns the section picked in that switcher.
pub fn compact_bar(
    ui: &mut egui::Ui,
    screen: &Screen,
    brand: &egui::TextureHandle,
    section: Option<Section>,
) -> Option<Section> {
    let status = status_of(screen);
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        brand_mark(ui, brand);
        ui.add(
            egui::Label::new(
                RichText::new(host_name(screen))
                    .font(display(20.0))
                    .color(theme::text()),
            )
            .truncate(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            status_pill(ui, status.pill_label, status.pill_dot, theme::text());
            if let Some(section) = section {
                ui.allocate_ui_with_layout(
                    vec2(SWITCHER_WIDTH, 40.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        picked = sections::switcher(ui, section);
                    },
                );
            }
        });
    });
    picked
}

/// Pill label and colours, and the status word, for a screen.
struct Status {
    pill_label: &'static str,
    pill_dot: Color32,
    word: &'static str,
    word_color: Color32,
}

fn status_of(screen: &Screen) -> Status {
    match screen {
        Screen::Starting => Status {
            pill_label: "Starting",
            pill_dot: warning(),
            word: "Starting…",
            word_color: warning(),
        },
        Screen::Running(_) => Status {
            pill_label: "Running",
            pill_dot: accent(),
            word: "Running",
            word_color: theme::text(),
        },
        Screen::Error { .. } => Status {
            pill_label: "Stopped",
            pill_dot: danger(),
            word: "Not running",
            word_color: danger(),
        },
    }
}

fn host_name(screen: &Screen) -> &str {
    match screen {
        Screen::Running(info) => info.host_name.as_str(),
        _ => "Open Deck",
    }
}

/// Brand row, host name, status row and mode chip.
pub fn header(ui: &mut egui::Ui, screen: &Screen, launch_dev: bool, brand: &egui::TextureHandle) {
    let status = status_of(screen);

    ui.horizontal(|ui| {
        brand_mark(ui, brand);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(3.0);
            let brand_label = micro_label(ui, "OPEN DECK", muted());
            if let Screen::Running(info) = screen {
                brand_label.on_hover_text(format!(
                    "Host id: {}\nSHA-256 fingerprint: {}",
                    info.host_id, info.fingerprint
                ));
            }
            ui.label(
                RichText::new("Connect your phone to this PC")
                    .size(12.5)
                    .color(muted()),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
            ui.add_space(4.0);
            status_pill(ui, status.pill_label, status.pill_dot, theme::text());
        });
    });
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            RichText::new(host_name(screen))
                .font(display(30.0))
                .color(theme::text()),
        )
        .wrap(),
    );
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        status_dot(ui, status.pill_dot, 4.0);
        ui.label(
            RichText::new(status.word)
                .size(13.5)
                .color(status.word_color),
        );
        if let Screen::Running(info) = screen
            && let Some(primary) = info.addresses.first()
        {
            ui.label(
                RichText::new(primary)
                    .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                    .color(theme::text()),
            );
            if info.addresses.len() > 1 {
                ui.label(
                    RichText::new(format!("+{} more", info.addresses.len() - 1))
                        .size(12.5)
                        .color(muted()),
                );
            }
        }
    });
    let (mode, dev) = match screen {
        Screen::Running(info) => (Some(info.mode_label.as_str()), info.dev),
        Screen::Starting if launch_dev => (Some(mode_label(true)), true),
        _ => (None, launch_dev),
    };
    if let Some(mode) = mode {
        ui.add_space(8.0);
        mode_chip(ui, mode, if dev { warning() } else { accent() });
    }
}
