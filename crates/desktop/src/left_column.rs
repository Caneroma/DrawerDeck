//! Control and status column: the brand header, the Checks card, the Settings
//! card and the paired devices. Narrow mode draws the header from here too, and
//! the other cards in its own order from app.rs.

use eframe::egui::{self, Align, Layout, RichText};

use crate::app::Screen;
use crate::checks::ChecksCard;
use crate::devices_card::{self, DeviceAction, DevicesState, RemovalState};
use crate::helpers::mode_label;
use crate::sections::{self, Section};
use crate::settings_card::SettingsCard;
use crate::theme::{self, accent, danger, display, muted, warning};
use crate::widgets::{brand_mark, micro_label, mode_chip, status_dot, status_pill};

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

/// Draws the wide left column: the header and section switcher, then the
/// section's own cards. Returns the section picked in the switcher, and the
/// paired-devices request, which the caller applies. The Macros section adds
/// its list below this, from the caller.
pub fn show(ui: &mut egui::Ui, column: LeftColumn<'_>) -> (Option<Section>, DeviceAction) {
    header(ui, column.screen, column.launch_dev, column.brand);
    ui.add_space(14.0);
    let picked = sections::switcher(ui, column.section);
    ui.add_space(14.0);
    let device_action = match column.section {
        Section::Connect => {
            column.checks.show(ui, true);
            devices_card::show(ui, column.devices, column.removal, column.just_paired)
        }
        Section::Settings => {
            column.settings.show(ui);
            DeviceAction::None
        }
        Section::Macros | Section::Pages => DeviceAction::None,
    };
    (picked, device_action)
}

/// Brand row, host name, status row and mode chip.
pub fn header(ui: &mut egui::Ui, screen: &Screen, launch_dev: bool, brand: &egui::TextureHandle) {
    let (pill_label, pill_dot, status_word, status_word_color) = match screen {
        Screen::Starting => ("Starting", warning(), "Starting…", warning()),
        Screen::Running(_) => ("Running", accent(), "Running", theme::text()),
        Screen::Error { .. } => ("Stopped", danger(), "Not running", danger()),
    };
    let host_name = match screen {
        Screen::Running(info) => info.host_name.as_str(),
        _ => "Deck Host",
    };

    ui.horizontal(|ui| {
        brand_mark(ui, brand);
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add_space(3.0);
            let brand_label = micro_label(ui, "OPEN DECK HOST", muted());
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
            status_pill(ui, pill_label, pill_dot, theme::text());
        });
    });
    ui.add_space(8.0);
    ui.add(
        egui::Label::new(
            RichText::new(host_name)
                .font(display(30.0))
                .color(theme::text()),
        )
        .wrap(),
    );
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        status_dot(ui, pill_dot, 4.0);
        ui.label(
            RichText::new(status_word)
                .size(13.5)
                .color(status_word_color),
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
