//! Painted building blocks shared by the desktop window and the checks card.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2, vec2,
};

use crate::theme::{
    self, CARD_RADIUS, MARK_KEY_RADIUS, MARK_KEY_SIZE, MARK_KEYS, MARK_TILE_RADIUS, MARK_UNITS,
    WELL_RADIUS, accent, accent_hover, accent_pressed, amber_edge, amber_wash, body, danger,
    danger_edge, danger_wash, danger_wash_hover, display_medium, highest, line, line_strong,
    mono_medium, muted, on_accent, outline, pressed_fill, raised, surface, warning, well,
};

/// Card surface with a hairline border, used for every section of the window.
pub fn card() -> egui::Frame {
    egui::Frame::NONE
        .fill(surface())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(Margin::same(20))
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32, radius: f32) {
    let extent = radius * 2.0 + 4.0;
    let (rect, _) = ui.allocate_exact_size(vec2(extent, extent), Sense::hover());
    ui.painter().circle_filled(rect.center(), radius, color);
}

pub fn status_pill(ui: &mut egui::Ui, label: &str, dot: Color32, text: Color32) {
    egui::Frame::NONE
        .fill(raised())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(13))
        .inner_margin(Margin::symmetric(12, 5))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                status_dot(ui, dot, 3.5);
                ui.label(RichText::new(label).size(13.0).color(text));
            });
        });
}

pub fn mode_chip(ui: &mut egui::Ui, text: &str, dot: Color32) {
    egui::Frame::NONE
        .fill(well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.vertical(|ui| {
                    ui.add_space(5.0);
                    status_dot(ui, dot, 3.0);
                });
                remaining_column(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(body())).wrap());
                });
            });
        });
}

pub fn section_title(ui: &mut egui::Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(display_medium(20.0))
            .color(theme::text()),
    );
}

/// Small uppercase-style label in the monospace face, for metadata and tags.
pub fn micro_label(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.label(
        RichText::new(text)
            .font(FontId::new(11.0, FontFamily::Monospace))
            .color(color)
            .extra_letter_spacing(1.0),
    )
}

pub fn count_badge(ui: &mut egui::Ui, count: usize) {
    egui::Frame::NONE
        .fill(raised())
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(count.to_string())
                    .font(mono_medium(11.0))
                    .color(muted()),
            );
        });
}

pub fn mono(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text)
        .font(FontId::new(size, FontFamily::Monospace))
        .color(color)
}

pub fn muted_wrapped(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(muted())).wrap());
}

pub fn status_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).wrap());
}

/// Fill the remaining width of a horizontal row with top-aligned, wrapping
/// content.
pub fn remaining_column<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width().max(80.0);
    ui.allocate_ui_with_layout(
        vec2(width, 0.0),
        egui::Layout::top_down(egui::Align::LEFT),
        |ui| {
            ui.set_max_width(width);
            add_contents(ui)
        },
    )
    .inner
}

pub fn detail_row(ui: &mut egui::Ui, label: &str, add_value: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            vec2(66.0, 0.0),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.add_space(2.0);
                ui.label(mono(label, 11.0, muted()));
            },
        );
        remaining_column(ui, add_value);
    });
}

pub fn step_row(ui: &mut egui::Ui, number: u32, text: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let side = 22.0;
        let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let painter = ui.painter();
        painter.circle_filled(rect.center(), side * 0.5, raised());
        painter.circle_stroke(
            rect.center(),
            side * 0.5 - 0.5,
            Stroke::new(1.0, line_strong()),
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            FontId::new(11.0, FontFamily::Monospace),
            theme::text(),
        );
        remaining_column(ui, |ui| {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(text).size(13.5).color(body())).wrap());
        });
    });
}

pub fn loopback_banner(ui: &mut egui::Ui) {
    egui::Frame::NONE
        .fill(amber_wash())
        .stroke(Stroke::new(1.0, amber_edge()))
        .corner_radius(CornerRadius::same(WELL_RADIUS))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.vertical(|ui| {
                    ui.add_space(5.0);
                    status_dot(ui, warning(), 3.5);
                });
                remaining_column(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.add(
                        egui::Label::new(
                            RichText::new("Loopback only. Real phones can't reach this PC.")
                                .size(13.5)
                                .color(warning()),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "Set bind = \"0.0.0.0:47653\" in config.toml (or launch with --bind 0.0.0.0:47653), then restart Deck Host.",
                            )
                            .size(12.5)
                            .color(body()),
                        )
                        .wrap(),
                    );
                });
            });
        });
}

/// Selectable monospace text on the darker well, for links and commands.
pub fn well_text_selectable(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(WELL_RADIUS))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(RichText::new(text).monospace().size(12.0).color(color))
                    .selectable(true)
                    .wrap(),
            );
        });
}

pub fn well_text(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(well())
        .stroke(Stroke::new(1.0, line()))
        .corner_radius(CornerRadius::same(WELL_RADIUS))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).wrap());
        });
}

/// Draws the Deck key mark on a small tile, matching the window icon.
pub fn brand_mark(ui: &mut egui::Ui) {
    let side = 40.0;
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    let scale = side / MARK_UNITS;
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same((MARK_TILE_RADIUS * scale).round() as u8),
        surface(),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same((MARK_TILE_RADIUS * scale).round() as u8),
        Stroke::new(1.0, line()),
        StrokeKind::Inside,
    );
    for (x, y, color) in MARK_KEYS {
        let min = rect.min + vec2(x * scale, y * scale);
        let key = Rect::from_min_size(min, vec2(MARK_KEY_SIZE * scale, MARK_KEY_SIZE * scale));
        painter.rect_filled(
            key,
            CornerRadius::same((MARK_KEY_RADIUS * scale).round() as u8),
            color,
        );
    }
}

/// Visual weight of a pill button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Lime fill with ink text: the one "act here" action in a view.
    Primary,
    /// Outlined and quiet: secondary actions.
    Quiet,
    /// Outlined in red: refusing or stopping something.
    Danger,
    /// Quiet until hovered, then red: a secondary action that removes things.
    QuietDanger,
}

/// Corner radius of the quiet tones. The other tones are pills.
const QUIET_RADIUS: u8 = 12;
const QUIET_MIN_HEIGHT: f32 = 32.0;
const DISABLED_ALPHA: f32 = 0.45;

/// Pill button with instant press feedback (scale 0.97 while the pointer is
/// down, no bounce) and a lime focus ring for keyboard use. The quiet tones
/// are rounded rectangles with an outline, at least 32 px tall. A disabled
/// button is drawn at 45 percent alpha and takes no input.
pub fn pill_button(ui: &mut egui::Ui, label: &str, tone: Tone, size: Vec2) -> egui::Response {
    let quiet = matches!(tone, Tone::Quiet | Tone::QuietDanger);
    let size = if quiet {
        vec2(size.x, size.y.max(QUIET_MIN_HEIGHT))
    } else {
        size
    };
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let (fill, label_color, edge) = tone_colours(tone, pressed, hovered);
    let (fill, label_color, edge) = if enabled {
        (fill, label_color, edge)
    } else {
        (faded(fill), faded(label_color), edge.map(faded))
    };
    let scale = if pressed { 0.97 } else { 1.0 };
    let drawn = Rect::from_center_size(rect.center(), rect.size() * scale);
    let (radius, ring_radius) = if quiet {
        (QUIET_RADIUS, QUIET_RADIUS + 3)
    } else {
        (
            (drawn.height() * 0.5).round() as u8,
            (rect.height() * 0.5 + 3.0).round() as u8,
        )
    };
    let painter = ui.painter();
    painter.rect_filled(drawn, CornerRadius::same(radius), fill);
    if let Some(edge) = edge {
        painter.rect_stroke(
            drawn,
            CornerRadius::same(radius),
            Stroke::new(1.0, edge),
            StrokeKind::Inside,
        );
    }
    painter.text(
        drawn.center(),
        Align2::CENTER_CENTER,
        label,
        crate::theme::display_medium(15.0),
        label_color,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same(ring_radius),
            Stroke::new(1.5, accent()),
            StrokeKind::Outside,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Fill, label colour and optional edge for a tone in its current state.
fn tone_colours(tone: Tone, pressed: bool, hovered: bool) -> (Color32, Color32, Option<Color32>) {
    match (tone, pressed, hovered) {
        (Tone::Primary, true, _) => (accent_pressed(), on_accent(), None),
        (Tone::Primary, false, true) => (accent_hover(), on_accent(), None),
        (Tone::Primary, false, false) => (accent(), on_accent(), None),
        (Tone::Quiet, true, _) => (pressed_fill(), theme::text(), Some(outline())),
        (Tone::Quiet, false, true) => (highest(), theme::text(), Some(outline())),
        (Tone::Quiet, false, false) => (raised(), theme::text(), Some(outline())),
        (Tone::Danger, true, _) => (well(), danger(), Some(danger_edge())),
        (Tone::Danger, false, true) => (danger_wash_hover(), danger(), Some(danger_edge())),
        (Tone::Danger, false, false) => (danger_wash(), danger(), Some(danger_edge())),
        (Tone::QuietDanger, true, _) => (danger_wash_hover(), danger(), Some(danger_edge())),
        (Tone::QuietDanger, false, true) => (danger_wash(), danger(), Some(danger_edge())),
        (Tone::QuietDanger, false, false) => (raised(), danger(), Some(danger_edge())),
    }
}

/// The colour at `DISABLED_ALPHA` of its own opacity.
fn faded(color: Color32) -> Color32 {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (f32::from(a) * DISABLED_ALPHA).round() as u8)
}
