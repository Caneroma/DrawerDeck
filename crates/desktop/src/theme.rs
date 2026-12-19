//! Palette, fonts, egui style and the key-mark geometry for the desktop window.
//!
//! Colours come from the selected palette in `palettes.rs`, read through the
//! accessor functions below. The brand key mark keeps its fixed colours, so
//! the logo and the window icon look the same in every theme.

use std::iter;
use std::sync::{Arc, PoisonError, RwLock};

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals, vec2,
};

use crate::palettes::{self, Palette};

pub const CARD_RADIUS: u8 = 18;
pub const WELL_RADIUS: u8 = 12;

const BRAND_INK: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0A);
const BRAND_CREAM: Color32 = Color32::from_rgb(0xF3, 0xF1, 0xE8);
const BRAND_LIME: Color32 = Color32::from_rgb(0xDA, 0xFA, 0x9C);

const ACCENT_SELECTION_ALPHA: u8 = 60;

const AMBER_WASH_ALPHA: u8 = 22;
const AMBER_EDGE_ALPHA: u8 = 96;
const DANGER_WASH_ALPHA: u8 = 22;
const DANGER_WASH_HOVER_ALPHA: u8 = 40;
const DANGER_EDGE_ALPHA: u8 = 110;

static CURRENT: RwLock<&'static Palette> = RwLock::new(&palettes::ALL[0]);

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
    (23.0, 23.0, BRAND_CREAM),
    (57.0, 23.0, BRAND_LIME),
    (23.0, 57.0, BRAND_CREAM),
    (57.0, 57.0, BRAND_CREAM),
];

/// The palette the window is drawn with.
pub fn current() -> &'static Palette {
    *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
}

/// Window ground.
pub fn bg() -> Color32 {
    current().background
}

pub fn surface() -> Color32 {
    current().surface
}

pub fn raised() -> Color32 {
    current().raised
}

pub fn highest() -> Color32 {
    current().highest
}

pub fn well() -> Color32 {
    current().well
}

/// Primary text.
pub fn text() -> Color32 {
    current().text
}

/// Body text.
pub fn body() -> Color32 {
    current().secondary
}

pub fn muted() -> Color32 {
    current().muted
}

/// Accent fill for "act here" and "live".
pub fn accent() -> Color32 {
    current().primary
}

pub fn accent_hover() -> Color32 {
    current().accent_hover()
}

pub fn accent_pressed() -> Color32 {
    current().primary_dim
}

/// Text and icon colour on the accent fill.
pub fn on_accent() -> Color32 {
    current().on_primary
}

pub fn success() -> Color32 {
    current().success
}

pub fn warning() -> Color32 {
    current().warning
}

pub fn danger() -> Color32 {
    current().danger
}

/// Hairline separators.
pub fn line() -> Color32 {
    current().hairline()
}

pub fn line_strong() -> Color32 {
    current().hairline_strong()
}

/// Outline of low emphasis actions.
pub fn outline() -> Color32 {
    current().outline()
}

/// Quiet button fill while pressed: the highest fill, one step lighter.
pub fn pressed_fill() -> Color32 {
    current().pressed_fill()
}

pub fn amber_wash() -> Color32 {
    wash(warning(), AMBER_WASH_ALPHA)
}

pub fn amber_edge() -> Color32 {
    wash(warning(), AMBER_EDGE_ALPHA)
}

pub fn danger_wash() -> Color32 {
    wash(danger(), DANGER_WASH_ALPHA)
}

pub fn danger_wash_hover() -> Color32 {
    wash(danger(), DANGER_WASH_HOVER_ALPHA)
}

pub fn danger_edge() -> Color32 {
    wash(danger(), DANGER_EDGE_ALPHA)
}

fn wash(color: Color32, alpha: u8) -> Color32 {
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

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
    Some(BRAND_INK)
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

/// Install the fonts, the text styles and the palette `palette_id`. Fonts are
/// installed here only; a theme change goes through `apply_palette`.
pub fn install(ctx: &egui::Context, palette_id: &str) {
    install_fonts(ctx);
    install_style(ctx);
    apply_palette(ctx, palette_id);
}

/// Make `palette_id` the current theme and re-apply the egui visuals. Unknown
/// ids use the Deck palette.
pub fn apply_palette(ctx: &egui::Context, palette_id: &str) {
    let palette = palettes::by_id(palette_id);
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = palette;
    ctx.set_visuals(visuals(palette));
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
    });
}

/// The egui visuals for one palette: ground, text, stroke and widget states.
fn visuals(palette: &Palette) -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.muted);
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.surface;
    visuals.window_stroke = Stroke::new(1.0, palette.hairline());
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.extreme_bg_color = palette.well;
    visuals.text_edit_bg_color = Some(palette.well);
    visuals.faint_bg_color = palette.surface;
    visuals.hyperlink_color = palette.accent_label();
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.danger;
    let [r, g, b, _] = palette.primary.to_srgba_unmultiplied();
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(r, g, b, ACCENT_SELECTION_ALPHA);
    visuals.selection.stroke = Stroke::new(1.0, palette.primary);

    let hairline = palette.hairline();
    let hairline_strong = palette.hairline_strong();
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.surface;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, hairline);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.noninteractive.corner_radius = CornerRadius::same(WELL_RADIUS);

    widgets.inactive.bg_fill = palette.raised;
    widgets.inactive.weak_bg_fill = palette.raised;
    widgets.inactive.bg_stroke = Stroke::new(1.0, hairline);
    widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.inactive.corner_radius = CornerRadius::same(WELL_RADIUS);
    widgets.inactive.expansion = 0.0;

    widgets.hovered.bg_fill = palette.highest;
    widgets.hovered.weak_bg_fill = palette.highest;
    widgets.hovered.bg_stroke = Stroke::new(1.0, hairline_strong);
    widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.hovered.corner_radius = CornerRadius::same(WELL_RADIUS);
    widgets.hovered.expansion = 0.0;

    widgets.active.bg_fill = palette.well;
    widgets.active.weak_bg_fill = palette.well;
    widgets.active.bg_stroke = Stroke::new(1.0, hairline);
    widgets.active.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.active.corner_radius = CornerRadius::same(WELL_RADIUS);
    widgets.active.expansion = 0.0;

    widgets.open.bg_fill = palette.raised;
    widgets.open.weak_bg_fill = palette.raised;
    widgets.open.bg_stroke = Stroke::new(1.0, hairline);
    widgets.open.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.open.corner_radius = CornerRadius::same(WELL_RADIUS);
    widgets.open.expansion = 0.0;
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mark_has_cream_keys_one_lime_key_and_ink_gaps() {
        assert_eq!(mark_color_at(37.0, 37.0), Some(BRAND_CREAM));
        assert_eq!(mark_color_at(71.0, 37.0), Some(BRAND_LIME));
        assert_eq!(mark_color_at(37.0, 71.0), Some(BRAND_CREAM));
        assert_eq!(mark_color_at(71.0, 71.0), Some(BRAND_CREAM));
        assert_eq!(mark_color_at(52.0, 52.0), Some(BRAND_INK));
    }

    #[test]
    fn mark_is_transparent_outside_the_rounded_tile() {
        assert_eq!(mark_color_at(0.5, 0.5), None);
        assert_eq!(mark_color_at(107.5, 107.5), None);
        assert_eq!(mark_color_at(-1.0, 50.0), None);
    }

    #[test]
    fn washes_keep_the_semantic_colour_at_the_documented_alpha() {
        let [r, g, b, _] = palettes::ALL[0].danger.to_srgba_unmultiplied();
        let [er, eg, eb, ea] = danger_edge().to_srgba_unmultiplied();
        // Egui stores premultiplied colour, so each channel may move by one step.
        assert!(er.abs_diff(r) <= 1 && eg.abs_diff(g) <= 1 && eb.abs_diff(b) <= 1);
        assert_eq!(ea, DANGER_EDGE_ALPHA);
        assert_eq!(danger_wash().a(), DANGER_WASH_ALPHA);
    }

    #[test]
    fn pressed_fill_is_one_step_lighter_than_highest() {
        let palette = &palettes::ALL[0];
        let pressed = palette.pressed_fill();
        assert!(pressed.r() > palette.highest.r());
        assert!(pressed.r() < palette.text.r());
    }
}
