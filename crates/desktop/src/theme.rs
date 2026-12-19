//! Palette, fonts, egui style and the key-mark geometry for the desktop window.
//!
//! The ground is warm ink and the text is cream. The lime accent marks "act
//! here" and "live" only. Green, amber and red are reserved for status.

use std::iter;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    vec2,
};

pub const INK: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0A);
pub const WELL: Color32 = Color32::from_rgb(0x0D, 0x0E, 0x0B);
pub const SURFACE: Color32 = Color32::from_rgb(0x15, 0x16, 0x13);
pub const RAISED: Color32 = Color32::from_rgb(0x1C, 0x1D, 0x19);
pub const HIGHEST: Color32 = Color32::from_rgb(0x26, 0x27, 0x21);
pub const CREAM: Color32 = Color32::from_rgb(0xF3, 0xF1, 0xE8);
pub const BODY: Color32 = Color32::from_rgb(0xD5, 0xD3, 0xC8);
pub const MUTED: Color32 = Color32::from_rgb(0xA3, 0xA5, 0x99);
pub const LINE: Color32 = Color32::from_rgba_unmultiplied_const(0xF3, 0xF1, 0xE8, 26);
pub const LINE_STRONG: Color32 = Color32::from_rgba_unmultiplied_const(0xF3, 0xF1, 0xE8, 46);

pub const LIME: Color32 = Color32::from_rgb(0xDA, 0xFA, 0x9C);
pub const LIME_HOVER: Color32 = Color32::from_rgb(0xE8, 0xFF, 0xBE);
pub const LIME_PRESSED: Color32 = Color32::from_rgb(0xC4, 0xE6, 0x85);

pub const SUCCESS: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);
pub const AMBER: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);
pub const AMBER_WASH: Color32 = Color32::from_rgba_unmultiplied_const(0xFB, 0xBF, 0x24, 22);
pub const AMBER_EDGE: Color32 = Color32::from_rgba_unmultiplied_const(0xFB, 0xBF, 0x24, 96);
pub const DANGER_WASH: Color32 = Color32::from_rgba_unmultiplied_const(0xF8, 0x71, 0x71, 22);
pub const DANGER_WASH_HOVER: Color32 = Color32::from_rgba_unmultiplied_const(0xF8, 0x71, 0x71, 40);
pub const DANGER_EDGE: Color32 = Color32::from_rgba_unmultiplied_const(0xF8, 0x71, 0x71, 110);

pub const CARD_RADIUS: u8 = 18;
pub const WELL_RADIUS: u8 = 12;

const FUNNEL_SANS: &[u8] = include_bytes!("../../../packaging/fonts/funnel-sans-v3-latin.ttf");
const FUNNEL_DISPLAY: &[u8] =
    include_bytes!("../../../packaging/fonts/funnel-display-v3-latin.ttf");
const MARTIAN_MONO: &[u8] = include_bytes!("../../../packaging/fonts/martian-mono-v6-latin.ttf");

const SANS_KEY: &str = "funnel-sans";
const DISPLAY_KEY: &str = "funnel-display";
const MONO_KEY: &str = "martian-mono";
const DISPLAY_FAMILY: &str = "Funnel Display";

/// Key mark in a 108 by 108 design space: a 2 by 2 grid of rounded keys on an
/// ink tile. The top-right key is the lime accent. The same geometry is used by
/// the header mark and by the window icon.
pub const MARK_UNITS: f32 = 108.0;
pub const MARK_KEY_SIZE: f32 = 28.0;
pub const MARK_KEY_RADIUS: f32 = 8.0;
pub const MARK_TILE_RADIUS: f32 = 0.22 * MARK_UNITS;
pub const MARK_KEYS: [(f32, f32, Color32); 4] = [
    (23.0, 23.0, CREAM),
    (57.0, 23.0, LIME),
    (23.0, 57.0, CREAM),
    (57.0, 57.0, CREAM),
];

/// Font family for headings and large labels.
pub fn display_family() -> FontFamily {
    FontFamily::Name(Arc::from(DISPLAY_FAMILY))
}

/// Display font at `size` points.
pub fn display(size: f32) -> FontId {
    FontId::new(size, display_family())
}

/// Colour of the key mark at a point in design units, or `None` outside the tile.
pub fn mark_color_at(ux: f32, uy: f32) -> Option<Color32> {
    if !rounded_rect_contains(ux, uy, 0.0, 0.0, MARK_UNITS, MARK_UNITS, MARK_TILE_RADIUS) {
        return None;
    }
    for (x, y, color) in MARK_KEYS {
        if rounded_rect_contains(ux, uy, x, y, MARK_KEY_SIZE, MARK_KEY_SIZE, MARK_KEY_RADIUS) {
            return Some(color);
        }
    }
    Some(INK)
}

fn rounded_rect_contains(
    px: f32,
    py: f32,
    x0: f32,
    y0: f32,
    width: f32,
    height: f32,
    radius: f32,
) -> bool {
    let (x1, y1) = (x0 + width, y0 + height);
    if px < x0 || px > x1 || py < y0 || py > y1 {
        return false;
    }
    let cx = px.clamp(x0 + radius, x1 - radius);
    let cy = py.clamp(y0 + radius, y1 - radius);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy <= radius * radius
}

/// Install the Deck fonts and dark style on the context.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    install_style(ctx);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let default_sans = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    for (key, bytes) in [
        (SANS_KEY, FUNNEL_SANS),
        (DISPLAY_KEY, FUNNEL_DISPLAY),
        (MONO_KEY, MARTIAN_MONO),
    ] {
        fonts
            .font_data
            .insert(key.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    // Each family keeps egui's default fonts after the Deck face, so glyphs
    // the Deck faces lack (symbols, emoji) still render.
    let sans = prepend(SANS_KEY, &default_sans);
    fonts
        .families
        .insert(FontFamily::Proportional, sans.clone());
    fonts
        .families
        .insert(FontFamily::Monospace, prepend(MONO_KEY, &default_mono));
    fonts
        .families
        .insert(display_family(), prepend(DISPLAY_KEY, &sans));

    ctx.set_fonts(fonts);
}

fn prepend(first: &str, rest: &[String]) -> Vec<String> {
    iter::once(first.to_owned())
        .chain(rest.iter().cloned())
        .collect()
}

fn install_style(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles.insert(TextStyle::Heading, display(22.0));
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        );
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(16.0, 10.0);
        style.spacing.interact_size = vec2(48.0, 36.0);
        style.spacing.scroll = egui::style::ScrollStyle::thin();
        style.animation_time = 0.12;

        let visuals = &mut style.visuals;
        visuals.dark_mode = true;
        visuals.override_text_color = Some(CREAM);
        visuals.weak_text_color = Some(MUTED);
        visuals.panel_fill = INK;
        visuals.window_fill = SURFACE;
        visuals.window_stroke = Stroke::new(1.0, LINE);
        visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
        visuals.extreme_bg_color = WELL;
        visuals.text_edit_bg_color = Some(WELL);
        visuals.faint_bg_color = SURFACE;
        visuals.hyperlink_color = LIME;
        visuals.warn_fg_color = AMBER;
        visuals.error_fg_color = DANGER;
        visuals.selection.bg_fill = Color32::from_rgba_unmultiplied_const(0xDA, 0xFA, 0x9C, 60);
        visuals.selection.stroke = Stroke::new(1.0, LIME);

        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_fill = SURFACE;
        widgets.noninteractive.weak_bg_fill = SURFACE;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.noninteractive.fg_stroke = Stroke::new(1.0, CREAM);
        widgets.noninteractive.corner_radius = CornerRadius::same(WELL_RADIUS);

        widgets.inactive.bg_fill = RAISED;
        widgets.inactive.weak_bg_fill = RAISED;
        widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
        widgets.inactive.fg_stroke = Stroke::new(1.0, CREAM);
        widgets.inactive.corner_radius = CornerRadius::same(WELL_RADIUS);
        widgets.inactive.expansion = 0.0;

        widgets.hovered.bg_fill = HIGHEST;
        widgets.hovered.weak_bg_fill = HIGHEST;
        widgets.hovered.bg_stroke = Stroke::new(1.0, LINE_STRONG);
        widgets.hovered.fg_stroke = Stroke::new(1.0, CREAM);
        widgets.hovered.corner_radius = CornerRadius::same(WELL_RADIUS);
        widgets.hovered.expansion = 0.0;

        widgets.active.bg_fill = WELL;
        widgets.active.weak_bg_fill = WELL;
        widgets.active.bg_stroke = Stroke::new(1.0, LINE);
        widgets.active.fg_stroke = Stroke::new(1.0, CREAM);
        widgets.active.corner_radius = CornerRadius::same(WELL_RADIUS);
        widgets.active.expansion = 0.0;

        widgets.open.bg_fill = RAISED;
        widgets.open.weak_bg_fill = RAISED;
        widgets.open.bg_stroke = Stroke::new(1.0, LINE);
        widgets.open.fg_stroke = Stroke::new(1.0, CREAM);
        widgets.open.corner_radius = CornerRadius::same(WELL_RADIUS);
        widgets.open.expansion = 0.0;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_has_cream_keys_one_lime_key_and_ink_gaps() {
        assert_eq!(mark_color_at(37.0, 37.0), Some(CREAM));
        assert_eq!(mark_color_at(71.0, 37.0), Some(LIME));
        assert_eq!(mark_color_at(37.0, 71.0), Some(CREAM));
        assert_eq!(mark_color_at(71.0, 71.0), Some(CREAM));
        assert_eq!(mark_color_at(52.0, 52.0), Some(INK));
    }

    #[test]
    fn mark_is_transparent_outside_the_rounded_tile() {
        assert_eq!(mark_color_at(0.5, 0.5), None);
        assert_eq!(mark_color_at(107.5, 107.5), None);
        assert_eq!(mark_color_at(-1.0, 50.0), None);
    }
}
