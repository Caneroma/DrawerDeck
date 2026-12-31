//! The pictures of the way's pages: the cards with a picture in a ball, the
//! tiles of results, the row of three tabs, the search field with its glass, the
//! headings and the buttons. Every control is a stop of the keyboard (`nav`); a
//! control that has the keyboard shows a white frame. Nothing here decides
//! anything; the pages say what a press means.

use eframe::egui::{
    self, Align2, Color32, Id, Painter, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2,
};

use super::nav;
use super::results::SLATE;
use super::sheet::Step;
use crate::buttons::deck::tint_of;
use crate::buttons::edit_parts::place;
use crate::buttons::overlay;
use crate::buttons::widgets;
use crate::look::colors::{SOFT, TEXT, TRAY, Tint};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};
use crate::look::logos;

/// The faces and sides of a card and of a small card, the tab that is chosen,
/// the frame of the tile Enter takes (`#74A8FF`, 3px), and the hover of a card.
pub const CARD_FACE: Color32 = Color32::from_rgb(0x20, 0x2D, 0x46);
pub const CARD_SIDE: Color32 = Color32::from_rgb(0x13, 0x1C, 0x2F);
pub const SMALL_FACE: Color32 = Color32::from_rgb(0x1B, 0x27, 0x40);
pub const SMALL_SIDE: Color32 = Color32::from_rgb(0x12, 0x1A, 0x2B);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x26, 0x35, 0x54);
pub const ENTER_RING: Color32 = Color32::from_rgb(0x74, 0xA8, 0xFF);
pub const TAB_FACE: Color32 = Color32::from_rgb(0x2B, 0x39, 0x54);
pub const TAB_EDGE: Color32 = Color32::from_rgb(0x41, 0x50, 0x6F);
pub const TAB_SIDE: Color32 = Color32::from_rgb(0x1A, 0x24, 0x39);
/// The words of a side of a switch, and the room they have at each end of it at least.
const TAB_WORDS: f32 = 15.0;
const TAB_PADDING: f32 = 10.0;
/// The room a logo and its gap take in a side of a switch.
const TAB_LOGO: f32 = 24.0;
/// The title's size and the room the X takes at its right.
const TITLE_SIZE: f32 = 27.0;
const TITLE_SIDE: f32 = 60.0;

/// The room a scrolled list gives round its content: frames, focus rings and
/// the lip under a tile are drawn in it, not cut off.
pub const ROOM: f32 = 10.0;
/// The glass of a search: its box at 16px from the left, and the field's room for it.
const GLASS_LEFT: f32 = 16.0;
const GLASS_TOP: f32 = 14.0;
const GLASS: f32 = 22.0;
pub const GLASS_LEAD: f32 = 36.0;

/// The picture of a card, a tile or a ball: a name of the picture set, or a
/// program's own picture, or its letter when it has none.
pub enum Pic {
    Symbol(&'static str),
    Program {
        name: String,
        icon: Option<TextureHandle>,
    },
}

/// The sizes of a card: the big ones of the first page, the compact ones of a
/// window under 900 wide, and the small one of the script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Big,
    Compact,
    Small,
    /// A ready-made choice of the info tile page: a picture of 36, a name of 15 and a line of 13.
    Ready,
}

impl Card {
    /// The ball's side, its corner, the words' size and the line under them.
    fn sizes(self) -> (f32, f32, f32, f32) {
        match self {
            Card::Big => (56.0, 16.0, 18.0, 15.0),
            Card::Compact => (44.0, 12.0, 16.0, 14.0),
            Card::Small => (42.0, 12.0, 15.0, 13.0),
            Card::Ready => (36.0, 14.0, 15.0, 13.0),
        }
    }

    /// The room the words have beside the ball, as `card` sets it, for a card `cell` wide.
    pub fn words_width(self, cell: f32) -> f32 {
        let (ball, ..) = self.sizes();
        let (pad, gap) = if self == Card::Small {
            (11.0, 12.0)
        } else {
            (18.0, 16.0)
        };
        cell - 2.0 * pad - ball - gap
    }
}

/// How high the words of a card are in `width`: the name and the line under it.
pub fn card_words_height(painter: &Painter, kind: Card, width: f32, words: &Label) -> f32 {
    let (_, _, title_size, line_size) = kind.sizes();
    let title = painter
        .layout(
            words.title.to_owned(),
            fonts::medium(title_size),
            TEXT,
            width,
        )
        .size()
        .y;
    let line = words.line.map_or(0.0, |line| {
        painter
            .layout(line.to_owned(), fonts::text(line_size), SOFT, width)
            .size()
            .y
    });
    let gap = if kind == Card::Small { 2.0 } else { 4.0 };
    title + gap + line
}

/// The words of a card or a tile: the name, the line under it, and the word of
/// its key on the right ("Enter" for the one Enter takes).
pub struct Label<'a> {
    pub title: &'a str,
    pub line: Option<&'a str>,
    pub key: Option<&'a str>,
}

/// A card: a ball with its picture in its colour, a title and a line under it.
/// Returns true when it is pressed.
/// The room a word at the right of a card takes from its title.
const KEY_WORD_ROOM: f32 = 64.0;

pub fn card(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    picture: &'static str,
    colour: &str,
    words: &Label,
    kind: Card,
) -> bool {
    logo_card(ui, at, id, (picture, None), colour, words, kind)
}

/// A card whose ball holds the logo of the AI program `logo`, where that has one.
pub fn logo_card(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    (picture, logo): (&'static str, Option<&str>),
    colour: &str,
    words: &Label,
    kind: Card,
) -> bool {
    let (ball_size, _, title_size, line_size) = kind.sizes();
    let pad = if kind == Card::Small { 11.0 } else { 18.0 };
    let (response, face_at) = card_face(ui, at, id, kind);
    let Some(face_at) = face_at else {
        return false;
    };
    let painter = ui.painter();
    let ball = Rect::from_min_size(
        pos2(face_at.left() + pad, face_at.center().y - ball_size / 2.0),
        vec2(ball_size, ball_size),
    );
    let tint = tint_of(colour);
    painter.rect_filled(ball, key::corners(ball_size * 0.28), tint.deep);
    let square = Rect::from_center_size(ball.center(), vec2(ball_size, ball_size) * 0.65);
    if !logo.is_some_and(|name| logos::draw(painter, square, name, false)) {
        key::picture(
            painter,
            ball.center(),
            picture,
            ball_size * 0.55,
            tint.bright,
        );
    }
    let left = ball.right() + if kind == Card::Small { 12.0 } else { 16.0 };
    // A word at the right, such as "Now", leaves its room to the words. On a ready-made card it sits on
    // the row of the name and the line keeps the whole width; the other cards keep their place in the middle.
    let ready = kind == Card::Ready;
    let words_width = face_at.right() - pad - left;
    let key_room = words.key.map_or(0.0, |_| KEY_WORD_ROOM);
    let title_galley = painter.layout(
        words.title.to_owned(),
        fonts::medium(title_size),
        TEXT,
        words_width - key_room,
    );
    let line_width = if ready {
        words_width
    } else {
        words_width - key_room
    };
    let line_galley = painter.layout(
        words.line.unwrap_or("").to_owned(),
        fonts::text(line_size),
        SOFT,
        line_width,
    );
    let gap = if kind == Card::Small { 2.0 } else { 4.0 };
    let line_height = line_galley.size().y;
    let block = title_galley.size().y + gap + line_height;
    let top = face_at.center().y - block / 2.0;
    if let Some(word) = words.key {
        let at = if ready {
            pos2(face_at.right() - pad, top + title_galley.size().y / 2.0)
        } else {
            pos2(face_at.right() - pad, face_at.center().y)
        };
        painter.text(at, Align2::RIGHT_CENTER, word, fonts::text(14.0), SOFT);
    }
    painter.galley(pos2(left, top), title_galley, TEXT);
    painter.galley(pos2(left, top + block - line_height), line_galley, SOFT);
    let name = format!("{}, {}", words.title, words.line.unwrap_or(""));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone()));
    response.clicked()
}

/// The face of a card with its side, hover and focus; a press moves it down. `None` for the
/// face of a card that is scrolled out of sight.
pub fn card_face(ui: &mut Ui, at: Rect, id: Id, kind: Card) -> (egui::Response, Option<Rect>) {
    let response = ui
        .interact(at, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    nav::register(ui.ctx(), id, at);
    if response.has_focus() {
        ui.scroll_to_rect(at, None);
    }
    if !ui.is_rect_visible(at) {
        return (response, None);
    }
    let (_, corner, ..) = kind.sizes();
    let (face, side, lip) = match kind {
        Card::Small => (SMALL_FACE, SMALL_SIDE, 3.0),
        _ => (CARD_FACE, CARD_SIDE, 4.0),
    };
    let down = response.is_pointer_button_down_on() && response.hovered();
    let painter = ui.painter();
    let travel = if down { 3.0 } else { 0.0 };
    let face_at = at.translate(vec2(0.0, travel));
    painter.rect_filled(
        at.translate(vec2(0.0, lip)),
        key::corners(corner + 2.0),
        side,
    );
    let face = if response.hovered() && !down {
        CARD_HOVER
    } else {
        face
    };
    painter.rect_filled(face_at, key::corners(corner + 2.0), face);
    if response.has_focus() {
        key::outline(painter, face_at, corner + 2.0);
    }
    (response, Some(face_at))
}

/// The tile's words and their sizes, as the tile sets them.
const TILE_NAME: f32 = 16.0;
const TILE_LINE: f32 = 14.0;
const TILE_MIN: f32 = 60.0;
const TILE_BALL: f32 = 38.0;

/// How high a tile is for its words in `width`: at least 60, and taller when
/// its words need more, as the tile grows with its text.
pub fn tile_height(painter: &Painter, label: &Label, width: f32) -> f32 {
    let text_width = (width - 12.0 - TILE_BALL - 12.0 - 12.0 - key_width(painter, label)).max(40.0);
    let name = name_galley(painter, label.title, text_width);
    let line = label
        .line
        .map(|words| painter.layout(words.to_owned(), fonts::text(TILE_LINE), SOFT, text_width));
    let block = name.size().y + line.map_or(0.0, |l| 3.0 + l.size().y);
    (block + 16.0).max(TILE_MIN)
}

/// A program's name in a tile: at most two lines, then "..." where it is cut.
/// The whole name stays for screen readers, which read the tile's title.
fn name_galley(painter: &Painter, title: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let whole = painter.layout(title.to_owned(), fonts::text(TILE_NAME), TEXT, width);
    if whole.rows.len() <= 2 {
        return whole;
    }
    let chars: Vec<char> = title.chars().collect();
    // The longest start of the name that, with "...", still takes two lines at most.
    let (mut low, mut high) = (0usize, chars.len());
    while low < high {
        let middle = (low + high).div_ceil(2);
        let cut: String = chars[..middle]
            .iter()
            .collect::<String>()
            .trim_end()
            .to_owned()
            + "...";
        if painter
            .layout(cut, fonts::text(TILE_NAME), TEXT, width)
            .rows
            .len()
            <= 2
        {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let cut: String = chars[..low]
        .iter()
        .collect::<String>()
        .trim_end()
        .to_owned()
        + "...";
    painter.layout(cut, fonts::text(TILE_NAME), TEXT, width)
}

/// The room the key's word takes at the right of a tile.
fn key_width(painter: &Painter, label: &Label) -> f32 {
    label.key.map_or(0.0, |word| {
        painter
            .layout_no_wrap(word.to_owned(), fonts::text(14.0), SOFT)
            .size()
            .x
            + 12.0
    })
}

/// A tile of a result or a list: its picture in a ball and its words. `ring` is
/// the frame that marks it; a tile with the keyboard shows a white frame unless
/// it has one. Returns true when it is pressed.
pub fn tile(
    ui: &mut Ui,
    face: Rect,
    id: Id,
    label: &Label,
    pic: Pic,
    colour: &str,
    ring: Option<Color32>,
) -> bool {
    nav::register(ui.ctx(), id, face);
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    if focused {
        ui.scroll_to_rect(face, None);
    }
    let ring = ring.or(focused.then_some(TEXT));
    let tint = tint_of(colour);
    let Label {
        title,
        line,
        key: key_word,
    } = *label;
    overlay::tile_ringed(ui, face, id, title, ring, |painter, face| {
        let ball = Rect::from_min_size(
            pos2(face.left() + 12.0, face.center().y - TILE_BALL / 2.0),
            vec2(TILE_BALL, TILE_BALL),
        );
        match &pic {
            Pic::Symbol(name) => paint_ball(painter, ball, name, tint, TILE_BALL),
            Pic::Program { name, icon } => {
                // A program's own picture stands on the slate tint, as a ball does.
                // A logo stands by itself; a letter has the slate tint behind it, as a ball does.
                if icon.is_none() {
                    painter.rect_filled(ball, key::corners(11.0), tint_of(SLATE).deep);
                }
                let inset = if icon.is_some() { 3.0 } else { 4.0 };
                widgets::badge(painter, ball.shrink(inset), Some(name), icon.as_ref());
            }
        }
        let width = face.right() - 12.0 - (ball.right() + 12.0) - key_width(painter, label);
        let name = name_galley(painter, title, width);
        let line =
            line.map(|words| painter.layout(words.to_owned(), fonts::text(TILE_LINE), SOFT, width));
        let block = name.size().y + line.as_ref().map_or(0.0, |l| 3.0 + l.size().y);
        let top = face.center().y - block / 2.0;
        let left = ball.right() + 12.0;
        painter.galley(pos2(left, top), name, TEXT);
        if let Some(line) = line {
            let at = pos2(left, top + block - line.size().y);
            painter.galley(at, line, SOFT);
        }
        if let Some(word) = key_word {
            painter.text(
                pos2(face.right() - 12.0, face.center().y),
                Align2::RIGHT_CENTER,
                word,
                fonts::text(14.0),
                SOFT,
            );
        }
    })
}

/// A ball: a rounded square in the deep colour, with the picture in the bright one.
fn paint_ball(painter: &Painter, at: Rect, picture: &str, tint: Tint, size: f32) {
    painter.rect_filled(at, key::corners(size * 0.28), tint.deep);
    key::picture(painter, at.center(), picture, size * 0.55, tint.bright);
}

/// The widths of the sides of a switch in `room`: equal where every side's words
/// fit (`needs`), else each side has what its words need and an equal part of what
/// is left. Where even that is too much, the room is shared as the needs are.
fn shared_widths(room: f32, needs: &[f32]) -> Vec<f32> {
    let count = needs.len().max(1) as f32;
    let equal = room / count;
    if needs.iter().all(|need| *need <= equal) {
        return vec![equal; needs.len()];
    }
    let wanted: f32 = needs.iter().sum();
    let spare = (room - wanted) / count;
    needs
        .iter()
        .map(|need| {
            if spare >= 0.0 {
                need + spare
            } else {
                room * need / wanted
            }
        })
        .collect()
}

/// The row of tabs: each name takes the same part of the row; the chosen one is
/// raised. Returns the name clicked this frame.
pub fn tabs(ui: &mut Ui, at: Rect, id: Id, names: &[&str], chosen: usize) -> Option<usize> {
    switch(ui, at, id, names, chosen, false)
}

/// `tabs` of AI programs: the logo of each stands before its name, where it has one.
pub fn logo_tabs(ui: &mut Ui, at: Rect, id: Id, names: &[&str], chosen: usize) -> Option<usize> {
    switch(ui, at, id, names, chosen, true)
}

fn switch(
    ui: &mut Ui,
    at: Rect,
    id: Id,
    names: &[&str],
    chosen: usize,
    with_logos: bool,
) -> Option<usize> {
    let painter = ui.painter().clone();
    painter.rect_filled(at, key::corners(14.0), TRAY);
    // Three points at the ends, so the two words of a switch fit a side each with room.
    let inner = at.shrink2(vec2(3.0, 4.0));
    let gaps = 4.0 * names.len().saturating_sub(1) as f32;
    // The chosen side is in medium weight, the wider one: choosing moves nothing.
    let needs: Vec<f32> = names
        .iter()
        .map(|name| {
            let words = painter.layout_no_wrap((*name).to_owned(), fonts::medium(TAB_WORDS), TEXT);
            words.size().x + 2.0 * TAB_PADDING + if with_logos { TAB_LOGO } else { 0.0 }
        })
        .collect();
    let mut left = inner.left();
    let mut clicked = None;
    for (index, (name, width)) in names
        .iter()
        .zip(shared_widths(inner.width() - gaps, &needs))
        .enumerate()
    {
        let cell = Rect::from_min_size(pos2(left, inner.top()), vec2(width, inner.height()));
        left = cell.right() + 4.0;
        let cell_id = id.with(index);
        nav::register(ui.ctx(), cell_id, cell);
        let response = ui.interact(cell, cell_id, Sense::click());
        let on = index == chosen;
        if on {
            painter.rect_filled(cell.translate(vec2(0.0, 3.0)), key::corners(11.0), TAB_SIDE);
            painter.rect_filled(cell, key::corners(11.0), TAB_FACE);
            painter.line_segment(
                [
                    cell.left_top() + vec2(10.0, 1.0),
                    cell.right_top() + vec2(-10.0, 1.0),
                ],
                Stroke::new(1.0, TAB_EDGE),
            );
        }
        if response.has_focus() {
            key::outline(&painter, cell, 11.0);
        }
        let ink = if on { TEXT } else { SOFT };
        let font = if on {
            fonts::medium(TAB_WORDS)
        } else {
            fonts::text(TAB_WORDS)
        };
        let mut centre = cell.center();
        if with_logos {
            let words = painter.layout_no_wrap((*name).to_owned(), font.clone(), ink);
            let at = pos2(centre.x - (words.size().x + TAB_LOGO) / 2.0 + 9.0, centre.y);
            let square = Rect::from_center_size(at, vec2(18.0, 18.0));
            if logos::draw(&painter, square, name, false) {
                centre.x += TAB_LOGO / 2.0;
            }
        }
        painter.text(centre, Align2::CENTER_CENTER, *name, font, ink);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, on, name.to_string())
        });
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// The title of a page: 27px medium, wrapping before the X at the right of
/// `ask`. Returns its height, so the page below it starts under it.
pub fn title(ui: &mut Ui, ask: Rect, words: &str) -> f32 {
    let galley = ui.painter().layout(
        words.to_owned(),
        fonts::medium(TITLE_SIZE),
        TEXT,
        ask.width() - TITLE_SIDE,
    );
    let height = galley.size().y;
    ui.painter().galley(ask.left_top(), galley, TEXT);
    height
}

/// A small heading over a list: 15px, soft.
pub fn heading(painter: &Painter, at: egui::Pos2, words: &str) {
    painter.text(at, Align2::LEFT_TOP, words, fonts::medium(15.0), SOFT);
}

/// An ordinary button, with its words and an optional picture, in `at`. Returns
/// true when it is pressed.
pub fn button(ui: &mut Ui, at: Rect, id: Id, words: &str, picture: Option<&'static str>) -> bool {
    nav::register(ui.ctx(), id, at);
    let mut button = Button::new(id, words);
    button.picture = picture;
    button.width = Width::Fit;
    key::button(&mut place(ui, at), &button).acted
}

/// The search field of a page: a field with a glass at its left, and the field's frame and focus ring round the whole of it.
/// Returns true when the words have changed.
pub fn search(ui: &mut Ui, at: Rect, field: &mut overlay::Search, id: Id, hint: &str) -> bool {
    nav::register(ui.ctx(), id, at);
    let changed = field.field_leading(ui, at, id, hint, GLASS_LEAD);
    let painter = ui.painter();
    let glass = Rect::from_min_size(at.min + vec2(GLASS_LEFT, GLASS_TOP), vec2(GLASS, GLASS));
    loupe(painter, glass, SOFT);
    changed
}

/// The magnifying glass as an outline: a ring and its handle, one and a half
/// points wide, in the box `glass`.
fn loupe(painter: &Painter, glass: Rect, colour: Color32) {
    let stroke = Stroke::new(GLASS / 16.0, colour);
    let unit = GLASS / 256.0;
    let centre = glass.min + vec2(112.0 * unit, 112.0 * unit);
    let radius = 72.0 * unit;
    painter.circle_stroke(centre, radius, stroke);
    let edge = centre + vec2(radius, radius) * std::f32::consts::FRAC_1_SQRT_2;
    let end = glass.min + vec2(219.0 * unit, 219.0 * unit);
    painter.line_segment([edge, end], stroke);
}

/// A quiet line of text, 15px and soft, at `at`; returns its height.
pub fn quiet(painter: &Painter, at: egui::Pos2, words: &str, width: f32) -> f32 {
    let galley = painter.layout(words.to_owned(), fonts::text(15.0), SOFT, width);
    let height = galley.size().y;
    painter.galley(at, galley, SOFT);
    height
}

/// The note that a button for one program may not work in every program. It is
/// said wherever such a button is chosen or made.
pub const EXPERIMENTAL: &str = "Experimental. It may not work in all programs.";
/// The length of "Experimental.", the word that is medium and amber.
const EXPERIMENTAL_WORD: usize = "Experimental.".len();

/// The note as a galley `width` wide: "Experimental." in the medium font and the
/// amber, the rest in `size` and soft. The caller paints it where it stands.
pub fn experimental_galley(
    painter: &Painter,
    width: f32,
    size: f32,
) -> std::sync::Arc<egui::Galley> {
    let (word, rest) = EXPERIMENTAL.split_at(EXPERIMENTAL_WORD);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    job.append(
        word,
        0.0,
        egui::text::TextFormat {
            font_id: fonts::medium(size),
            color: tint_of(super::results::AMBER).bright,
            ..Default::default()
        },
    );
    job.append(
        rest,
        0.0,
        egui::text::TextFormat {
            font_id: fonts::text(size),
            color: SOFT,
            ..Default::default()
        },
    );
    painter.layout_job(job)
}

/// How many columns a list `width` wide has: `wide` where there is the room
/// for them (`min_width` each, with the gaps), then fewer, then one. A narrow
/// window shows fewer columns, so that no text is cut.
pub fn column_count(width: f32, wide: usize, min_width: f32, gap: f32) -> usize {
    (1..=wide)
        .rev()
        .find(|count| width >= *count as f32 * min_width + (*count as f32 - 1.0) * gap)
        .unwrap_or(1)
}

/// One line of `columns` cells, `height` high, with `gap` between them, across
/// the width of `ui`. Returns the cells' places, from the left.
pub fn row(ui: &mut Ui, columns: usize, height: f32, gap: f32) -> Vec<Rect> {
    let total = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
    let cell = (total - gap * (columns as f32 - 1.0)) / columns as f32;
    (0..columns)
        .map(|index| {
            Rect::from_min_size(
                pos2(area.left() + index as f32 * (cell + gap), area.top()),
                vec2(cell, height),
            )
        })
        .collect()
}

/// Shows `content` in a list that scrolls, in `list`. The list has `ROOM` more
/// on every side for what is drawn beyond its cells, and the content itself is
/// `list` wide.
pub fn scrolled(ui: &mut Ui, list: Rect, content: impl FnOnce(&mut Ui) -> Step) -> Step {
    let mut child = place(ui, list.expand(ROOM));
    let mut step = Step::Stay;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(ROOM);
            ui.horizontal(|ui| {
                ui.add_space(ROOM);
                ui.vertical(|ui| {
                    ui.set_width(list.width());
                    step = content(ui);
                });
            });
            ui.add_space(ROOM);
        });
    step
}

#[cfg(test)]
mod tests {
    use super::{column_count, shared_widths};

    #[test]
    fn the_sides_of_a_switch_are_equal_where_their_words_fit_and_else_share_by_need() {
        assert_eq!(shared_widths(300.0, &[100.0, 140.0]), [150.0, 150.0]);
        assert_eq!(shared_widths(300.0, &[100.0, 180.0]), [110.0, 190.0]);
        assert_eq!(shared_widths(300.0, &[150.0, 250.0]), [112.5, 187.5]);
    }

    #[test]
    fn the_cards_stand_two_to_a_line_where_each_keeps_its_room() {
        // Two cards of 260 with 14 between them: the list of the 1200 window.
        assert_eq!(column_count(620.0, 2, 260.0, 14.0), 2);
        assert_eq!(column_count(534.0, 2, 260.0, 14.0), 2);
    }

    #[test]
    fn a_narrow_list_stands_in_one_column_and_no_text_is_squeezed() {
        assert_eq!(column_count(420.0, 2, 260.0, 14.0), 1);
        assert_eq!(column_count(0.0, 2, 260.0, 14.0), 1);
    }

    #[test]
    fn the_programs_stand_three_to_a_line_when_the_room_is_there() {
        assert_eq!(column_count(620.0, 3, 180.0, 11.0), 3);
        assert_eq!(column_count(420.0, 3, 180.0, 11.0), 2);
        assert_eq!(column_count(100.0, 3, 180.0, 11.0), 1);
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    /// A name that needs more than two lines at a tile's width takes two lines and
    /// ends in "...", and a name that fits takes what it has.
    #[test]
    fn a_long_name_takes_two_lines_and_then_dots_and_a_short_one_is_whole() {
        let ctx = eframe::egui::Context::default();
        let mut fonts = eframe::egui::FontDefinitions::default();
        crate::look::fonts::add_to(&mut fonts);
        ctx.set_fonts(fonts);
        let long = "Open Sample program with a name that goes on and on and on and on and on";
        let mut rows = Vec::new();
        let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
            let painter = ui.painter().clone();
            let galley = name_galley(&painter, long, 230.0);
            let last = galley.rows.last().map(|row| row.text()).unwrap_or_default();
            rows.push(galley.rows.len());
            rows.push(usize::from(last.ends_with("...")));
            let short = name_galley(&painter, "Open Sample", 230.0);
            rows.push(short.rows.len());
            assert_eq!(
                short.rows.first().map(|row| row.text()),
                Some("Open Sample".into())
            );
        });
        output.textures_delta.clear();
        assert_eq!(rows, vec![2, 1, 1]);
    }
}
