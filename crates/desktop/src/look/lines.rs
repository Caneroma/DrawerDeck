//! Words one under the other, each line in a box of its own height. They are laid out before they are placed, so a
//! row can take its height from them and stand them in its middle.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId, Galley, Painter, Pos2, Ui, vec2};

/// The space between one line's box and the next.
const GAP: f32 = 2.0;
/// egui sets words this much lower in their box than a browser does.
const RAISE: f32 = 2.0;

/// One line of words: its face, colour and the height of its box.
pub struct Line<'a> {
    pub text: &'a str,
    pub font: FontId,
    pub colour: Color32,
    pub height: f32,
    /// Cut with "…" at the end of one row instead of going on in the next.
    pub one_row: bool,
    /// How far the words stand in from the left, for a dot in front of them.
    pub indent: f32,
}

impl<'a> Line<'a> {
    /// A line that wraps.
    pub fn new(text: &'a str, font: FontId, colour: Color32, height: f32) -> Self {
        Self {
            text,
            font,
            colour,
            height,
            one_row: false,
            indent: 0.0,
        }
    }
}

/// Lines laid out at one width.
pub struct Lines {
    rows: Vec<(f32, f32, Arc<Galley>)>,
    pub height: f32,
}

impl Lines {
    pub fn lay(ui: &Ui, width: f32, lines: &[Line]) -> Self {
        let mut rows = Vec::with_capacity(lines.len());
        let mut height = 0.0;
        for line in lines {
            let mut job = LayoutJob::default();
            let format = TextFormat {
                font_id: line.font.clone(),
                color: line.colour,
                line_height: Some(line.height),
                ..Default::default()
            };
            job.append(line.text, 0.0, format);
            job.wrap.max_width = width - line.indent;
            if line.one_row {
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
            }
            let galley = ui.painter().layout_job(job);
            if !rows.is_empty() {
                height += GAP;
            }
            let top = height;
            height += galley.size().y;
            rows.push((line.indent, top, galley));
        }
        Self { rows, height }
    }

    /// Paints the lines with their top left corner at `at`.
    pub fn paint(&self, painter: &Painter, at: Pos2) {
        for (indent, top, galley) in &self.rows {
            painter.galley(
                at + vec2(*indent, *top - RAISE),
                galley.clone(),
                Color32::WHITE,
            );
        }
    }
}
