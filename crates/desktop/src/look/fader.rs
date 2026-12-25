//! The slider: a sunk track with a light knob that slides along it. The part filled up to
//! the knob takes the colour of the button. The knob's centre follows the value.

use eframe::egui::{Color32, Painter, Rect, pos2, vec2};

use super::colors::{CYAN, INK, TRAY, mix};

/// The filled part of a dimmed slider: the phone's grey.
const FILL_STILL: Color32 = Color32::from_rgb(0x3A, 0x48, 0x67);

/// The knob: 34 points wide, 40 high.
pub const KNOB_W: f32 = 34.0;
const KNOB_H: f32 = 40.0;
/// The track's height, and how far it sits from the top of the body.
const TRACK: f32 = 14.0;
/// The knob's light face, its shadow under it and its grip line.
const KNOB: Color32 = Color32::from_rgb(0xD5, 0xDD, 0xEE);
const KNOB_SIDE: Color32 = Color32::from_rgb(0x6E, 0x7A, 0x93);
const GRIP: Color32 = Color32::from_rgb(0x4A, 0x56, 0x72);

/// The left of the knob for `value` (0 to 1) on a body `width` wide: the knob's
/// left edge runs from the left to the right end, so its centre stays inside.
pub fn knob_left(value: f64, width: f32) -> f32 {
    let travel = (width - KNOB_W).max(0.0);
    travel * value.clamp(0.0, 1.0) as f32
}

/// The place of the knob in a body: the knob sits in the middle of the body's height.
pub fn knob_rect(body: Rect, value: f64) -> Rect {
    let left = body.left() + knob_left(value, body.width());
    let top = body.center().y - KNOB_H / 2.0 + 2.0;
    Rect::from_min_size(pos2(left, top), vec2(KNOB_W, KNOB_H))
}

/// The track in a body: a sunk slot across it, under the knob's centre line.
pub fn track_rect(body: Rect) -> Rect {
    let top = body.center().y - TRACK / 2.0;
    Rect::from_min_size(pos2(body.left(), top), vec2(body.width(), TRACK))
}

/// Paints the slider in `body` at `value`. `dimmed` takes the colour out of it.
pub fn paint(painter: &Painter, body: Rect, value: f64, dimmed: bool) {
    let track = track_rect(body);
    let well = TRAY;
    painter.rect_filled(track, super::key::corners(TRACK / 2.0), well);
    let knob = knob_rect(body, value);
    let fill_to = knob.center().x;
    let fill = Rect::from_min_max(track.min, pos2(fill_to, track.max.y));
    // the filled part is the phone's cyan, and the grey of a PC that is not there when dimmed
    let colour = if dimmed { FILL_STILL } else { CYAN };
    painter.rect_filled(fill, super::key::corners(TRACK / 2.0), colour);
    let side = Rect::from_min_max(knob.min + vec2(0.0, 5.0), knob.max + vec2(0.0, 5.0));
    painter.rect_filled(side, super::key::corners(10.0), KNOB_SIDE);
    painter.rect_filled(
        knob,
        super::key::corners(10.0),
        if dimmed { mix(KNOB, INK, 0.4) } else { KNOB },
    );
    let grip = Rect::from_center_size(knob.center(), vec2(3.0, KNOB_H - 18.0));
    painter.rect_filled(grip, super::key::corners(1.5), GRIP);
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn the_knob_starts_at_the_left_end_and_stops_at_the_right_end() {
        assert_eq!(knob_left(0.0, 200.0), 0.0);
        assert!((knob_left(1.0, 200.0) - (200.0 - KNOB_W)).abs() < 1e-4);
        assert!((knob_left(0.5, 200.0) - (200.0 - KNOB_W) / 2.0).abs() < 1e-4);
        assert_eq!(
            knob_left(3.0, 200.0),
            knob_left(1.0, 200.0),
            "kept in range"
        );
    }

    #[test]
    fn the_knob_centre_follows_the_value_and_stays_in_the_body() {
        let body = Rect::from_min_size(pos2(10.0, 50.0), vec2(200.0, 44.0));
        for step in 0..=10 {
            let value = f64::from(step) / 10.0;
            let knob = knob_rect(body, value);
            assert!(knob.left() >= body.left() - 1e-4 && knob.right() <= body.right() + 1e-4);
            let centre = (knob.center().x - body.left() - KNOB_W / 2.0) / (200.0 - KNOB_W);
            assert!((f64::from(centre) - value).abs() < 1e-4, "value {value}");
        }
    }

    #[test]
    fn the_track_runs_the_whole_body_and_sits_on_the_knob_centre_line() {
        let body = Rect::from_min_size(pos2(10.0, 50.0), vec2(200.0, 44.0));
        let track = track_rect(body);
        assert_eq!(track.left(), body.left());
        assert_eq!(track.right(), body.right());
        assert!((track.center().y - body.center().y).abs() < 1e-4);
    }
}
