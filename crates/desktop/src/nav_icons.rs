//! Drawn icons for the sidebar: one stroke weight, one size, painted with the
//! egui painter in the row's text colour. The icons are plain shapes: a phone,
//! a grid of keys, stacked pages, sliders and a power symbol.

use eframe::egui::{self, CornerRadius, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::sections::Section;

const STROKE_WIDTH: f32 = 1.6;
/// Side of the icon box the sidebar gives each icon.
pub const ICON_SIZE: f32 = 20.0;

/// Draws the icon for a section.
pub fn section_icon(painter: &egui::Painter, rect: Rect, section: Section, color: egui::Color32) {
    let stroke = Stroke::new(STROKE_WIDTH, color);
    match section {
        Section::Connect => phone(painter, rect, stroke),
        Section::Macros => keys(painter, rect, stroke),
        Section::Pages => pages(painter, rect, stroke),
        Section::Settings => sliders(painter, rect, stroke),
        Section::Updates => download_tray(painter, rect, stroke),
    }
}

/// Draws the power symbol used by Quit.
pub fn power(painter: &egui::Painter, rect: Rect, color: egui::Color32) {
    let stroke = Stroke::new(STROKE_WIDTH, color);
    let centre = rect.center() + vec2(0.0, 1.0);
    let radius = rect.width().min(rect.height()) * 0.36;
    // The gap at the top of the ring is 60 degrees wide, centred on straight up.
    let start = -std::f32::consts::FRAC_PI_2 + 0.5;
    let end = start + std::f32::consts::TAU - 1.0;
    let steps = 24;
    let arc: Vec<Pos2> = (0..=steps)
        .map(|step| {
            let angle = start + (end - start) * step as f32 / steps as f32;
            centre + radius * vec2(angle.cos(), angle.sin())
        })
        .collect();
    painter.line(arc, stroke);
    painter.line_segment(
        [
            pos2(centre.x, centre.y - radius - 2.0),
            pos2(centre.x, centre.y - 1.0),
        ],
        stroke,
    );
}

fn phone(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let body = Rect::from_center_size(rect.center(), vec2(ICON_SIZE * 0.55, ICON_SIZE * 0.9));
    painter.rect_stroke(body, CornerRadius::same(4), stroke, StrokeKind::Middle);
    let dot = pos2(body.center().x, body.bottom() - 4.0);
    painter.circle_filled(dot, 1.2, stroke.color);
}

fn keys(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let cell = ICON_SIZE * 0.4;
    let gap = ICON_SIZE * 0.2;
    let origin = rect.center() - vec2(cell + gap / 2.0, cell + gap / 2.0);
    for row in 0..2 {
        for column in 0..2 {
            let min = origin + vec2(column as f32 * (cell + gap), row as f32 * (cell + gap));
            painter.rect_stroke(
                Rect::from_min_size(min, vec2(cell, cell)),
                CornerRadius::same(3),
                stroke,
                StrokeKind::Middle,
            );
        }
    }
}

fn pages(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let size = vec2(ICON_SIZE * 0.66, ICON_SIZE * 0.66);
    let back = Rect::from_min_size(rect.center() - size * 0.5 + vec2(4.0, -4.0), size);
    let front = Rect::from_min_size(rect.center() - size * 0.5 + vec2(-4.0, 3.0), size);
    painter.rect_stroke(back, CornerRadius::same(3), stroke, StrokeKind::Middle);
    painter.rect_stroke(front, CornerRadius::same(3), stroke, StrokeKind::Middle);
}

/// An arrow going down into a tray: the Updates section.
fn download_tray(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let centre_x = rect.center().x;
    let arrow_bottom = rect.top() + rect.height() * 0.6;
    painter.line_segment(
        [
            pos2(centre_x, rect.top() + 1.0),
            pos2(centre_x, arrow_bottom),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(centre_x - 4.5, arrow_bottom - 4.5),
            pos2(centre_x, arrow_bottom),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(centre_x + 4.5, arrow_bottom - 4.5),
            pos2(centre_x, arrow_bottom),
        ],
        stroke,
    );
    let tray_y = rect.bottom() - 1.0;
    let left = rect.left() + 2.0;
    let right = rect.right() - 2.0;
    painter.line_segment([pos2(left, tray_y - 6.0), pos2(left, tray_y)], stroke);
    painter.line_segment([pos2(left, tray_y), pos2(right, tray_y)], stroke);
    painter.line_segment([pos2(right, tray_y), pos2(right, tray_y - 6.0)], stroke);
}

fn sliders(painter: &egui::Painter, rect: Rect, stroke: Stroke) {
    let knobs = [0.3, 0.7, 0.45];
    for (index, knob) in knobs.into_iter().enumerate() {
        let y = rect.top() + rect.height() * (0.2 + 0.3 * index as f32);
        let left = rect.left() + 2.0;
        let right = rect.right() - 2.0;
        painter.line_segment([pos2(left, y), pos2(right, y)], stroke);
        let x = left + (right - left) * knob;
        painter.circle_filled(pos2(x, y), 3.0, stroke.color);
    }
}
