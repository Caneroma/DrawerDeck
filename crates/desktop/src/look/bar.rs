//! The message bar with Undo: a panel bar under
//! what you were working on, with its words and an Undo button. It stays for
//! 6 seconds, then goes by itself.

use std::time::Duration;

use eframe::egui::{self, Id, Rect, Sense, Ui, pos2, vec2};

use super::colors::{PANEL, TEXT};
use super::fonts;
use super::key::{self, Button, Width, corners};

/// The room the Undo button takes at the bar's right.
const UNDO_ROOM: f32 = 126.0;
/// How long the bar stays, in seconds.
pub const STAY_SECS: f64 = 6.0;

/// What the bar did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// It has gone: its time is over, or it was never shown.
    Gone,
    /// It is there and nothing was pressed.
    Shown,
    /// Undo was pressed: the change is to be reverted, and the bar goes.
    Undo,
}

/// True while a bar shown at `shown_at` should still be there at `now`.
pub fn showing(shown_at: f64, now: f64) -> bool {
    now - shown_at < STAY_SECS
}

/// Shows the bar with `message` while it is within its time, and says what happened.
pub fn bar(ui: &mut Ui, id: Id, message: &str, shown_at: f64, width: f32) -> Step {
    let now = ui.input(|i| i.time);
    if !showing(shown_at, now) {
        return Step::Gone;
    }
    ui.ctx().request_repaint_after(Duration::from_secs_f64(
        (shown_at + STAY_SECS - now).max(0.0),
    ));
    let rect = paint_message(ui, message, width, UNDO_ROOM);

    let undo = Button {
        width: Width::Fit,
        ..Button::new(id.with("undo"), "Undo")
    };
    let place = undo_place(rect);
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(place)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    if key::button(&mut row, &undo).acted {
        Step::Undo
    } else {
        Step::Shown
    }
}

/// A bar that only says something (a change that could not be made): no Undo,
/// and it goes after its 6 seconds like the other. Returns false once it has gone.
pub fn notice(ui: &mut Ui, message: &str, shown_at: f64, width: f32) -> bool {
    let now = ui.input(|i| i.time);
    if !showing(shown_at, now) {
        return false;
    }
    ui.ctx().request_repaint_after(Duration::from_secs_f64(
        (shown_at + STAY_SECS - now).max(0.0),
    ));
    paint_message(ui, message, width, 0.0);
    true
}

/// Paints the bar's panel and its words, and takes the bar's place in the layout.
fn paint_message(ui: &mut Ui, message: &str, width: f32, room: f32) -> Rect {
    // The words wrap before the room the Undo button takes at the right.
    let text_width = (width - room - 32.0).max(60.0);
    let painter = ui.painter().clone();
    let galley = painter.layout(message.to_owned(), fonts::text(15.0), TEXT, text_width);
    let height = (galley.size().y + 24.0).max(60.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    painter.rect_filled(rect, corners(14.0), PANEL);
    let at = pos2(rect.left() + 16.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, TEXT);
    rect
}

/// Where the Undo button sits: at the right, 8px from the top, right and bottom.
fn undo_place(bar: Rect) -> Rect {
    Rect::from_min_max(
        pos2(bar.right() - 8.0 - 110.0, bar.top() + 8.0),
        pos2(bar.right() - 8.0, bar.bottom() - 8.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_stays_six_seconds_and_then_goes() {
        assert!(showing(10.0, 10.0));
        assert!(showing(10.0, 15.9));
        assert!(!showing(10.0, 16.0));
        assert!(!showing(10.0, 30.0));
    }

    #[test]
    fn the_undo_button_sits_inside_the_bar_at_the_right() {
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 60.0));
        let place = undo_place(bar);
        assert!(bar.contains_rect(place));
        assert_eq!(place.right(), bar.right() - 8.0);
        assert_eq!(place.height(), 44.0);
    }
}
