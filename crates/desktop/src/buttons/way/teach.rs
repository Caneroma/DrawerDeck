//! The watch of "Show on and off", as a page of the sheet: "Turn it on now",
//! "Now turn it off again", "Found it", "Which one is it?" and "DrawerDeck
//! cannot see it". The words of each card are `watch`'s, the times and the
//! programs that changed are `show_once`'s. A card's answer says how the button
//! knows it (`Step::Know`), or starts the watch again, or ends it as nothing
//! was seen.

use eframe::egui::{self, Color32, Id, Rect, Sense, Ui, pos2, vec2};

use deck_host::programs::look::Seen;

use super::nav;
use super::parts::{self, Label, Pic, ROOM, column_count, row, scrolled};
use super::press::blink_opacity;
use super::results::BLUE;
use super::sheet::Step;
use super::watch::{self, Button};
use super::{Backed, Way};
use crate::buttons::edit_parts::place;
use crate::buttons::programs::Programs;
use crate::buttons::show_once::Stage;
use crate::look::colors::{AMBER, GREEN, SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::{self, Button as KeyButton, Width};
use crate::look::motion;

/// The box of the watch: 132px high, 18px corners, sunk.
const BOX_HEIGHT: f32 = 132.0;
const BOX_CORNER: f32 = 18.0;
const BOX_WORDS: f32 = 17.0;
const DOT: f32 = 12.0;
const DOT_GAP: f32 = 12.0;
const TICK: f32 = 26.0;
/// The time left: a sunk bar under the box, 10px high.
const BAR_HEIGHT: f32 = 10.0;
const BAR_GAP: f32 = 12.0;
const BAR_CORNER: f32 = 5.0;
const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
/// From the sub-line to the box: 16px of margin, its 4px pad and the 8px
/// above its recording box, and the two lines of the sub-line, which are taller than here (measured: 4px short with 28px).
const BODY_GAP: f32 = 32.0;
const TILE_HEIGHT: f32 = 60.0;
const TILE_GAP: f32 = 11.0;
const TILE_MIN: f32 = 260.0;
const TILE_COLUMNS: usize = 2;
/// A button of the foot: 44px high, 12px apart.
const FOOT_HEIGHT: f32 = 44.0;
const FOOT_GAP: f32 = 12.0;
/// "Skip this" is a link: blue words, 15px medium, with 4px room at each side.
const LINK_SIZE: f32 = 15.0;
const LINK_SIDE: f32 = 4.0;
const LINK_BLUE: Color32 = Color32::from_rgb(0x9C, 0xC1, 0xFF);
/// The sub-line wraps at 520px.
const SUB_MAX: f32 = 520.0;

/// What a press on the page was.
enum Pressed {
    Button(Button),
    Tile(usize),
}

/// Shows the watch's card in `ask`, its buttons at the bottom right of `foot`.
/// Returns the step of an answer: a switch made, or Stay for a card that goes on.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, programs: &mut Programs) -> Step {
    let now = ui.input(|input| input.time);
    let Some((stage, fraction)) = way
        .teach
        .as_ref()
        .map(|teach| (teach.stage().clone(), teach.session.fraction(now)))
    else {
        return Step::Stay;
    };
    let title = parts::title(ui, ask, watch::heading(&stage));
    let painter = ui.painter().clone();
    let sub = painter.layout(
        watch::sub(&stage),
        fonts::text(SUB_SIZE),
        SOFT,
        ask.width().min(SUB_MAX),
    );
    let sub_top = ask.top() + title + SUB_GAP;
    let sub_height = sub.size().y;
    painter.galley(pos2(ask.left(), sub_top), sub, SOFT);
    let body = Rect::from_min_max(
        pos2(ask.left(), sub_top + sub_height + BODY_GAP),
        pos2(ask.right(), foot.top() - 8.0 - ROOM),
    );
    let found: Vec<Seen> = match &stage {
        Stage::Several(found) => found.clone(),
        _ => Vec::new(),
    };
    let mut pressed = None;
    scrolled(ui, body, |ui| {
        match &stage {
            Stage::Several(_) => {
                if let Some(index) = tiles(ui, &found, programs) {
                    pressed = Some(Pressed::Tile(index));
                }
            }
            _ => {
                watch_box(ui, &stage, now);
                if !matches!(stage, Stage::Found(_) | Stage::Unseen) {
                    ui.add_space(BAR_GAP);
                    bar(ui, fraction);
                }
            }
        }
        Step::Stay
    });
    let buttons = watch::buttons(&stage);
    let mut rects = Vec::new();
    let mut right = foot.right();
    for button in buttons.iter().rev() {
        let width = button_width(ui, *button);
        rects.push(Rect::from_min_size(
            pos2(right - width, foot.top()),
            vec2(width, FOOT_HEIGHT),
        ));
        right -= width + FOOT_GAP;
    }
    rects.reverse();
    for (button, at) in buttons.iter().zip(rects) {
        if foot_button(ui, at, *button) && pressed.is_none() {
            pressed = Some(Pressed::Button(*button));
        }
    }
    answer(pressed, &stage, now, way)
}

/// What the answer says: how the button knows it, or the watch that starts
/// again, or the end of the watch as nothing was seen.
fn answer(pressed: Option<Pressed>, stage: &Stage, now: f64, way: &mut Way) -> Step {
    match pressed {
        None => Step::Stay,
        Some(Pressed::Tile(index)) => match stage {
            Stage::Several(found) => Step::Know(found.get(index).cloned()),
            _ => Step::Stay,
        },
        Some(Pressed::Button(button)) => match button {
            Button::Good => match stage {
                Stage::Found(seen) => Step::Know(Some(seen.clone())),
                _ => Step::Know(None),
            },
            // A button that shows on and off already is left as it was.
            Button::Skip
                if way
                    .made
                    .as_ref()
                    .is_some_and(|made| made.form.switch.is_some()) =>
            {
                match way.back() {
                    Backed::Moved => Step::Stay,
                    Backed::Closes => Step::Closed,
                }
            }
            Button::Skip | Button::Fine => Step::Know(None),
            Button::TryAgain => {
                if let Some(teach) = way.teach.as_mut() {
                    teach.session.restart(now);
                }
                Step::Stay
            }
            Button::NoneOfThese => {
                if let Some(teach) = way.teach.as_mut() {
                    teach.session.give_up(now);
                }
                Step::Stay
            }
        },
    }
}

/// The box of a card that watches or has found: a blinking dot and what it
/// waits for, or a tick and "It works from now on.". Nothing for the card that
/// saw nothing.
fn watch_box(ui: &mut Ui, stage: &Stage, now: f64) {
    if matches!(stage, Stage::Several(_) | Stage::Unseen) {
        return;
    }
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), BOX_HEIGHT), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(area, key::corners(BOX_CORNER), TRAY);
    let centre = area.center();
    if let Stage::Found(_) = stage {
        let words = "It works from now on.";
        let galley = painter.layout_no_wrap(words.to_owned(), fonts::text(BOX_WORDS), SOFT);
        let width = TICK + DOT_GAP + galley.size().x;
        let left = centre.x - width / 2.0;
        key::picture(
            &painter,
            pos2(left + TICK / 2.0, centre.y),
            "check",
            TICK,
            GREEN.bright,
        );
        painter.galley(
            pos2(left + TICK + DOT_GAP, centre.y - galley.size().y / 2.0),
            galley,
            SOFT,
        );
        return;
    }
    let words = match stage {
        Stage::TurnOff => "I saw it turn on. Waiting for off ...",
        _ => "Watching ...",
    };
    let galley = painter.layout_no_wrap(words.to_owned(), fonts::text(BOX_WORDS), SOFT);
    let width = DOT + DOT_GAP + galley.size().x;
    let left = centre.x - width / 2.0;
    let reduced = motion::reduced();
    let alpha = blink_opacity(now, reduced);
    if !reduced {
        ui.ctx().request_repaint_after(super::press::BLINK_FRAME);
    }
    painter.circle_filled(
        pos2(left + DOT / 2.0, centre.y),
        DOT / 2.0,
        crate::look::colors::LAMP.gamma_multiply(alpha),
    );
    painter.galley(
        pos2(left + DOT + DOT_GAP, centre.y - galley.size().y / 2.0),
        galley,
        SOFT,
    );
}

/// The time left of the watch: a sunk bar that fills up over the minute.
fn bar(ui: &mut Ui, fraction: f32) {
    let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), BAR_HEIGHT), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(at, key::corners(BAR_CORNER), TRAY);
    let filled = Rect::from_min_size(at.min, vec2(at.width() * fraction, BAR_HEIGHT));
    painter.rect_filled(filled, key::corners(BAR_CORNER), AMBER.bright);
}

/// The programs that changed at once, two in a row. Returns the one pressed.
fn tiles(ui: &mut Ui, found: &[Seen], programs: &mut Programs) -> Option<usize> {
    let columns = column_count(ui.available_width(), TILE_COLUMNS, TILE_MIN, TILE_GAP);
    let mut picked = None;
    for (line_index, line) in found.chunks(columns).enumerate() {
        let cells = row(ui, columns, TILE_HEIGHT, TILE_GAP);
        for (column, (cell, seen)) in cells.into_iter().zip(line).enumerate() {
            let index = line_index * columns + column;
            let path = seen
                .program
                .and_then(|at| programs.list().get(at))
                .and_then(|program| program.icon.clone());
            let icon = match (path, ui.is_rect_visible(cell)) {
                (Some(path), true) => programs.icon(ui.ctx(), &path).cloned(),
                _ => None,
            };
            let label = Label {
                title: &seen.shown,
                line: None,
                key: None,
            };
            let pic = Pic::Program {
                name: seen.shown.clone(),
                icon,
            };
            let id = Id::NULL.with(("way-watch-tile", index));
            if parts::tile(ui, cell, id, &label, pic, BLUE, None) && picked.is_none() {
                picked = Some(index);
            }
        }
        ui.add_space(TILE_GAP);
    }
    picked
}

/// The width of a button of the foot: its words with the padding of a button,
/// and a picture's room for "Good".
fn button_width(ui: &Ui, button: Button) -> f32 {
    let words = ui
        .painter()
        .layout_no_wrap(watch::label(button).to_owned(), fonts::medium(15.0), TEXT)
        .size()
        .x;
    match button {
        Button::Good => 2.0 * 16.0 + 20.0 + 8.0 + words,
        _ => 2.0 * 16.0 + words,
    }
}

/// One button of the foot. "Good" is the lit green one with a tick, "Skip this"
/// a link, the others plain. Returns true when it is pressed.
fn foot_button(ui: &mut Ui, at: Rect, button: Button) -> bool {
    let words = watch::label(button);
    let id = Id::NULL.with(("way-watch", words));
    nav::register(ui.ctx(), id, at);
    match button {
        Button::Skip => link(ui, at, id, words),
        Button::Good => {
            let face = KeyButton {
                picture: Some("check"),
                lit: true,
                tint: GREEN,
                width: Width::Exact(at.width(), FOOT_HEIGHT),
                ..KeyButton::new(id, words)
            };
            key::button(&mut place(ui, at), &face).acted
        }
        _ => parts::button(ui, at, id, words, None),
    }
}

/// The link "Skip this": its words in blue, with a white ring when the keyboard is on it.
fn link(ui: &mut Ui, at: Rect, id: Id, words: &str) -> bool {
    let response = ui.interact(at, id, Sense::click());
    let galley = ui
        .painter()
        .layout_no_wrap(words.to_owned(), fonts::medium(LINK_SIZE), LINK_BLUE);
    let text = Rect::from_center_size(at.center(), galley.size());
    if response.has_focus() && key::keyboard_in_use(ui) {
        key::outline(ui.painter(), text.expand2(vec2(LINK_SIDE, 6.0)), 6.0);
    }
    ui.painter().galley(text.left_top(), galley, LINK_BLUE);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    response.clicked()
}
