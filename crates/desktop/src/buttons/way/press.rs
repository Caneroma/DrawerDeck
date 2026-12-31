//! "Press the keys now": the second page of "Press keys for me". Above the keys,
//! "Everywhere" or "Only in one program". It listens as soon as it is there: the keys show as caps while they are down, and the page
//! takes them when a key that is not a modifier is let go (`recorder`). Then
//! "Use these keys" has them, and a press on the keys listens again. With
//! nothing recorded, "Or pick one" has the six common shortcuts, which are made
//! at once. A plain Esc (back) and a plain Tab (between the stops) never reach
//! the recorder: the sheet takes them first. The keys for turning a wheel left
//! are pressed on the same page.

use eframe::egui::{self, Color32, Id, Rect, Sense, Ui, pos2, vec2};

use super::find::Lead;
use super::level;
use super::nav;
use super::parts::{self, Label, Pic, row, scrolled};
use super::reach;
use super::results::{self, BLUE};
use super::sentence;
use super::sheet::Step;
use super::{OneOf, Page, Then, Way};
use crate::buttons::choices::Choice;
use crate::buttons::edit_parts::place;
use crate::look::colors::{GREEN, KEYCAP_FACE, KEYCAP_SIDE, LAMP, SOFT, TEXT, TRAY};
use crate::look::key::{self, Button, Width};
use crate::look::{fonts, motion};
use crate::macros::keys_view::key_label;
use crate::macros::model::MacroForm;
use deck_host::programs::Program;

pub const TITLE: &str = "Press the keys now";
/// The two sides of the switch above the keys.
const WHERE: [&str; 2] = ["Everywhere", "Only in one program"];
const WHERE_HEIGHT: f32 = 44.0;
const WHERE_GAP: f32 = 12.0;
const CHANGE_WORDS: &str = "Change";
/// A wheel of keys: the title of each of its two pages, and the line both have.
pub const WHEEL_RIGHT_TITLE: &str = "Which keys when you turn it right?";
pub const WHEEL_LEFT_TITLE: &str = "And when you turn it left?";
pub const WHEEL_SUB: &str = "For example Ctrl and Plus to zoom in, Ctrl and Minus to zoom out.";
/// Shown when the keys for turning left are the keys for turning right.
pub const WHEEL_SAME: &str = "Turning both ways would press the same keys. Press other keys.";
const SUB: &str = "On your keyboard, all together, the way you always do.";
/// The name of a shortcut that is not one of the common six, until the person names it.
pub const MY_SHORTCUT: &str = "My shortcut";
/// The colour of what cannot be recorded: the failed words of the last page.
const REFUSED: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x66);
/// The recording box: 132px high, 18px corners, sunk.
const BOX_HEIGHT: f32 = 132.0;
const BOX_CORNER: f32 = 18.0;
const FOCUS_RING: f32 = 3.0;
const WAIT_SIZE: f32 = 17.0;
const WAIT_DOT: f32 = 12.0;
const WAIT_GAP: f32 = 12.0;
/// A key's cap: 62px high and at least as wide, with 14px corners and a 5px side.
const CAP_HEIGHT: f32 = 62.0;
const CAP_MIN: f32 = 62.0;
const CAP_CORNER: f32 = 14.0;
const CAP_SIDE: f32 = 5.0;
const CAP_GAP: f32 = 12.0;
const CAP_SIZE: f32 = 20.0;
const CAP_PAD: f32 = 16.0;
/// The line under the box, 15px, 12px under it.
const LINE_SIZE: f32 = 15.0;
const LINE_GAP: f32 = 12.0;
const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
/// From the sub-line to the box: 16px of margin, and the body's 4px pad.
const BODY_GAP: f32 = 20.0;
const HEADING_GAP: f32 = 20.0;
const HEADING_BELOW: f32 = 9.0;
const TILE_GAP: f32 = 11.0;
const TILE_COLUMNS: usize = 3;
const TILE_HEIGHT: f32 = 60.0;
/// "Use these keys": 44px high, with its picture and its words.
const USE_HEIGHT: f32 = 44.0;
const USE_WORDS: &str = "Use these keys";

/// The form of a button that presses `chord`, and the choice it makes. A chord
/// of the common list is named as the list names it; any other is "My shortcut",
/// which the person names on the last page. Pure.
pub fn keys_form(chord: &[String]) -> (Choice, Box<MacroForm>) {
    let words: Vec<&str> = chord.iter().map(String::as_str).collect();
    let name = results::COMMON_KEYS
        .iter()
        .find(|(_, keys)| keys.as_slice() == words.as_slice())
        .map_or(MY_SHORTCUT, |(name, _)| *name);
    match results::key_found(name, &words).lead {
        Lead::Form(form) => (Choice::Keys, form),
        Lead::Page(_) | Lead::Connections | Lead::Files => {
            unreachable!("a key result is a form, never a page")
        }
    }
}

/// Shows the page in `ask`, with "Use these keys" at the bottom right of `foot`.
/// Returns the step of a press: a button made from the keys, or from a common one.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, programs: &[Program]) -> Step {
    let painter = ui.painter().clone();
    let turning_left = match way.page() {
        Page::WheelLeft(right) => Some(right.clone()),
        _ => None,
    };
    // The keys of one program are pressed the way that program takes them.
    let (only, then) = match way.page() {
        Page::Keys { only, then } => (only.clone(), *then),
        _ => (None, None),
    };
    let wheel = then == Some(Then::Wheel);
    let title_words = match &turning_left {
        Some(_) => WHEEL_LEFT_TITLE,
        None if wheel => WHEEL_RIGHT_TITLE,
        None => TITLE,
    };
    let title = parts::title(ui, ask, title_words);
    let name = only
        .as_ref()
        .map(|only| sentence::named_program(&only.to, programs));
    let words = match &name {
        _ if wheel || turning_left.is_some() => WHEEL_SUB.to_owned(),
        Some(name) => format!("On your keyboard, the way you press them in {name}."),
        None => SUB.to_owned(),
    };
    let sub = painter.layout(words, fonts::text(SUB_SIZE), SOFT, ask.width());
    let sub_top = ask.top() + title + SUB_GAP;
    let sub_height = sub.size().y;
    painter.galley(pos2(ask.left(), sub_top), sub, SOFT);
    let mut top = sub_top + sub_height + BODY_GAP;
    // A wheel works everywhere. One program is offered where this PC can do it,
    // and always for a button that has one.
    let offered = only.is_some() || reach::now().keys;
    if offered && !wheel && turning_left.is_none() {
        let at = Rect::from_min_size(pos2(ask.left(), top), vec2(ask.width(), WHERE_HEIGHT));
        let chosen = usize::from(only.is_some());
        match parts::tabs(ui, at, Id::NULL.with("way-keys-where"), &WHERE, chosen) {
            Some(0) if chosen == 1 => way.keys_only(None),
            // The program is asked for; the side changes when one is chosen.
            Some(1) if chosen == 0 => return Step::Forward(Page::ProgramOf(OneOf::Keys)),
            _ => {}
        }
        top = at.bottom() + WHERE_GAP;
        let note = parts::experimental_galley(&painter, ask.width(), LINE_SIZE);
        let note_height = note.size().y;
        painter.galley(pos2(ask.left(), top), note, SOFT);
        top += note_height + WHERE_GAP;
        if let Some(name) = &name {
            let row = Rect::from_min_size(pos2(ask.left(), top), vec2(ask.width(), WHERE_HEIGHT));
            painter.text(
                row.left_center(),
                egui::Align2::LEFT_CENTER,
                name,
                fonts::medium(SUB_SIZE),
                TEXT,
            );
            let words =
                painter.layout_no_wrap(CHANGE_WORDS.to_owned(), fonts::medium(LINE_SIZE), TEXT);
            let width = 2.0 * 16.0 + words.size().x;
            let change = Rect::from_min_size(
                pos2(row.right() - width, row.top()),
                vec2(width, WHERE_HEIGHT),
            );
            let id = Id::NULL.with("way-keys-where-change");
            if parts::button(ui, change, id, CHANGE_WORDS, None) {
                return Step::Forward(Page::ProgramOf(OneOf::Keys));
            }
            top = row.bottom() + WHERE_GAP;
        }
    }
    let body = Rect::from_min_max(
        pos2(ask.left(), top),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let box_id = box_id();
    let use_id = Id::NULL.with("way-keys-use");
    // The focus is asked for once the box is registered this frame: asked before, it is dropped.
    let take_focus = std::mem::take(&mut way.focus_keys);
    let mut step = Step::Stay;
    scrolled(ui, body, |ui| {
        let (area, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), BOX_HEIGHT), Sense::hover());
        let response = ui.interact(area, box_id, Sense::click());
        nav::register(ui.ctx(), box_id, area);
        if take_focus {
            ui.ctx().memory_mut(|memory| memory.request_focus(box_id));
        }
        if response.clicked() {
            way.keys.listen();
            ui.ctx().memory_mut(|memory| memory.request_focus(box_id));
        }
        let focused = ui.ctx().memory(|memory| memory.has_focus(box_id));
        if focused {
            let (events, held) = ui
                .ctx()
                .input(|input| (input.events.clone(), input.modifiers));
            if way.keys.frame(&events, held).is_some() {
                nav::set_pending(ui.ctx(), use_id);
            }
            ui.ctx().request_repaint();
        }
        paint_box(ui, area, way, focused);
        // The keys for turning left must not be the keys for turning right.
        let same_as_right = turning_left
            .as_ref()
            .is_some_and(|right| way.keys.recorded() && way.keys.keys() == right.as_slice());
        let line = if same_as_right {
            Some((WHEEL_SAME, REFUSED))
        } else if way.keys.recorded() {
            match way.keys.refused() {
                Some(words) => Some((words, REFUSED)),
                None => Some(("Not right? Click the keys and press again.", SOFT)),
            }
        } else {
            way.keys.refused().map(|words| (words, REFUSED))
        };
        if let Some((words, colour)) = line {
            ui.add_space(LINE_GAP);
            hint(ui, words, colour);
        }
        // A program's keys and a wheel's keys have no common shortcuts to pick from.
        if !way.keys.recorded() && turning_left.is_none() && !wheel && only.is_none() {
            ui.add_space(HEADING_GAP);
            let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
            parts::heading(ui.painter(), at.left_top(), "Or pick one");
            ui.add_space(HEADING_BELOW);
            step = common(ui, then);
        }
        Step::Stay
    });
    let same_as_right = turning_left
        .as_ref()
        .is_some_and(|right| way.keys.keys() == right.as_slice());
    if way.keys.recorded() && !same_as_right {
        let words =
            ui.painter()
                .layout_no_wrap(USE_WORDS.to_owned(), fonts::medium(LINE_SIZE), TEXT);
        let use_at = use_rect(foot, words.size().x);
        nav::register(ui.ctx(), use_id, use_at);
        let button = Button {
            picture: Some("check"),
            lit: true,
            tint: GREEN,
            width: Width::Exact(use_at.width(), USE_HEIGHT),
            ..Button::new(use_id, USE_WORDS)
        };
        if key::button(&mut place(ui, use_at), &button).acted && step == Step::Stay {
            step = if let Some(right) = turning_left {
                Step::Take(
                    Choice::Level,
                    Box::new(level::wheel_of_keys_form(right, way.keys.keys().to_vec())),
                )
            } else if wheel {
                Step::Forward(Page::WheelLeft(way.keys.keys().to_vec()))
            } else {
                let (choice, mut form) = keys_form(way.keys.keys());
                form.to = only.map(|only| only.to);
                if then == Some(Then::OnOff) {
                    crate::buttons::switch_form::know(&mut form, None);
                }
                Step::Take(choice, form)
            };
        }
    }
    step
}

/// The id of the recording box: the stop the keyboard is on while it records.
pub fn box_id() -> Id {
    Id::NULL.with("way-keys-box")
}

/// A line under the box, in the page's own width.
fn hint(ui: &mut Ui, words: &str, colour: Color32) {
    let galley = ui.painter().layout(
        words.to_owned(),
        fonts::text(LINE_SIZE),
        colour,
        ui.available_width(),
    );
    let (at, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(at.left_top(), galley, colour);
}

/// The recording box: the keys as caps, or the words of a box that waits for them.
/// The focus ring is drawn while the box has the keyboard.
fn paint_box(ui: &mut Ui, area: Rect, way: &Way, focused: bool) {
    let painter = ui.painter().clone();
    let corner = egui::CornerRadius::same(BOX_CORNER as u8);
    painter.rect_filled(area, corner, TRAY);
    if focused {
        painter.rect_stroke(
            area.expand(FOCUS_RING),
            egui::CornerRadius::same(BOX_CORNER as u8 + FOCUS_RING as u8),
            egui::Stroke::new(FOCUS_RING, parts::ENTER_RING),
            egui::StrokeKind::Outside,
        );
    }
    let keys = way.keys.keys();
    if keys.is_empty() {
        let galley = painter.layout_no_wrap(
            "Waiting for your keys ...".to_owned(),
            fonts::text(WAIT_SIZE),
            SOFT,
        );
        let dot = if way.keys.is_listening() {
            WAIT_DOT + WAIT_GAP
        } else {
            0.0
        };
        let left = area.center().x - (dot + galley.size().x) / 2.0;
        if way.keys.is_listening() {
            // The dot blinks while it waits, and stays lit with reduced motion.
            let reduced = motion::reduced();
            let alpha = blink_opacity(ui.input(|input| input.time), reduced);
            if !reduced {
                ui.ctx().request_repaint_after(BLINK_FRAME);
            }
            painter.circle_filled(
                pos2(left + WAIT_DOT / 2.0, area.center().y),
                WAIT_DOT / 2.0,
                LAMP.gamma_multiply(alpha),
            );
        }
        let top = area.center().y - galley.size().y / 2.0;
        painter.galley(pos2(left + dot, top), galley, SOFT);
        return;
    }
    let caps: Vec<(String, f32)> = keys
        .iter()
        .map(|name| {
            let label = key_label(name);
            let words = painter.layout_no_wrap(label.clone(), fonts::medium(CAP_SIZE), TEXT);
            (label, (words.size().x + 2.0 * CAP_PAD).max(CAP_MIN))
        })
        .collect();
    let gaps = CAP_GAP * caps.len().saturating_sub(1) as f32;
    let total: f32 = caps.iter().map(|(_, width)| width).sum::<f32>() + gaps;
    let mut left = area.center().x - total / 2.0;
    let top = area.center().y - CAP_HEIGHT / 2.0;
    for (label, width) in caps {
        let face = Rect::from_min_size(pos2(left, top), vec2(width, CAP_HEIGHT));
        painter.rect_filled(
            face.translate(vec2(0.0, CAP_SIDE)),
            key::corners(CAP_CORNER),
            KEYCAP_SIDE,
        );
        painter.rect_filled(face, key::corners(CAP_CORNER), KEYCAP_FACE);
        painter.text(
            face.center(),
            egui::Align2::CENTER_CENTER,
            label,
            fonts::medium(CAP_SIZE),
            TEXT,
        );
        left += width + CAP_GAP;
    }
}

/// "Or pick one": the six common shortcuts in tiles, three to a line. A press
/// makes its button at once.
fn common(ui: &mut Ui, then: Option<Then>) -> Step {
    let painter = ui.painter().clone();
    let width =
        (ui.available_width() - TILE_GAP * (TILE_COLUMNS as f32 - 1.0)) / TILE_COLUMNS as f32;
    let mut step = Step::Stay;
    for line in results::COMMON_KEYS.chunks(TILE_COLUMNS) {
        let words: Vec<String> = line.iter().map(|(_, keys)| shortcut_words(keys)).collect();
        let height = line
            .iter()
            .zip(&words)
            .map(|((name, _), words)| {
                parts::tile_height(
                    &painter,
                    &Label {
                        title: name,
                        line: Some(words),
                        key: None,
                    },
                    width,
                )
            })
            .fold(TILE_HEIGHT, f32::max);
        let cells = row(ui, TILE_COLUMNS, height, TILE_GAP);
        for (((name, keys), line_words), cell) in line.iter().zip(&words).zip(cells) {
            let label = Label {
                title: name,
                line: Some(line_words),
                key: None,
            };
            let id = Id::NULL.with(("way-common", *name));
            if parts::tile(ui, cell, id, &label, Pic::Symbol("keyboard"), BLUE, None) {
                let chord: Vec<String> = keys.iter().map(|key| key.to_string()).collect();
                let (choice, mut form) = keys_form(&chord);
                if then == Some(Then::OnOff) {
                    crate::buttons::switch_form::know(&mut form, None);
                }
                step = Step::Take(choice, form);
            }
        }
        ui.add_space(TILE_GAP);
    }
    step
}

/// A shortcut's keys as the tile shows them: "Ctrl + C".
fn shortcut_words(keys: &[&str]) -> String {
    keys.iter()
        .map(|key| key_label(key))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The place of "Use these keys": at the right of the foot, as wide as its words
/// with the padding of a button with a picture.
fn use_rect(foot: Rect, words_width: f32) -> Rect {
    let width = 2.0 * 16.0 + 20.0 + 8.0 + words_width;
    Rect::from_min_size(
        pos2(foot.right() - width, foot.top()),
        vec2(width, USE_HEIGHT),
    )
}

/// The waiting dot blinks over this many seconds: the lamp is at a quarter at the middle of each blink.
pub const BLINK_SECS: f64 = 1.1;
/// How often the blink is drawn again: about 20 frames a second.
pub const BLINK_FRAME: std::time::Duration = std::time::Duration::from_millis(50);
const BLINK_LOW: f32 = 0.25;

/// The opacity of the waiting dot at `secs` on the window's clock: full at the
/// start and the end of each blink, a quarter at its middle. With reduced motion
/// it stays full. Pure.
pub fn blink_opacity(secs: f64, reduced: bool) -> f32 {
    if reduced {
        return 1.0;
    }
    let phase = (secs.rem_euclid(BLINK_SECS)) / BLINK_SECS;
    let wave = 0.5 + 0.5 * (phase * std::f64::consts::TAU).cos();
    BLINK_LOW + (1.0 - BLINK_LOW) * wave as f32
}

#[cfg(test)]
#[path = "press_tests.rs"]
mod tests;
