//! Field widgets for the macro form: labelled text, the group dropdown, the
//! symbol picker and the colour swatches. Each draws one field and returns
//! whether its value changed this frame.

use eframe::egui::{
    self, Align, CornerRadius, Layout, Margin, RichText, Sense, Stroke, TextEdit, vec2,
};

use super::layout::icon_columns;
use super::model::{MAX_ICON_CHARS, SWATCHES, parse_hex};
use super::presets::ICON_ROWS;
use crate::theme::{self, accent, danger, line, muted};
use crate::widgets::mono;

const NEW_GROUP_CHOICE: &str = "New group...";
const NO_GROUP_TEXT: &str = "No group";
const SWATCH_SIZE: f32 = 26.0;
const ICON_CELL: f32 = 40.0;

/// Label above a field: sentence case, in the sans face.
pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(13.0).color(muted()));
    ui.add_space(4.0);
}

/// Error sentence under a field. Nothing is drawn when there is no error.
pub fn error_line(ui: &mut egui::Ui, message: Option<&str>) {
    if let Some(message) = message {
        ui.add_space(4.0);
        ui.add(egui::Label::new(RichText::new(message).size(13.0).color(danger())).wrap());
    }
}

/// Single-line text field across the available width.
pub fn text_line(ui: &mut egui::Ui, value: &mut String, hint: &str) -> bool {
    let response = ui.add(
        TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(ui.available_width())
            .margin(Margin::symmetric(10, 8)),
    );
    response.changed()
}

/// Group dropdown: the groups already in the file, "No group", and "New group..."
/// which switches to a text box. `typing` is true while that box is in use.
pub fn group_field(
    ui: &mut egui::Ui,
    group: &mut String,
    groups: &[String],
    typing: &mut bool,
) -> bool {
    let mut changed = false;
    let shown = if group.is_empty() {
        NO_GROUP_TEXT.to_string()
    } else {
        group.clone()
    };
    let width = ui.available_width();
    egui::ComboBox::from_id_salt("macro_group")
        .width(width)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(group.is_empty() && !*typing, NO_GROUP_TEXT)
                .clicked()
            {
                group.clear();
                *typing = false;
                changed = true;
            }
            for existing in groups {
                if ui.selectable_label(group == existing, existing).clicked() {
                    *group = existing.clone();
                    *typing = false;
                    changed = true;
                }
            }
            if ui.selectable_label(*typing, NEW_GROUP_CHOICE).clicked() {
                *typing = true;
            }
        });
    if *typing {
        ui.add_space(6.0);
        changed |= text_line(ui, group, "Name for the new group");
    }
    changed
}

/// The symbol shown on the phone button: a button that opens a grid of
/// presets, and a short text box for anything else (4 characters at most).
pub fn icon_field(ui: &mut egui::Ui, icon: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        let shown = if icon.is_empty() {
            RichText::new("None").size(13.0).color(muted())
        } else {
            mono(icon.as_str(), 20.0, theme::text())
        };
        let button = ui.add(
            egui::Button::new(shown)
                .min_size(vec2(56.0, 40.0))
                .corner_radius(CornerRadius::same(12)),
        );
        let mut picked = None;
        egui::Popup::from_toggle_button_response(&button).show(|ui| {
            let columns = icon_columns(ICON_CELL * 8.0);
            let symbols: Vec<&str> = ICON_ROWS.iter().flatten().copied().collect();
            for row in symbols.chunks(columns) {
                ui.horizontal(|ui| {
                    for symbol in row {
                        let cell = egui::Button::new(mono(symbol, 18.0, theme::text()))
                            .min_size(vec2(ICON_CELL - 4.0, ICON_CELL - 4.0));
                        if ui.add(cell).clicked() {
                            picked = Some((*symbol).to_string());
                        }
                    }
                });
            }
        });
        if let Some(symbol) = picked {
            *icon = symbol;
            changed = true;
            egui::Popup::close_all(ui.ctx());
        }
        ui.add_space(8.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("Or type a symbol")
                    .size(13.0)
                    .color(muted()),
            );
            ui.add_space(4.0);
            let response = ui.add(
                TextEdit::singleline(icon)
                    .char_limit(MAX_ICON_CHARS)
                    .font(egui::FontId::new(16.0, egui::FontFamily::Monospace))
                    .desired_width(120.0)
                    .margin(Margin::symmetric(8, 6)),
            );
            changed |= response.changed();
        });
    });
    changed
}

/// Eight colour swatches and the hex value. A swatch that matches the value
/// has a ring around it.
pub fn colour_field(ui: &mut egui::Ui, colour: &mut String) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for swatch in SWATCHES {
            let selected = colour.eq_ignore_ascii_case(swatch);
            let (rect, response) =
                ui.allocate_exact_size(vec2(SWATCH_SIZE, SWATCH_SIZE), Sense::click());
            let painter = ui.painter();
            let [r, g, b] = parse_hex(swatch).unwrap_or([0, 0, 0]);
            let fill = egui::Color32::from_rgb(r, g, b);
            painter.circle_filled(rect.center(), SWATCH_SIZE * 0.36, fill);
            if selected {
                painter.circle_stroke(
                    rect.center(),
                    SWATCH_SIZE * 0.5 - 1.0,
                    Stroke::new(2.0, accent()),
                );
            } else if response.hovered() {
                painter.circle_stroke(
                    rect.center(),
                    SWATCH_SIZE * 0.5 - 1.0,
                    Stroke::new(1.0, line()),
                );
            }
            if response.clicked() && !selected {
                *colour = swatch.to_string();
                changed = true;
            }
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Hex").size(13.0).color(muted()));
        changed |= ui
            .add(
                TextEdit::singleline(colour)
                    .char_limit(7)
                    .desired_width(96.0)
                    .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                    .margin(Margin::symmetric(8, 5)),
            )
            .changed();
    });
    changed
}

/// Ask-before-running switch: the same switch as the Settings card.
pub fn toggle(ui: &mut egui::Ui, label: &str, detail: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(14.5).color(theme::text()));
            ui.label(RichText::new(detail).size(12.5).color(muted()));
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if crate::switch::switch(ui, label, value) {
                changed = true;
            }
        });
    });
    changed
}

/// A card-like well behind a block of a field, used for the script text and the preview.
pub fn well_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(theme::well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 8))
}
