//! The Icon row of a web-link button: the current image or symbol at 48 px,
//! and the actions that change it. Drawing only; the rules live in `site_icon.rs`.

use eframe::egui::{self, CornerRadius, RichText, Sense, Stroke, TextureHandle, vec2};

use super::fields::{error_line, field_label};
use super::site_icon::{FETCHING, ICON_SIZE, SAVE_FIRST};
use crate::theme::{self, muted, raised};
use crate::widgets::{Tone, pill_button};

/// What the person asked for on the Icon row this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconAction {
    None,
    Fetch,
    Remove,
    UseSymbol,
}

pub struct IconRow<'a> {
    /// The stored icon, decoded, when there is one.
    pub texture: Option<&'a TextureHandle>,
    /// The symbol shown when there is no icon.
    pub symbol: &'a str,
    /// Whether the button is saved; icons attach to saved buttons only.
    pub saved: bool,
    pub fetching: bool,
    /// A failure to show under the row.
    pub note: Option<&'a str>,
}

pub fn show(ui: &mut egui::Ui, row: IconRow<'_>) -> IconAction {
    let mut action = IconAction::None;
    field_label(ui, "Icon");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        image_or_symbol(ui, &row);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if !row.saved {
                ui.label(RichText::new(SAVE_FIRST).size(13.0).color(muted()));
                return;
            }
            if row.fetching {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(FETCHING).size(13.0).color(muted()));
                });
            } else if pill_button(ui, "Use the site's icon", Tone::Quiet, vec2(184.0, 36.0))
                .clicked()
            {
                action = IconAction::Fetch;
            }
            if row.texture.is_some() && !row.fetching {
                ui.horizontal(|ui| {
                    if pill_button(ui, "Remove icon", Tone::Quiet, vec2(132.0, 36.0)).clicked() {
                        action = IconAction::Remove;
                    }
                    if pill_button(ui, "Use a symbol instead", Tone::Quiet, vec2(190.0, 36.0))
                        .clicked()
                    {
                        action = IconAction::UseSymbol;
                    }
                });
            }
        });
    });
    error_line(ui, row.note);
    action
}

fn image_or_symbol(ui: &mut egui::Ui, row: &IconRow<'_>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ICON_SIZE, ICON_SIZE), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(12), raised());
    painter.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0, theme::muted()),
        egui::StrokeKind::Inside,
    );
    match row.texture {
        Some(texture) => {
            painter.image(
                texture.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        None => {
            let symbol = if row.symbol.trim().is_empty() {
                "•"
            } else {
                row.symbol.trim()
            };
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                symbol,
                egui::FontId::new(22.0, egui::FontFamily::Monospace),
                theme::text(),
            );
        }
    }
}
