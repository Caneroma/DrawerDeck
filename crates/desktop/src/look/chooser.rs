//! A raised button that shows what is chosen and opens a list. What can be pressed is raised. A slate key with a 44px face on a
//! 4px side, the words at the left and `caret-down` at the right, which turns
//! over while the list is open. The caller owns the list and whether it is open.

use eframe::egui::epaint::TextShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Id, Painter, Pos2, Sense, Ui, emath::Rot2, pos2, vec2};

use super::colors::SLATE;
use super::fonts;
use super::icons;
use super::key::{self, BUTTON, Hit, KeySpec, Skin};
use super::motion::{self, EASE};

/// The face and its side.
pub const HEIGHT: f32 = 48.0;
const WORDS: f32 = 15.0;
const CARET: f32 = 16.0;
/// The room at the left of the words and at the right of the caret.
const LEFT: f32 = 14.0;
const RIGHT: f32 = 12.0;
/// Between the words and the caret.
const GAP: f32 = 8.0;
/// The caret turns over in this many seconds.
const TURN: f32 = 0.25;

/// The width that shows words `words` wide in full.
pub fn width_for(words: f32) -> f32 {
    (LEFT + words + GAP + CARET + RIGHT).ceil()
}

/// The width of a chooser that shows `value` in full.
pub fn fitted(ui: &Ui, value: &str) -> f32 {
    let words = ui
        .painter()
        .layout_no_wrap(value.to_owned(), fonts::medium(WORDS), SLATE.bright)
        .size()
        .x;
    width_for(words)
}

/// What a screen reader says: what is chosen here, and the choice.
pub fn spoken(label: &str, value: &str) -> String {
    format!("{label}, {value}")
}

/// Shows the button for the choice `label`, which now is `value`.
pub fn chooser(ui: &mut Ui, id: Id, label: &str, value: &str, width: f32, open: bool) -> Hit {
    let turn = motion::tween(ui, id.with("turn"), f32::from(open), |_| (TURN, EASE));
    let spec = KeySpec {
        id,
        name: spoken(label, value),
        size: vec2(width, HEIGHT),
        shape: BUTTON,
        skin: Skin::tint(SLATE),
        lit: false,
        on: false,
        chosen: false,
        enabled: true,
        selected: None,
        held: false,
    };
    let value = value.to_owned();
    key::key_as(
        ui,
        &spec,
        Sense::click(),
        egui::Role::ComboBox,
        |painter, face| {
            let colour = face.text();
            let middle = face.rect.center().y;
            let mut job = LayoutJob::default();
            job.wrap.max_width = face.rect.width() - LEFT - GAP - CARET - RIGHT;
            job.wrap.max_rows = 1;
            job.wrap.break_anywhere = true;
            job.append(
                &value,
                0.0,
                TextFormat {
                    font_id: fonts::medium(WORDS),
                    color: colour,
                    ..TextFormat::default()
                },
            );
            let words = painter.layout_job(job);
            let at = pos2(face.rect.left() + LEFT, middle - words.size().y / 2.0);
            painter.galley(at, words, colour);
            let centre = pos2(face.rect.right() - RIGHT - CARET / 2.0, middle);
            caret(painter, centre, turn, colour);
        },
    )
}

/// The caret turned by `turn` of a half circle, about its middle.
fn caret(painter: &Painter, centre: Pos2, turn: f32, colour: egui::Color32) {
    let Some(glyph) = icons::glyph("caret-down") else {
        return;
    };
    let galley = painter.layout_no_wrap(glyph.to_string(), fonts::icon(CARET), colour);
    let angle = turn * std::f32::consts::PI;
    let corner = centre - Rot2::from_angle(angle) * (galley.size() / 2.0);
    painter.add(TextShape::new(corner, galley, colour).with_angle(angle));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_as_wide_as_its_words_with_the_caret_and_the_room_around_them() {
        assert_eq!(width_for(60.0), 14.0 + 60.0 + 8.0 + 16.0 + 12.0);
    }

    #[test]
    fn a_screen_reader_hears_the_choice_and_what_it_is_for() {
        assert_eq!(spoken("Deck", "Stream"), "Deck, Stream");
    }
}
