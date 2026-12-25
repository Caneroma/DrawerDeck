//! The head of a section in the PC window:
//! the title at 26px medium in a 48px row, the section's own buttons at its
//! right, and one soft line of 15px under it.

use eframe::egui::{Align, Color32, Layout, RichText, Ui, vec2};

use crate::look::colors::{SOFT, TEXT};
use crate::look::fonts;

/// The row the title and the buttons share.
pub const HEAD_HEIGHT: f32 = 48.0;
pub const TITLE_SIZE: f32 = 26.0;
pub const LINE_SIZE: f32 = 15.0;
/// The colour of a tip under a title: an amber.
pub const TIP: Color32 = Color32::from_rgb(0xF6, 0xD4, 0x8F);
/// The colour of the line under a title, the soft text.
pub const SOFT_LINE: Color32 = SOFT;
/// The space between the row and the soft line.
const LINE_GAP: f32 = 4.0;

/// Draws a section's head: `title`, the buttons from `buttons` at the right, and
/// `line` under them. An empty `line` leaves it out.
pub fn section_head(ui: &mut Ui, title: &str, line: &str, buttons: impl FnOnce(&mut Ui)) {
    section_head_in(ui, title, line, SOFT_LINE, buttons);
}

/// `section_head` with the line in `line_colour`: a tip is drawn in amber.
pub fn section_head_in(
    ui: &mut Ui,
    title: &str,
    line: &str,
    line_colour: Color32,
    buttons: impl FnOnce(&mut Ui),
) {
    // The head's own parts are placed exactly: no spacing between the row and the line.
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), HEAD_HEIGHT),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(title)
                        .font(fonts::medium(TITLE_SIZE))
                        .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), buttons);
            },
        );
        if !line.is_empty() {
            ui.add_space(LINE_GAP);
            ui.label(
                RichText::new(line)
                    .font(fonts::text(LINE_SIZE))
                    .color(line_colour),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_row_is_48_high_with_a_26px_title_and_a_15px_line() {
        assert_eq!(HEAD_HEIGHT, 48.0);
        assert_eq!(TITLE_SIZE, 26.0);
        assert_eq!(LINE_SIZE, 15.0);
    }
}
