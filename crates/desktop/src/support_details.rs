//! "Details for support" in Settings: the address, port, version and data
//! folder someone helping with a problem asks for. Collapsed by default. Each
//! value has its own Copy button. The rows are pure data; `show` draws them.

use eframe::egui::{self, RichText, vec2};

use crate::theme::{body, muted, sans_medium};
use crate::widgets::{Tone, mono, pill_button};

/// The version of this window, which is the version of the release.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const NO_ADDRESS: &str = "No network address found";
const LABEL_WIDTH: f32 = 96.0;
const COPY_WIDTH: f32 = 84.0;
const ROW_GAP: f32 = 12.0;
const LINE_HEIGHT: f32 = 20.0;

/// What the support block shows, taken from the running host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub addresses: Vec<String>,
    pub port: u16,
    pub data_dir: String,
}

/// One labelled value. `mono` values are addresses, numbers and paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub label: &'static str,
    pub value: String,
    pub mono: bool,
}

impl Details {
    /// The rows in display order: address, port, version, data folder.
    pub fn rows(&self) -> Vec<Row> {
        let address = if self.addresses.is_empty() {
            NO_ADDRESS.to_string()
        } else {
            self.addresses.join(", ")
        };
        vec![
            Row {
                label: "Address",
                value: address,
                mono: true,
            },
            Row {
                label: "Port",
                value: self.port.to_string(),
                mono: true,
            },
            Row {
                label: "Version",
                value: VERSION.to_string(),
                mono: true,
            },
            Row {
                label: "Data folder",
                value: self.data_dir.clone(),
                mono: true,
            },
        ]
    }
}

/// A fixed-width cell whose content sits at the left edge. `add_sized` would
/// centre a label inside its box, which is what made the rows look off.
fn left_cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        vec2(width, LINE_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        add,
    );
}

/// Draws the collapsed block. `copied` is the row whose Copy button was just
/// pressed, if its feedback is still showing. Returns the row asked to copy.
pub fn show(ui: &mut egui::Ui, details: &Details, copied: Option<usize>) -> Option<usize> {
    let mut copy = None;
    egui::CollapsingHeader::new(RichText::new("Details for support").font(sans_medium(15.0)))
        .id_salt("support_details")
        .default_open(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (index, row) in details.rows().iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = ROW_GAP;
                    left_cell(ui, LABEL_WIDTH, |ui| {
                        ui.label(RichText::new(row.label).size(13.0).color(muted()));
                    });
                    let value_width = (ui.available_width() - COPY_WIDTH - ROW_GAP).max(80.0);
                    left_cell(ui, value_width, |ui| {
                        ui.add(egui::Label::new(mono(&row.value, 12.5, body())).truncate())
                            .on_hover_text(&row.value);
                    });
                    let label = if copied == Some(index) {
                        "Copied"
                    } else {
                        "Copy"
                    };
                    if pill_button(ui, label, Tone::Quiet, vec2(COPY_WIDTH, 34.0)).clicked() {
                        copy = Some(index);
                    }
                });
            }
        });
    copy
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details(addresses: &[&str]) -> Details {
        Details {
            addresses: addresses.iter().map(|a| a.to_string()).collect(),
            port: 47653,
            data_dir: "/home/u/.local/share/deck".to_string(),
        }
    }

    #[test]
    fn rows_are_address_port_version_and_data_folder_in_order() {
        let rows = details(&["192.168.1.20:47653", "10.0.0.4:47653"]).rows();
        let labels: Vec<&str> = rows.iter().map(|row| row.label).collect();
        assert_eq!(labels, ["Address", "Port", "Version", "Data folder"]);
        assert_eq!(rows[0].value, "192.168.1.20:47653, 10.0.0.4:47653");
        assert_eq!(rows[1].value, "47653");
        assert_eq!(rows[2].value, VERSION);
        assert_eq!(rows[3].value, "/home/u/.local/share/deck");
        assert!(rows.iter().all(|row| row.mono));
    }

    #[test]
    fn an_empty_address_list_says_so_in_plain_words() {
        let rows = details(&[]).rows();
        assert_eq!(rows[0].value, "No network address found");
    }

    #[test]
    fn the_version_is_the_crate_version() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!VERSION.is_empty());
    }
}
