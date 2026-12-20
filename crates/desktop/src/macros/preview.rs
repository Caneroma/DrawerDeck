//! How the button looks on the phone, drawn from the form as it is now.

use eframe::egui::{
    self, Align, CornerRadius, Layout, RichText, Sense, Stroke, TextureHandle, vec2,
};

use super::model::{DEFAULT_COLOUR, MacroForm, parse_hex};
use super::site_icon::ICON_SIZE;
use crate::palettes::mix;
use crate::theme::{self, muted, raised};

const TILE: f32 = 104.0;

/// The tile on the left and a sentence on the right. `icon` is the stored site
/// icon, drawn in place of the symbol.
pub fn phone_preview(ui: &mut egui::Ui, form: &MacroForm, icon: Option<&TextureHandle>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        tile(ui, form, icon);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                egui::RichText::new("On the phone")
                    .size(13.0)
                    .color(muted()),
            );
            ui.add(
                egui::Label::new(
                    RichText::new("This is how the button looks on a phone or tablet.")
                        .size(13.0)
                        .color(muted()),
                )
                .wrap(),
            );
        });
    });
}

fn tile(ui: &mut egui::Ui, form: &MacroForm, icon: Option<&TextureHandle>) {
    let (rect, _) = ui.allocate_exact_size(vec2(TILE, TILE), Sense::hover());
    let colour = parse_hex(&form.colour)
        .or_else(|| parse_hex(DEFAULT_COLOUR))
        .map_or(theme::muted(), |[r, g, b]| egui::Color32::from_rgb(r, g, b));
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(22), mix(raised(), colour, 0.16));
    painter.rect_stroke(
        rect,
        CornerRadius::same(22),
        Stroke::new(1.5, mix(raised(), colour, 0.55)),
        egui::StrokeKind::Inside,
    );
    match icon {
        Some(texture) => {
            let image_rect = egui::Rect::from_center_size(
                rect.center_top() + vec2(0.0, 36.0),
                vec2(ICON_SIZE, ICON_SIZE),
            );
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        None => {
            let symbol = if form.icon.trim().is_empty() {
                "•".to_string()
            } else {
                form.icon.trim().to_string()
            };
            painter.text(
                rect.center_top() + vec2(0.0, 30.0),
                egui::Align2::CENTER_CENTER,
                symbol,
                egui::FontId::new(28.0, egui::FontFamily::Monospace),
                colour,
            );
        }
    }
    let name = if form.label.trim().is_empty() {
        "Name".to_string()
    } else {
        form.label.trim().to_string()
    };
    let name_color = if form.label.trim().is_empty() {
        muted()
    } else {
        theme::text()
    };
    let label_rect = egui::Rect::from_min_max(
        rect.left_bottom() + vec2(8.0, -30.0),
        rect.right_bottom() - vec2(8.0, 8.0),
    );
    let mut label_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(label_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    label_ui.add(
        egui::Label::new(RichText::new(name).size(12.5).color(name_color))
            .truncate()
            .sense(Sense::hover()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_size_is_fixed_to_the_phone_button_proportion() {
        assert_eq!(TILE, 104.0);
    }
}
