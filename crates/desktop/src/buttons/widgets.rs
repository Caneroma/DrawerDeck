//! Small things the column and the windows of "Your Decks" draw alike: sunk
//! boxes, a button at a box's right, a program's picture or first letter, one
//! line of words cut to its room, and handing the keyboard to a control.

use eframe::egui::{
    self, Align2, Color32, FontId, Id, Painter, Rect, Response, TextureHandle, Ui, pos2, vec2,
};

use super::edit_parts::place;
use crate::look::colors::{INK, SOFT, TEXT, TINTS, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button, Hit, Width};

/// The corners of a sunk box, the room at its left, and a button with its side.
pub const BOX_CORNER: f32 = 14.0;
pub const BOX_PADDING: f32 = 12.0;
pub const BUTTON_HEIGHT: f32 = 44.0 + key::BUTTON.lip;
/// The badge of a program without a picture: its corners and its letter.
const BADGE_CORNER: f32 = 10.0;
const LETTER_SIZE: f32 = 17.0;

/// A box that only shows something: sunk into the panel.
pub fn sunk(ui: &Ui, at: Rect) {
    ui.painter().rect_filled(at, key::corners(BOX_CORNER), TRAY);
}

/// An ordinary button as wide as its words, at the right inside `at`.
pub fn right_button(ui: &mut Ui, at: Rect, id: Id, words: &str) -> Hit {
    let text = ui
        .painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x;
    let width = text.ceil() + 32.0;
    let inset = ((at.height() - BUTTON_HEIGHT) / 2.0).clamp(0.0, 10.0);
    let rect = Rect::from_min_size(
        pos2(
            at.right() - inset - width,
            at.center().y - BUTTON_HEIGHT / 2.0,
        ),
        vec2(width, BUTTON_HEIGHT),
    );
    let button = Button {
        words: Some(words),
        width: Width::Exact(width, 44.0),
        ..Button::new(id, words)
    };
    key::button(&mut place(ui, rect), &button)
}

/// A program's picture: its own icon, or the first letter of its name on a
/// coloured tile. Without a name, an empty tile with the picture of a program.
pub fn badge(painter: &Painter, at: Rect, name: Option<&str>, icon: Option<&TextureHandle>) {
    if let Some(icon) = icon {
        let own = icon.resolution_vec2();
        let size = own * (at.width() / own.max_elem().max(1.0));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let picture = Rect::from_center_size(at.center(), size);
        painter.image(icon.id(), picture, uv, Color32::WHITE);
        return;
    }
    let letter = name.and_then(|name| name.chars().find(|c| c.is_alphanumeric()));
    let Some(letter) = letter else {
        key::picture(painter, at.center(), "app-window", 24.0, SOFT);
        return;
    };
    painter.rect_filled(
        at,
        key::corners(BADGE_CORNER),
        letter_colour(name.unwrap_or_default()),
    );
    painter.text(
        at.center(),
        Align2::CENTER_CENTER,
        letter.to_uppercase(),
        fonts::medium(LETTER_SIZE),
        INK,
    );
}

/// The colour of a letter tile: one of the seven, the same for the same name.
pub fn letter_colour(name: &str) -> Color32 {
    let sum = name.chars().fold(0_u32, |sum, c| {
        sum.wrapping_mul(31).wrapping_add(u32::from(c))
    });
    TINTS[sum as usize % TINTS.len()].bright
}

/// One line of `text` in the middle of `at`, cut with "..." where it does not fit.
pub fn one_line(painter: &Painter, at: Rect, text: &str, font: FontId, colour: Color32) {
    let galley = cut(painter, text, font, colour, at.width());
    let top = at.center().y - galley.size().y / 2.0;
    painter.galley(pos2(at.left(), top), galley, colour);
}

const LINE_GAP: f32 = 2.0;

/// A line of 15px and a soft one of 13px under it, in the middle of `at`.
pub fn two_lines(painter: &Painter, at: Rect, first: &str, second: &str) {
    let first = cut(painter, first, fonts::text(15.0), TEXT, at.width());
    let second =
        (!second.is_empty()).then(|| cut(painter, second, fonts::text(13.0), SOFT, at.width()));
    let height = first.size().y + second.as_ref().map_or(0.0, |g| g.size().y + LINE_GAP);
    let top = at.center().y - height / 2.0;
    let below = top + first.size().y + LINE_GAP;
    painter.galley(pos2(at.left(), top), first, TEXT);
    if let Some(second) = second {
        painter.galley(pos2(at.left(), below), second, SOFT);
    }
}

/// Soft words of 14px on at most two rows, in the middle of `at`.
pub fn wrapped(painter: &Painter, at: Rect, text: &str, colour: Color32) {
    let mut job =
        egui::text::LayoutJob::simple(text.to_owned(), fonts::text(14.0), colour, at.width());
    job.wrap.max_rows = 2;
    let galley = painter.layout_job(job);
    let top = at.center().y - galley.size().y / 2.0;
    painter.galley(pos2(at.left(), top), galley, colour);
}

/// The words of `text` on one row of at most `width`.
pub fn cut(
    painter: &Painter,
    text: &str,
    font: FontId,
    colour: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    painter.layout_job(job)
}

/// Puts the keyboard on a control that asked for it. While a press is still
/// going on it waits: egui takes the focus away again with a click.
pub fn take_keyboard(ui: &Ui, control: &Response, still_wanted: &mut bool) {
    if ui.input(|i| i.pointer.any_click() || i.pointer.any_down()) {
        *still_wanted = true;
    } else {
        control.request_focus();
    }
    ui.ctx().request_repaint();
}

/// `take_keyboard` for a text field, with its `chars` all selected.
pub fn focus_field(ui: &Ui, field: &Response, chars: usize, still_wanted: &mut bool) {
    take_keyboard(ui, field, still_wanted);
    if !*still_wanted {
        super::deck_panel::select_all(ui.ctx(), field.id, chars);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_tile_keeps_its_colour() {
        assert_eq!(letter_colour("Calculator"), letter_colour("Calculator"));
        let all: std::collections::HashSet<_> = ["a", "b", "c", "d", "e", "f", "g"]
            .into_iter()
            .map(letter_colour)
            .collect();
        assert_eq!(all.len(), 7);
    }
}
