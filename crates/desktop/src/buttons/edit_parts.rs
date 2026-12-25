//! The measures of the Edit button column and the small things every part of it
//! draws: rows placed to the point, labels, the soft lines under fields, and
//! the look's colours for the things egui draws itself (the text cursor, the
//! selection and the scroll bar).

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, Ui, UiBuilder, pos2, vec2};

use crate::look::colors::{DASHED, SELECTION, SOFT, TEXT};
use crate::look::fonts;

/// Between a part's label and its field.
pub const INNER_GAP: f32 = 4.0;
/// A label: 15px on a line 1.35 times as high, with 7px under it.
pub const LABEL_LINE_MEDIUM: f32 = 20.25;
const LABEL_BELOW: f32 = 7.0;
/// A label: 14px on a line 1.35 times as high.
/// A soft line: 13px.
pub const NOTE_SIZE: f32 = 13.0;
pub const NOTE_LINE: f32 = 17.55;
/// A note is never longer than this.
const NOTE_ROWS: usize = 2;

/// The next `height` points of the column, over its whole width.
pub fn row(ui: &mut Ui, height: f32) -> Rect {
    let size = vec2(ui.available_width(), height);
    ui.allocate_exact_size(size, Sense::hover()).0
}

/// A place of its own for one widget, so that it does not move the column on.
pub fn place(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(UiBuilder::new().max_rect(rect))
}

/// One line of words in the middle of a row `height` high.
pub fn line(ui: &mut Ui, text: &str, font: FontId, colour: Color32, height: f32) -> Rect {
    let rect = row(ui, height);
    ui.painter().text(
        pos2(rect.left(), rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        colour,
    );
    rect
}

/// A label: 15px medium and soft on a line 20.25px high, with
/// 7px under it before the field. The room above it is the caller's.
pub fn label(ui: &mut Ui, text: &str) {
    let rect = row(ui, LABEL_LINE_MEDIUM);
    ui.painter().text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        fonts::medium(15.0),
        SOFT,
    );
    ui.add_space(LABEL_BELOW);
}

/// A soft line 4px under a field, wrapped to two lines at most.
pub fn note(ui: &mut Ui, text: &str, colour: Color32) {
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    job.wrap.max_rows = NOTE_ROWS;
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: fonts::text(NOTE_SIZE),
            color: colour,
            line_height: Some(NOTE_LINE),
            ..TextFormat::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    ui.add_space(INNER_GAP);
    let rect = row(ui, galley.rows.len() as f32 * NOTE_LINE);
    // egui sets words at the top of a taller line; a pixel down puts them in its middle.
    ui.painter()
        .galley(rect.min + vec2(0.0, 1.0), galley, colour);
}

/// The look's colours for what egui draws itself, and a thin scroll bar that
/// lies over the padding and shows only while the pointer is over its area or
/// it moves.
pub fn look(ui: &mut Ui) {
    let visuals = ui.visuals_mut();
    visuals.selection.bg_fill = SELECTION;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.text_cursor.stroke = Stroke::new(2.0, TEXT);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.bg_fill = DASHED;
        widget.corner_radius = egui::CornerRadius::same(3);
    }
    let mut scroll = egui::style::ScrollStyle::floating();
    scroll.bar_width = 6.0;
    scroll.floating_width = 6.0;
    scroll.bar_outer_margin = 2.0;
    scroll.foreground_color = false;
    scroll.active_background_opacity = 0.0;
    scroll.interact_background_opacity = 0.0;
    scroll.active_handle_opacity = 1.0;
    scroll.fade.strength = 0.0;
    ui.spacing_mut().scroll = scroll;
}
