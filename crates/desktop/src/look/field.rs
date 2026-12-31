//! The sunk text field: 48px high, 16px text, soft example text, 14px at each
//! side. Typing stays egui's text edit; this only
//! paints the sunk well and the focus ring around it.

use eframe::egui::{self, Color32, Id, Rect, RichText, Sense, TextEdit, Ui, vec2};

use super::colors::{SHEET, SOFT, TEXT, TRAY};
use super::fonts;
use super::key::{self, corners};

/// The field is 48px high.
pub const FIELD_HEIGHT: f32 = 48.0;
const SIDE_PADDING: f32 = 14.0;
const CORNER: f32 = 14.0;
/// The typed text and the example text are both 16px Rubik 400.
const TEXT_SIZE: f32 = 16.0;
/// The example text is the soft colour at 70% of its strength.
const EXAMPLE_ALPHA: f32 = 0.7;

/// The colour of the example text: soft, at 70%.
pub fn example_colour() -> Color32 {
    let alpha = (255.0 * EXAMPLE_ALPHA).round() as u8;
    Color32::from_rgba_unmultiplied(SOFT.r(), SOFT.g(), SOFT.b(), alpha)
}

/// A text field `width` wide that shows `example` while it is empty. Returns
/// the text edit's response.
pub fn field(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
) -> egui::Response {
    leading_field(ui, id, text, example, label, width, 0.0)
}

/// `field` on the sheet's ground instead of the tray's, for a field that stands
/// inside a sunk box: the settings field is a little lighter than its box.
pub fn field_on_sheet(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
) -> egui::Response {
    leading_on(ui, id, text, example, label, width, 0.0, SHEET)
}

/// `field` with `lead` points free at its left, where a picture stands (the
/// glass of a search): the text starts after them. The frame and the focus
/// ring go round the whole field.
pub fn leading_field(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
    lead: f32,
) -> egui::Response {
    leading_on(ui, id, text, example, label, width, lead, TRAY)
}

/// The ground of a field on the open part of a row in the Connections list: a ground of its own.
pub const PART: Color32 = Color32::from_rgb(0x2E, 0x3B, 0x56);

/// `field` standing on the open part of a row in the Connections list.
pub fn field_on_part(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
) -> egui::Response {
    leading_on(ui, id, text, example, label, width, 0.0, PART)
}

/// `field` that hides what is typed in dots while `hidden` is set.
pub fn secret_field(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
    hidden: bool,
) -> egui::Response {
    leading_with(ui, id, text, example, label, width, 0.0, TRAY, hidden)
}

/// A field that hides what is typed in dots while `hidden` is set, as a password does: the
/// text is not copied from it. The secret address of a calendar is typed here, on the open part.
pub fn secret_field_on_part(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
    hidden: bool,
) -> egui::Response {
    leading_with(ui, id, text, example, label, width, 0.0, PART, hidden)
}

/// `leading_field` with its ground given.
#[allow(clippy::too_many_arguments)]
fn leading_on(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
    lead: f32,
    ground: Color32,
) -> egui::Response {
    leading_with(ui, id, text, example, label, width, lead, ground, false)
}

/// `leading_on`, with the dots of a hidden field.
#[allow(clippy::too_many_arguments)]
fn leading_with(
    ui: &mut Ui,
    id: Id,
    text: &mut String,
    example: &str,
    label: &str,
    width: f32,
    lead: f32,
    ground: Color32,
    hidden: bool,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, FIELD_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, corners(CORNER), ground);
    // One line of text, centred in the field, with 14px at each side past the lead.
    let line = ui
        .ctx()
        .fonts_mut(|fonts| fonts.row_height(&fonts::text(TEXT_SIZE)));
    let inner = Rect::from_min_max(
        egui::pos2(
            rect.left() + lead + SIDE_PADDING,
            rect.center().y - line / 2.0,
        ),
        egui::pos2(rect.right() - SIDE_PADDING, rect.center().y + line / 2.0),
    );
    let edit = TextEdit::singleline(text)
        .password(hidden)
        .id(id)
        .font(fonts::text(TEXT_SIZE))
        .text_color(TEXT)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .hint_text(RichText::new(example).font(fonts::text(TEXT_SIZE)))
        .desired_width(inner.width());
    // The text edit paints its example text in the widget's weak colour, so that colour is
    // set for this field alone.
    let response = ui
        .scope(|ui| {
            ui.visuals_mut().weak_text_color = Some(example_colour());
            ui.put(inner, edit)
        })
        .inner;
    if response.has_focus() {
        key::outline(ui.painter(), rect, CORNER);
    }
    let name = label.to_owned();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, name.clone()));
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Rect, pos2};

    #[test]
    fn the_example_text_is_as_big_as_the_typed_text_and_soft_at_seventy_percent() {
        assert_eq!(TEXT_SIZE, 16.0);
        assert_eq!(
            example_colour(),
            Color32::from_rgba_unmultiplied(0xA3, 0xB0, 0xCB, 179)
        );
    }

    #[test]
    fn the_text_stays_fourteen_pixels_from_each_side() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, FIELD_HEIGHT));
        assert_eq!(rect.shrink2(vec2(SIDE_PADDING, 0.0)).width(), 300.0 - 28.0);
    }
}
