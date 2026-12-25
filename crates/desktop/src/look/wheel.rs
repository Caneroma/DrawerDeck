//! The wheel: a rubber grip ring lying in a sunk slot, with a row of small lamps
//! above it, as the volume wheel of the phone (`web/public/js/look/core.js`, `wheel`). Turning it moves the ribs under
//! the finger; the lamps show how far it is. A wheel of keys has no lamps and no
//! number: the PC does not know how far it is.
//!
//! The grip is a mesh of colours: each point of the grip's width gets the light of
//! its ribs, and the colours between the points are interpolated by the GPU.

use std::f32::consts::PI;

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

use super::colors::{CYAN, INK, mix};
use crate::buttons::controls::WHEEL_SPAN_PX;

/// The lamps above the grip.
pub const LAMPS: usize = 25;
/// The rubber's ribs: one every 11 points of the surface that turns.
pub const RIB: f32 = 11.0;
/// The wheel's rubber in the phone's measure: how many ribs stand on the drum's visible
/// half, the edge the drum curves away at, and the lip under the drum's edge.
const EDGE: f32 = 75.0 * PI / 180.0;
const LIP: f32 = 4.0;
/// Samples taken across one point of the grip, for the ribs' edges.
const SAMPLES: usize = 4;
/// The slot the grip lies in, the box, and its corners.
const SLOT: Color32 = Color32::from_rgb(0x06, 0x0A, 0x13);
const BOX_RADIUS: f32 = 14.0;
const GRIP_RADIUS: f32 = 8.0;
/// The rubber's colours: the deep grooves, the body and the soft tops of the ribs.
const DEEP: [f32; 3] = [12.0, 12.0, 14.0];
const BODY: [f32; 3] = [60.0, 59.0, 62.0];
const SOFT: [f32; 3] = [112.0, 109.0, 110.0];
/// The rubber when the PC is not there: the still grey of the phone.
const STILL: [f32; 3] = [44.0, 46.0, 52.0];
/// The lamps that are off, and the lamps of a dimmed wheel.
const LAMP_OFF: Color32 = Color32::from_rgb(0x1C, 0x33, 0x45);
const LAMP_DIM: Color32 = Color32::from_rgb(0x3A, 0x48, 0x67);
/// The height of the lamp row, and the gap under it.
const LAMP_ROW: f32 = 5.0;
const LAMP_GAP: f32 = 4.0;
/// The box's padding: 4 above and below, 6 at the sides; the lamps stand 5 further in.
const BOX_TOP: f32 = 4.0;
const BOX_SIDE: f32 = 6.0;
const BOX_BOTTOM: f32 = 4.0;
const LAMP_INSET: f32 = 5.0;
/// The lamp's radius.
const LAMP_R: f32 = 2.5;

/// How many lamps are lit for `value` (0 to 1): as the phone lights them, the first
/// `ceil(value × 25)`.
pub fn lit_lamps(value: f64) -> usize {
    let value = value.clamp(0.0, 1.0);
    ((value * LAMPS as f64 - 1e-6).ceil().max(0.0) as usize).min(LAMPS)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One broad soft light, a little left of the middle, as the phone has it.
fn light(t: f32) -> f32 {
    0.1 + 0.9 * t.cos().max(0.0).powf(1.6)
}

/// The light of the ribs at each point `x` of a grip `w` points wide, turned to `value`:
/// the ribs are `RIB` apart on the surface, spaced by their angle round the drum, each
/// rib a little round, and the drum's edges turn away from the light.
pub fn ribs(w: f32, value: f64) -> Vec<f32> {
    let columns = w.ceil().max(1.0) as usize;
    let radius = w / 2.0 / EDGE.sin();
    let at = value as f32 * WHEEL_SPAN_PX;
    (0..columns)
        .map(|x| {
            let mut sum = 0.0;
            for i in 0..SAMPLES {
                let across = (x as f32 + (i as f32 + 0.5) / SAMPLES as f32 - w / 2.0) / radius;
                let a = across.clamp(-1.0, 1.0).asin();
                let s = radius * a;
                let u = (s - at) / RIB;
                let c = u - u.round();
                let t = ((c.abs() - 0.26) / 0.24).clamp(0.0, 1.0);
                let lean = c * 1.1 + c.signum() * 6.0 * t * (1.0 - t) * 0.36;
                let shoulder = 1.0 - 0.58 * t * t * (3.0 - 2.0 * t);
                sum += light(a + lean) * shoulder * (0.3 + 0.7 * a.cos());
            }
            sum / SAMPLES as f32
        })
        .collect()
}

/// The light at each point of the grip's edge, where the ribs do not reach.
fn lip(w: f32) -> Vec<f32> {
    let columns = w.ceil().max(1.0) as usize;
    let radius = w / 2.0 / EDGE.sin();
    (0..columns)
        .map(|x| {
            let across = ((x as f32 + 0.5) - w / 2.0) / radius;
            light(across.clamp(-1.0, 1.0).asin()) * 0.5
        })
        .collect()
}

/// The colour of the rubber at a light `b` (0 to 1 and more): the deep groove to the body, then to the soft top.
fn rubber(b: f32, dim: bool) -> Color32 {
    let body = if dim {
        lerp_rgb(BODY, STILL, 0.7)
    } else {
        BODY
    };
    let soft = if dim {
        lerp_rgb(SOFT, STILL, 0.8)
    } else {
        SOFT
    };
    let t = b * 1.7;
    let rgb = if t < 1.0 {
        lerp_rgb(DEEP, body, t)
    } else {
        lerp_rgb(body, soft, (t - 1.0).min(1.0))
    };
    Color32::from_rgb(rgb[0] as u8, rgb[1] as u8, rgb[2] as u8)
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

/// The rows of the grip: `edge` rows of the lip above the middle, one middle row that
/// is stretched to fill the grip, and `edge` rows below.
fn rows_of(height: f32) -> (usize, usize) {
    let edge = ((LIP + 5.0).min(height / 2.0)).floor().max(1.0) as usize;
    (edge, 2 * edge + 1)
}

/// The colour of row `y` (0 to 2·edge) at the light of column `x`.
fn row_colour(y: usize, edge: usize, lip_at: f32, rib_at: f32, dim: bool) -> Color32 {
    let rows = 2 * edge + 1;
    let low = y > edge;
    // points from the nearer edge of the grip
    let c = if low {
        (rows - y) as f32 - 0.5
    } else {
        y as f32 + 0.5
    };
    let m = if y == edge {
        1.0
    } else {
        smooth(LIP - 0.5, LIP + 4.0, c)
    };
    let round = (0.45 + 0.55 * smooth(0.0, 2.0, c))
        * if low { 0.72 } else { 1.0 }
        * (1.0 - 0.45 * (-((c - LIP) / 0.9).powi(2)).exp());
    rubber(lip_at * round * (1.0 - m) + rib_at * m, dim)
}

/// Where strip row `r` lies in a grip `height` points high: the lip rows of one point
/// above the middle, the middle row stretched to fill the grip, then the lip rows below.
fn row_span(r: usize, edge: usize, height: f32) -> (f32, f32) {
    if r < edge {
        (r as f32, r as f32 + 1.0)
    } else if r == edge {
        (edge as f32, height - edge as f32)
    } else {
        let top = height - edge as f32 + (r - edge - 1) as f32;
        (top, top + 1.0)
    }
}

/// The grip's mesh: one quad row per strip row, its columns across `slot`. Each column
/// point has the colour of the ribs and lip either side of it, and the GPU interpolates
/// the colours between the points.
fn grip_mesh(slot: Rect, value: f64, dim: bool) -> Mesh {
    let (edge, rows) = rows_of(slot.height());
    let ribs = ribs(slot.width(), value);
    let lips = lip(slot.width());
    let columns = ribs.len();
    let mut mesh = Mesh::default();
    for r in 0..rows {
        let (top, bottom) = row_span(r, edge, slot.height());
        for j in 0..=columns {
            let left = j.saturating_sub(1).min(columns - 1);
            let right = j.min(columns - 1);
            let colour = row_colour(
                r,
                edge,
                (lips[left] + lips[right]) / 2.0,
                (ribs[left] + ribs[right]) / 2.0,
                dim,
            );
            let x = slot.left() + j as f32;
            mesh.colored_vertex(pos2(x, slot.top() + top), colour);
            mesh.colored_vertex(pos2(x, slot.top() + bottom), colour);
        }
        let base = (r * 2 * (columns + 1)) as u32;
        for j in 0..columns as u32 {
            let a = base + 2 * j;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, d);
        }
    }
    mesh
}

/// The lamp row and the grip of a wheel that fills `body`, and its box. With `blind`
/// there is no lamp row: the grip takes its place.
pub fn parts(body: Rect, blind: bool) -> (Rect, Rect) {
    let box_inner = Rect::from_min_max(
        pos2(body.left() + BOX_SIDE, body.top() + BOX_TOP),
        pos2(body.right() - BOX_SIDE, body.bottom() - BOX_BOTTOM),
    );
    let row = Rect::from_min_size(
        pos2(body.left() + BOX_SIDE + LAMP_INSET, body.top() + BOX_TOP),
        vec2(body.width() - 2.0 * (BOX_SIDE + LAMP_INSET), LAMP_ROW),
    );
    if blind {
        return (row, box_inner);
    }
    let grip_top = body.top() + BOX_TOP + LAMP_ROW + LAMP_GAP;
    let grip = Rect::from_min_max(pos2(box_inner.left(), grip_top), box_inner.max);
    (row, grip)
}

/// The centres of the lamps along `row`, from its left to its right end.
pub fn lamp_centres(row: Rect) -> Vec<Pos2> {
    (0..LAMPS)
        .map(|i| {
            let t = i as f32 / (LAMPS - 1) as f32;
            pos2(
                row.left() + LAMP_R + t * (row.width() - 2.0 * LAMP_R),
                row.center().y,
            )
        })
        .collect()
}

/// Paints a wheel in `body`: its lamps (none when `blind`) in the cyan of the phone,
/// and its grip turned to `value`. `dimmed`: the PC is not there, so the colours go still.
/// The button's colour is not used here: only the picture takes it.
pub fn paint(painter: &Painter, body: Rect, value: f64, blind: bool, dimmed: bool) {
    painter.rect_filled(body, super::key::corners(BOX_RADIUS), SLOT);
    let (row, grip) = parts(body, blind);
    if !blind {
        let lit = lit_lamps(value);
        for (i, centre) in lamp_centres(row).into_iter().enumerate() {
            let colour = match (i < lit, dimmed) {
                (true, true) => LAMP_DIM,
                (true, false) => CYAN,
                (false, _) => LAMP_OFF,
            };
            painter.circle_filled(centre, LAMP_R, colour);
        }
    }
    painter.add(Shape::mesh(grip_mesh(grip, value, dimmed)));
    painter.rect_stroke(
        grip,
        super::key::corners(GRIP_RADIUS),
        Stroke::new(1.0, mix(SLOT, INK, 0.3)),
        eframe::egui::StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    fn luminance(c: Color32) -> f32 {
        f32::from(c.r()) * 0.3 + f32::from(c.g()) * 0.59 + f32::from(c.b()) * 0.11
    }

    #[test]
    fn the_lamps_light_as_the_phone_lights_them_the_first_ceil_of_value_times_25() {
        assert_eq!(lit_lamps(0.0), 0, "nothing lit at zero");
        assert_eq!(lit_lamps(1.0), LAMPS);
        assert_eq!(
            lit_lamps(0.7),
            18,
            "0.7 of 25 is 17.5: the eighteenth lamp is lit"
        );
        assert_eq!(lit_lamps(0.04), 1);
        assert_eq!(lit_lamps(-1.0), 0);
        assert_eq!(lit_lamps(2.0), LAMPS);
        let mut last = 0;
        for step in 0..=100 {
            let now = lit_lamps(f64::from(step) / 100.0);
            assert!(now >= last, "turning up lights more lamps, never fewer");
            last = now;
        }
    }

    #[test]
    fn the_ribs_repeat_every_rib_of_surface_as_the_grip_turns() {
        let width = 200.0;
        let base = ribs(width, 0.25);
        let turned = ribs(width, 0.25 + f64::from(RIB) / f64::from(WHEEL_SPAN_PX));
        for (x, (a, b)) in base.iter().zip(&turned).enumerate() {
            assert!((a - b).abs() < 1e-3, "one rib on: the same light at {x}");
        }
    }

    #[test]
    fn the_ends_of_the_grip_go_into_the_dark_and_the_middle_is_lit() {
        let w = 300.0;
        let r = ribs(w, 0.5);
        let lips = lip(w);
        let middle = w as usize / 2;
        let edge_light = lips[1] + r[1];
        let middle_light = lips[middle] + r[middle];
        assert!(
            edge_light < middle_light * 0.5,
            "the edge {edge_light} against the middle {middle_light}"
        );
    }

    #[test]
    fn the_rubber_is_deep_at_no_light_and_soft_at_full_light_and_dims_to_still() {
        assert_eq!(rubber(0.0, false), Color32::from_rgb(12, 12, 14));
        assert!(luminance(rubber(0.6, false)) > luminance(rubber(0.2, false)));
        assert!(
            luminance(rubber(1.0, true)) < luminance(rubber(1.0, false)),
            "a dim grip is darker"
        );
    }

    #[test]
    fn the_grip_is_a_mesh_of_one_quad_row_per_strip_row_with_the_middle_stretched() {
        let slot = Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 30.0));
        let mesh = grip_mesh(slot, 0.4, false);
        let (edge, rows) = rows_of(30.0);
        assert_eq!(edge, 9);
        assert_eq!(rows, 19);
        let columns = 120;
        assert_eq!(mesh.vertices.len(), rows * 2 * (columns + 1));
        assert_eq!(mesh.indices.len(), rows * columns * 6);
        // the middle row is stretched across the grip; the lip rows are one point each, above and below
        assert_eq!(row_span(edge, edge, 30.0), (9.0, 21.0));
        assert_eq!(row_span(0, edge, 30.0), (0.0, 1.0));
        assert_eq!(row_span(2 * edge, edge, 30.0), (29.0, 30.0));
    }

    #[test]
    fn the_lamp_row_is_as_wide_as_the_body_less_the_box_and_the_grip_is_under_it() {
        let body = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 47.0));
        let (row, grip) = parts(body, false);
        assert_eq!(row.left(), 10.0 + BOX_SIDE + LAMP_INSET);
        assert_eq!(row.right(), 210.0 - BOX_SIDE - LAMP_INSET);
        assert_eq!(row.top(), 20.0 + BOX_TOP);
        assert!(grip.top() >= row.bottom() + LAMP_GAP - 1e-4);
        assert!(
            (grip.height() - 30.0).abs() < 1e-4,
            "the grip is 30 points high"
        );
        assert!(grip.bottom() <= body.bottom() - BOX_BOTTOM + 1e-4);
        let centres = lamp_centres(row);
        assert_eq!(centres.len(), LAMPS);
        assert!((centres[0].x - (row.left() + LAMP_R)).abs() < 1e-4);
        assert!((centres[LAMPS - 1].x - (row.right() - LAMP_R)).abs() < 1e-4);
    }

    #[test]
    fn a_wheel_of_keys_has_no_lamp_row_and_its_grip_takes_the_row_place() {
        let body = Rect::from_min_size(pos2(10.0, 20.0), vec2(200.0, 47.0));
        let (_, grip) = parts(body, true);
        assert_eq!(grip.top(), 20.0 + BOX_TOP);
        assert_eq!(grip.bottom(), body.bottom() - BOX_BOTTOM);
    }
}
