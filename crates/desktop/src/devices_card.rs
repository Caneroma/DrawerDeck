//! Paired devices card: the phone list, the inline Remove confirmation, and the
//! short result lines. The app owns the state and applies the returned action.

use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, vec2};

use crate::helpers::{PairedDevice, format_paired_date};
use crate::theme::{CREAM, DANGER, MUTED, SUCCESS};
use crate::widgets::{
    Tone, card, count_badge, muted_wrapped, pill_button, section_title, status_dot,
};

const ROW_BUTTON_SIZE: (f32, f32) = (96.0, 34.0);

#[derive(Default)]
pub struct DevicesState {
    pub devices: Vec<PairedDevice>,
    pub error: Option<String>,
    pub last_loaded: Option<Instant>,
    pub refresh_at: Option<Instant>,
    pub known_ids: Vec<String>,
    pub loaded_once: bool,
}

/// Removal UI state: which row is asking for confirmation and the last result.
#[derive(Default)]
pub struct RemovalState {
    /// Device id whose row currently shows the inline confirmation.
    pub pending: Option<String>,
    /// Name and time of the last successful removal, for the transient line.
    pub notice: Option<(String, Instant)>,
    pub error: Option<String>,
}

/// What the user asked for during one frame.
#[derive(Debug, PartialEq, Eq)]
pub enum DeviceAction {
    None,
    Ask(String),
    Cancel,
    Remove(String),
}

/// Confirmation text for one row. The name is already sanitised.
pub fn removal_prompt(name: &str) -> String {
    format!("Remove {name}?")
}

/// Transient line shown after a phone is removed.
pub fn removed_notice(name: &str) -> String {
    format!("Removed {name}")
}

/// Draws the card and reports the action requested by the user, if any.
pub fn show(
    ui: &mut egui::Ui,
    devices: &DevicesState,
    removal: &RemovalState,
    just_paired: Option<&str>,
) -> DeviceAction {
    let mut action = DeviceAction::None;
    card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            section_title(ui, "Paired devices");
            if !devices.devices.is_empty() {
                count_badge(ui, devices.devices.len());
            }
        });
        if let Some(name) = just_paired {
            ui.label(
                RichText::new(format!("Paired {name}"))
                    .size(13.0)
                    .color(SUCCESS),
            );
        }
        if let Some((name, _)) = &removal.notice {
            ui.label(
                RichText::new(removed_notice(name))
                    .size(13.0)
                    .color(SUCCESS),
            );
        }
        if let Some(error) = &removal.error {
            ui.add(egui::Label::new(RichText::new(error).size(12.5).color(DANGER)).wrap());
        }
        if let Some(error) = &devices.error {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Couldn't read paired devices: {error}"))
                        .size(12.5)
                        .color(DANGER),
                )
                .wrap(),
            );
        }
        if devices.devices.is_empty() {
            if devices.error.is_none() {
                muted_wrapped(ui, "No phones paired yet.");
            }
        } else {
            for device in &devices.devices {
                let confirming = removal.pending.as_deref() == Some(device.id.as_str());
                let row = device_row(ui, device, confirming);
                if row != DeviceAction::None {
                    action = row;
                }
            }
        }
    });
    action
}

fn device_row(ui: &mut egui::Ui, device: &PairedDevice, confirming: bool) -> DeviceAction {
    let mut action = DeviceAction::None;
    let (width, height) = ROW_BUTTON_SIZE;
    ui.horizontal(|ui| {
        status_dot(ui, SUCCESS, 3.5);
        if confirming {
            ui.add(
                egui::Label::new(
                    RichText::new(removal_prompt(&device.name))
                        .size(14.0)
                        .color(CREAM),
                )
                .truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "Remove", Tone::Danger, vec2(width, height)).clicked() {
                    action = DeviceAction::Remove(device.id.clone());
                }
                if pill_button(ui, "Cancel", Tone::Quiet, vec2(width, height)).clicked() {
                    action = DeviceAction::Cancel;
                }
            });
        } else {
            ui.add(
                egui::Label::new(RichText::new(&device.name).size(14.0).color(CREAM)).truncate(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill_button(ui, "Remove", Tone::Quiet, vec2(width, height)).clicked() {
                    action = DeviceAction::Ask(device.id.clone());
                }
                if let Some(date) = format_paired_date(device.paired_at_ms) {
                    ui.label(
                        RichText::new(format!("Paired {date}"))
                            .monospace()
                            .size(11.0)
                            .color(MUTED),
                    );
                }
            });
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_and_notice_copy_uses_the_device_name() {
        assert_eq!(removal_prompt("Pixel 9"), "Remove Pixel 9?");
        assert_eq!(removed_notice("Pixel 9"), "Removed Pixel 9");
    }
}
