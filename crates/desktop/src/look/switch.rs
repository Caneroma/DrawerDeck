//! The on/off switch: 58 x 34px, with a touch area 6px larger all round
//! Off: a sunk track and a grey knob. On: a cyan
//! track and a white knob moved to the right. The knob overshoots in 0.22 s and
//! its colour changes in 0.15 s. It acts on release, as a key does.

use eframe::egui::{self, Color32, Id, Rect, Sense, Ui, Vec2, pos2, vec2};

use super::colors::{CYAN, KNOB, KNOB_ON_SIDE, KNOB_SIDE, TRAY, mix};
use super::key::{self, corners, press};
use super::motion::{self, EASE, POP};

/// The track: 58 x 34 px.
pub const TRACK: Vec2 = vec2(58.0, 34.0);
/// The area that takes a touch: 6px more on each side.
const TOUCH_MARGIN: f32 = 6.0;
/// The knob is 26 x 24 px, 4px in from the track, and travels 24px.
const KNOB_SIZE: Vec2 = vec2(26.0, 24.0);
const KNOB_INSET: f32 = 4.0;
const KNOB_TRAVEL: f32 = 24.0;
const KNOB_SIDE_HEIGHT: f32 = 3.0;

/// The ground a switch stands on. Most switches stand on the app's tray, which
/// is sunk, so their off track is the tray. A switch in a sunk row of the way
/// (the options of "If you want") stands on the row's own colour, so its off
/// track is lighter: `Row`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Tray,
    Row,
    /// The sunk part of an open row in the Connections list: its own ground.
    Part,
}

/// The off track on a sunk row: the switch on the row's tray.
const ROW_OFF: Color32 = Color32::from_rgb(0x2B, 0x38, 0x53);
/// The off track on the open part of a row in the Connections list: a ground of its own.
const PART_OFF: Color32 = Color32::from_rgb(0x2E, 0x3B, 0x56);

/// The colour of the track at `t` (0 off, 1 on) on `ground`.
pub fn track_colour(ground: Ground, t: f32) -> Color32 {
    let off = match ground {
        Ground::Tray => TRAY,
        Ground::Row => ROW_OFF,
        Ground::Part => PART_OFF,
    };
    mix(off, CYAN, t)
}

/// Shows the switch on the app's tray and flips `on` when it acts. Returns true when it flipped.
pub fn switch(ui: &mut Ui, id: Id, label: &str, on: &mut bool, enabled: bool) -> bool {
    switch_on(ui, id, label, on, enabled, Ground::Tray)
}

/// `switch`, standing on `ground`.
pub fn switch_on(
    ui: &mut Ui,
    id: Id,
    label: &str,
    on: &mut bool,
    enabled: bool,
    ground: Ground,
) -> bool {
    let size = TRACK + vec2(2.0 * TOUCH_MARGIN, 2.0 * TOUCH_MARGIN);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(area, id, sense);
    let (acted, _) = press(ui, id, enabled, &response);
    let mut changed = false;
    if acted {
        *on = !*on;
        changed = true;
    }
    let state = *on;
    let track = Rect::from_center_size(area.center(), TRACK);

    let knob_x = motion::tween(ui, id.with("knob"), f32::from(state), |_| (0.22, POP));
    let colour_t = motion::tween(ui, id.with("colour"), f32::from(state), |_| (0.15, EASE));
    let track_fill = track_colour(ground, colour_t);
    let knob_colour = mix(KNOB, egui::Color32::WHITE, colour_t);
    let knob_side = mix(KNOB_SIDE, KNOB_ON_SIDE, colour_t);

    let painter = ui.painter();
    painter.rect_filled(track, corners(TRACK.y / 2.0), track_fill);
    let left = track.left() + KNOB_INSET;
    let knob_left = left + KNOB_TRAVEL * knob_x;
    let knob = Rect::from_min_size(pos2(knob_left, track.top() + KNOB_INSET), KNOB_SIZE);
    let side = knob.translate(vec2(0.0, KNOB_SIDE_HEIGHT));
    painter.rect_filled(side, corners(12.0), knob_side);
    painter.rect_filled(knob, corners(12.0), knob_colour);

    if enabled && response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), track, TRACK.y / 2.0);
    }
    let name = label.to_owned();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, enabled, state, name.clone())
    });
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_touch_area_is_six_pixels_larger_all_round() {
        let size = TRACK + vec2(2.0 * TOUCH_MARGIN, 2.0 * TOUCH_MARGIN);
        assert_eq!(size, vec2(70.0, 46.0));
    }

    #[test]
    fn off_on_the_app_tray_the_track_is_the_tray_and_on_it_is_cyan() {
        assert_eq!(track_colour(Ground::Tray, 0.0), TRAY);
        assert_eq!(track_colour(Ground::Tray, 1.0), CYAN);
    }

    #[test]
    fn off_on_a_sunk_row_the_track_is_lighter_than_the_row_so_it_can_be_seen() {
        assert_eq!(
            track_colour(Ground::Row, 0.0),
            Color32::from_rgb(0x2B, 0x38, 0x53)
        );
        assert_ne!(
            track_colour(Ground::Row, 0.0),
            TRAY,
            "the row is the tray's colour"
        );
        assert_eq!(
            track_colour(Ground::Row, 1.0),
            CYAN,
            "on is the same on both grounds"
        );
    }

    #[test]
    fn the_knob_fits_in_the_track_when_on() {
        let travel_end = KNOB_INSET + KNOB_TRAVEL + KNOB_SIZE.x + KNOB_INSET;
        assert_eq!(travel_end, TRACK.x);
        // Top inset, knob height and its 3px side end 3px above the track's bottom.
        assert_eq!(KNOB_INSET + KNOB_SIZE.y + KNOB_SIDE_HEIGHT, TRACK.y - 3.0);
    }
}
