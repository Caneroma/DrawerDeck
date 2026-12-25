//! A control in the deck: a panel with its picture, its name and its number or
//! word. A wheel, a slider or one of a few is its body (`wheel.rs`, `fader.rs`,
//! `one_of.rs`). A press on its name row or on its edge takes it like a button
//! (it can be dragged, and chosen); a press on its body is for what the body does.

use eframe::egui::{Align2, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

use super::colors::{CORAL, PANEL, SOFT, TEXT, Tint, mix};
use super::fonts;
use crate::buttons::controls::WordStyle;

/// The panel's corner radius.
pub const RADIUS: f32 = 15.0;
/// Its padding: top, right, bottom and left.
pub const PADDING: [f32; 4] = [8.0, 12.0, 8.0, 12.0];
/// The space between the head and the body, as the measure has it.
const GAP: f32 = 8.0;
/// The picture and the name share a row of this height.
pub const HEAD: f32 = 22.0;
/// The picture's size in the head.
const PICTURE: f32 = 21.0;
/// The number and the word in the head: 14 points.
const NUMBER: f32 = 14.0;
/// The name: 15 points, medium.
const NAME: f32 = 15.0;
/// The name and the number sit this far below the middle of the head, so their baseline is level.
const BASELINE_DOWN: f32 = 9.0;
/// The edge that takes a press like a button does: its width.
pub const EDGE: f32 = 6.0;

/// Where a press on a control lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    /// The name row: a press chooses the control, and a drag moves it.
    Name,
    /// The edge: as the name row.
    Edge,
    /// The body: what the body does (a turn, a drag on a track, a choice).
    Body,
}

/// Where a press at `at` on a control of `rect` lands: the name row and the edge
/// are the control, the rest of it is its body. A press outside `rect` is the edge.
pub fn zone(rect: Rect, at: Pos2) -> Zone {
    let outside = !rect.contains(at);
    let on_edge =
        at.x < rect.left() + EDGE || at.x > rect.right() - EDGE || at.y > rect.bottom() - EDGE;
    if outside || on_edge {
        Zone::Edge
    } else if at.y < body(rect).top() {
        Zone::Name
    } else {
        Zone::Body
    }
}

/// The body of a control: below the head, inside the padding and the edge.
pub fn body(rect: Rect) -> Rect {
    let [top, right, bottom, left] = PADDING;
    Rect::from_min_max(
        pos2(rect.left() + left, rect.top() + top + HEAD + GAP),
        pos2(rect.right() - right, rect.bottom() - bottom),
    )
}

/// What a control's panel shows in its head and its colour.
pub struct Frame<'a> {
    pub name: &'a str,
    pub picture: &'a str,
    pub tint: Tint,
    /// The number, when the control has one (a level that is read).
    pub number: Option<String>,
    /// A word in place of the number ("Not playing", "Not here", "Went wrong"), when there is one.
    pub word: Option<&'a str>,
    /// How the word is drawn: a state in soft grey, a failure in coral.
    pub word_style: WordStyle,
    /// Dimmed: the control cannot be used now.
    pub dimmed: bool,
}

/// Paints the panel and its head. The name and the number stand on one baseline; the
/// number is white, medium, 14 points, as the phone sets it.
pub fn paint(painter: &Painter, rect: Rect, frame: &Frame) {
    painter.rect_filled(rect, super::key::corners(RADIUS), PANEL);
    let ink = if frame.dimmed {
        mix(PANEL, SOFT, 0.45)
    } else {
        TEXT
    };
    let [top, right, _, left] = PADDING;
    let head_mid = pos2(
        rect.left() + left + PICTURE / 2.0,
        rect.top() + top + HEAD / 2.0,
    );
    let picture = if frame.dimmed {
        mix(PANEL, frame.tint.bright, 0.45)
    } else {
        frame.tint.bright
    };
    super::key::picture(painter, head_mid, frame.picture, PICTURE, picture);
    let name_at = pos2(head_mid.x + PICTURE / 2.0 + 8.0, head_mid.y + BASELINE_DOWN);
    let end = rect.right() - right;
    let tail = frame
        .number
        .clone()
        .or_else(|| frame.word.map(str::to_string));
    let tail_width = tail.as_deref().map_or(0.0, |text| {
        painter
            .layout_no_wrap(text.to_string(), fonts::medium(NUMBER), ink)
            .rect
            .width()
    });
    let name_room = (end - tail_width - 8.0 - name_at.x).max(0.0);
    let clip = Rect::from_min_size(
        pos2(name_at.x, name_at.y - HEAD),
        vec2(name_room, HEAD + 4.0),
    );
    painter.with_clip_rect(clip).text(
        name_at,
        Align2::LEFT_BOTTOM,
        frame.name,
        fonts::medium(NAME),
        ink,
    );
    if let Some(text) = tail {
        let colour = match frame.word_style {
            WordStyle::Plain => TEXT,
            WordStyle::Soft => SOFT,
            WordStyle::Bad => CORAL.bright,
        };
        painter.text(
            pos2(end, name_at.y),
            Align2::RIGHT_BOTTOM,
            text,
            fonts::medium(NUMBER),
            colour,
        );
    }
}

/// The outline of a chosen control: 3px outside it, as a chosen key has.
pub fn outline(painter: &Painter, rect: Rect) {
    painter.rect_stroke(
        rect.expand(3.0),
        super::key::corners(RADIUS + 3.0),
        Stroke::new(3.0, TEXT),
        StrokeKind::Outside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> Rect {
        Rect::from_min_size(pos2(100.0, 200.0), vec2(300.0, 90.0))
    }

    #[test]
    fn the_name_row_and_the_edge_are_the_control_and_the_rest_is_its_body() {
        let r = panel();
        // The name row: the top of the head, from the panel's top down to the body.
        assert_eq!(zone(r, pos2(150.0, 205.0)), Zone::Name);
        assert_eq!(zone(r, pos2(150.0, 230.0)), Zone::Name, "the head's bottom");
        // The edges: the left, right and bottom, EDGE points wide.
        assert_eq!(zone(r, pos2(101.0, 260.0)), Zone::Edge);
        assert_eq!(zone(r, pos2(399.0, 260.0)), Zone::Edge);
        assert_eq!(zone(r, pos2(200.0, 289.0)), Zone::Edge);
        // The body: between them, below the head.
        assert_eq!(zone(r, pos2(200.0, 255.0)), Zone::Body);
        assert_eq!(
            zone(r, pos2(110.0, 245.0)),
            Zone::Body,
            "just inside the left edge"
        );
    }

    #[test]
    fn the_body_is_inside_the_padding_and_below_the_head() {
        let b = body(panel());
        assert!(b.top() >= panel().top() + PADDING[0] + HEAD);
        assert!(b.bottom() <= panel().bottom() - PADDING[2] + 0.5);
        assert!(b.left() >= panel().left() + PADDING[3]);
        assert!(b.right() <= panel().right() - PADDING[1] + 0.5);
    }
}
