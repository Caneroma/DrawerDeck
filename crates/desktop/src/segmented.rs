//! Segmented control: a row of equal segments in a well, one of them selected.
//! Used for the section switcher and anywhere a short fixed choice is shown.

use eframe::egui::{self, CornerRadius, Margin, Sense, Stroke, StrokeKind, vec2};

use crate::theme::{self, accent, line, muted, raised, well};

const HEIGHT: f32 = 36.0;
const SEGMENT_RADIUS: u8 = 10;
const WELL_PAD: f32 = 3.0;

/// Draws the control and returns the index of a segment the person clicked.
/// Clicking the selected segment returns nothing, because nothing changes.
pub fn segmented(ui: &mut egui::Ui, labels: &[&str], selected: usize) -> Option<usize> {
    let mut picked = None;
    let width = ui.available_width();
    egui::Frame::NONE
        .fill(well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(SEGMENT_RADIUS + 2))
        .inner_margin(Margin::same(WELL_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * WELL_PAD - 2.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal(|ui| {
                let count = labels.len().max(1) as f32;
                let segment_width = (ui.available_width() / count).floor();
                for (index, label) in labels.iter().enumerate() {
                    let is_selected = index == selected;
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(segment_width, HEIGHT), Sense::click());
                    let painter = ui.painter();
                    if is_selected {
                        painter.rect_filled(rect, CornerRadius::same(SEGMENT_RADIUS), raised());
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(SEGMENT_RADIUS),
                            Stroke::new(1.0, line()),
                            StrokeKind::Inside,
                        );
                    } else if response.hovered() {
                        painter.rect_filled(
                            rect,
                            CornerRadius::same(SEGMENT_RADIUS),
                            theme::highest(),
                        );
                    }
                    if response.has_focus() {
                        painter.rect_stroke(
                            rect.expand(2.0),
                            CornerRadius::same(SEGMENT_RADIUS + 2),
                            Stroke::new(1.5, accent()),
                            StrokeKind::Outside,
                        );
                    }
                    let color = if is_selected || response.hovered() {
                        theme::text()
                    } else {
                        muted()
                    };
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        *label,
                        egui::FontId::new(14.0, egui::FontFamily::Proportional),
                        color,
                    );
                    if response.clicked() && !is_selected {
                        picked = Some(index);
                    }
                }
            });
        });
    picked
}
