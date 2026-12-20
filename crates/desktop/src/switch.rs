//! Painted on/off switch and the labelled row that holds one. Used by Settings
//! and by the Pages rows. The on state is cream, not lime: lime is kept for the
//! one main action of a view and for the selected item.

use eframe::egui::{
    self, Align, Color32, CornerRadius, CursorIcon, Layout, Rect, RichText, Sense, Stroke,
    StrokeKind, pos2, vec2,
};

use crate::palettes::mix;
use crate::theme::{bg, highest, line_strong, muted, raised, text};

const SWITCH_WIDTH: f32 = 46.0;
const SWITCH_HEIGHT: f32 = 26.0;
const SWITCH_PADDING: f32 = 3.0;
const SWITCH_ANIMATION_SECS: f32 = 0.14;
const DISABLED_FADE: f32 = 0.55;
const ROW_GAP: f32 = 16.0;

/// One label, one detail line and a switch on the right. Returns true when the
/// user flipped the switch; `value` already holds the new state then. The
/// switch is placed first from the right edge, so it lines up in every row.
pub fn switch_row(ui: &mut egui::Ui, label: &str, detail: &str, value: &mut bool) -> bool {
    let mut changed = false;
    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
        ui.spacing_mut().item_spacing.x = ROW_GAP;
        if switch(ui, label, value) {
            changed = true;
        }
        ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let label_response = ui.add(
                egui::Label::new(RichText::new(label).size(15.0).color(text()))
                    .wrap()
                    .sense(Sense::click()),
            );
            ui.add(egui::Label::new(RichText::new(detail).size(13.0).color(muted())).wrap());
            if label_response.clicked() {
                *value = !*value;
                changed = true;
            }
        });
    });
    changed
}

/// Painted switch: cream track with an ink knob when on, raised track with a
/// muted knob when off. It presses to 0.97 scale and takes a cream focus ring.
pub fn switch(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    switch_with(ui, label, value, true).1
}

/// The switch, optionally disabled. A disabled switch is drawn faded, takes no
/// clicks and still hovers, so it can say why it is off. Returns the response
/// and whether the value changed this frame.
pub fn switch_with(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut bool,
    enabled: bool,
) -> (egui::Response, bool) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(SWITCH_WIDTH, SWITCH_HEIGHT), sense);
    let mut changed = false;
    if enabled && response.clicked() {
        *value = !*value;
        changed = true;
    }
    let fade = |colour: Color32| {
        if enabled {
            colour
        } else {
            mix(colour, bg(), DISABLED_FADE)
        }
    };
    let state = *value;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, state, label));

    let progress = ui
        .ctx()
        .animate_bool_with_time(response.id, state, SWITCH_ANIMATION_SECS);
    let scale = if response.is_pointer_button_down_on() {
        0.97
    } else {
        1.0
    };
    let track = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = CornerRadius::same((SWITCH_HEIGHT * 0.5).round() as u8);
    let painter = ui.painter();
    let off_fill = if response.hovered() {
        highest()
    } else {
        raised()
    };
    painter.rect_filled(track, radius, fade(mix(off_fill, text(), progress)));
    painter.rect_stroke(
        track,
        radius,
        Stroke::new(1.0, fade(mix(line_strong(), text(), progress))),
        StrokeKind::Inside,
    );

    let knob = SWITCH_HEIGHT - 2.0 * SWITCH_PADDING;
    let left = track.left() + SWITCH_PADDING + knob * 0.5;
    let right = track.right() - SWITCH_PADDING - knob * 0.5;
    let knob_x = left + (right - left) * progress;
    painter.circle_filled(
        pos2(knob_x, track.center().y),
        knob * 0.5,
        fade(mix(muted(), bg(), progress)),
    );

    if enabled && response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same((SWITCH_HEIGHT * 0.5 + 3.0).round() as u8),
            Stroke::new(1.5, text()),
            StrokeKind::Outside,
        );
    }
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };
    (response, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_mix_returns_both_ends() {
        assert_eq!(mix(bg(), text(), 0.0), bg());
        assert_eq!(mix(bg(), text(), 1.0), text());
    }
}
