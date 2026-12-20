//! Vector icons for the Pages rows, drawn with the egui painter so they need no
//! font and look the same on every platform. Each icon fits a square of about
//! 20 px centred in the tile and takes the text colour of its row.

use eframe::egui::{
    Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageIcon {
    /// A gauge: an arc with a needle, for AI usage windows.
    Usage,
    /// A chip with pins, for CPU, memory and temperatures.
    System,
    /// Four squares, for the buttons grid.
    Macros,
    /// A play triangle, for now playing and transport.
    Media,
    /// A keyboard: a row of keys and a space bar.
    Keyboard,
    /// A pad with a button divider, for the touchpad.
    Touchpad,
}

const STROKE_WIDTH: f32 = 1.6;

/// Draws `icon` centred in `tile` with `color`.
pub fn draw(painter: &Painter, tile: Rect, icon: PageIcon, color: Color32) {
    let c = tile.center();
    let s = 20.0;
    let stroke = Stroke::new(STROKE_WIDTH, color);
    match icon {
        PageIcon::Usage => {
            let radius = s * 0.5;
            let centre = pos2(c.x, c.y + s * 0.15);
            let arc: Vec<Pos2> = (0..=24)
                .map(|step| {
                    let angle = std::f32::consts::PI * (1.0 + step as f32 / 24.0);
                    centre + vec2(angle.cos(), angle.sin()) * radius
                })
                .collect();
            painter.add(Shape::line(arc, stroke));
            let tip = centre + vec2(0.45, -0.89) * (radius * 0.8);
            painter.line_segment([centre, tip], stroke);
            painter.circle_filled(centre, 1.8, color);
        }
        PageIcon::System => {
            let body = Rect::from_center_size(c, vec2(s * 0.7, s * 0.7));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let core = Rect::from_center_size(c, vec2(s * 0.3, s * 0.3));
            painter.rect_filled(core, CornerRadius::same(1), color);
            for offset in [-0.2, 0.2] {
                let x = c.x + offset * s;
                painter.line_segment([pos2(x, body.top() - 3.0), pos2(x, body.top())], stroke);
                painter.line_segment(
                    [pos2(x, body.bottom()), pos2(x, body.bottom() + 3.0)],
                    stroke,
                );
                let y = c.y + offset * s;
                painter.line_segment([pos2(body.left() - 3.0, y), pos2(body.left(), y)], stroke);
                painter.line_segment([pos2(body.right(), y), pos2(body.right() + 3.0, y)], stroke);
            }
        }
        PageIcon::Macros => {
            let square = s * 0.42;
            let half = (square + s * 0.16) * 0.5;
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let rect =
                    Rect::from_center_size(c + vec2(dx * half, dy * half), vec2(square, square));
                painter.rect_stroke(rect, CornerRadius::same(2), stroke, StrokeKind::Middle);
            }
        }
        PageIcon::Media => {
            let points = vec![
                pos2(c.x - s * 0.3, c.y - s * 0.45),
                pos2(c.x - s * 0.3, c.y + s * 0.45),
                pos2(c.x + s * 0.45, c.y),
            ];
            painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
        }
        PageIcon::Keyboard => {
            let body = Rect::from_center_size(c, vec2(s, s * 0.68));
            painter.rect_stroke(body, CornerRadius::same(3), stroke, StrokeKind::Middle);
            for x in [-0.33, -0.11, 0.11, 0.33] {
                painter.circle_filled(pos2(c.x + x * s, c.y - s * 0.14), 1.1, color);
            }
            painter.line_segment(
                [
                    pos2(c.x - s * 0.25, c.y + s * 0.14),
                    pos2(c.x + s * 0.25, c.y + s * 0.14),
                ],
                stroke,
            );
        }
        PageIcon::Touchpad => {
            let pad = Rect::from_center_size(c, vec2(s * 0.9, s * 0.68));
            painter.rect_stroke(pad, CornerRadius::same(3), stroke, StrokeKind::Middle);
            painter.line_segment(
                [
                    pos2(pad.left(), pad.bottom() - s * 0.2),
                    pos2(pad.right(), pad.bottom() - s * 0.2),
                ],
                stroke,
            );
            painter.line_segment(
                [pos2(c.x, pad.bottom() - s * 0.2), pos2(c.x, pad.bottom())],
                stroke,
            );
        }
    }
}
