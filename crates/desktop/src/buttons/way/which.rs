//! "Which ones": the outputs of a button of one of a few, on the last page and in the
//! column, one line of about 48 points for each. The picture, the name with the output's
//! long name small under it (or "Not connected now." while it is not there), a pencil key
//! while the output is on, and the switch. The pencil turns the name into the app's own
//! field, with the name selected: Enter or leaving the field stores what was typed, Escape
//! keeps the old name, and a refused name says why under the row and stays in the field.
//! The rules are `few_pick`'s; this file draws them.

use eframe::egui::{self, Id, Key, Rect, Sense, Ui, pos2, vec2};

use super::few_pick::{self, Ended, NameEdit, Row};
use super::nav;
use super::options;
use super::reach;
use crate::buttons::edit_parts::place;
use crate::look::colors::{SOFT, TEXT};
use crate::look::field;
use crate::look::key::{self, Button, Width};
use crate::look::switch::{Ground, switch_on};
use crate::macros::model::MacroForm;

const PICTURE_SIZE: f32 = 28.0;
const PICTURE_GAP: f32 = 10.0;
/// The gap between the name and the pencil, and between the pencil and the switch.
const NAME_GAP: f32 = 12.0;
const PENCIL_GAP: f32 = 12.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 8.0;
const HEADING_GAP: f32 = 9.0;
const NOT_CONNECTED: &str = "Not connected now.";
const SWITCH_WIDTH: f32 = 70.0;
const SWITCH_HEIGHT: f32 = 46.0;
/// The pencil key: 36 points square, a hand's room from the next one.
const PENCIL_SIDE: f32 = 36.0;
/// The height of a name's two lines (15 and 12 points), centred in the line.
const NAME_BLOCK: f32 = 36.0;

/// What a frame of the section changed: a switch or a name stored at once (`now`), or a
/// name stored from its field (`typed`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub now: bool,
    pub typed: bool,
}

/// Draws the section under `above` in `form`, for the outputs the PC lists now. `owner`
/// is the button the section is for, and `edit` the name being changed in its field.
pub fn show(
    ui: &mut Ui,
    form: &mut MacroForm,
    above: f32,
    salt: &'static str,
    owner: &str,
    edit: &mut Option<NameEdit>,
) -> Changed {
    let listing = reach::outputs().unwrap_or_default();
    let mut changed = Changed::default();
    let Some(few) = form.few.as_mut() else {
        return changed;
    };
    ui.add_space(above);
    options::wish_frame(ui, |ui| {
        ui.set_width(ui.available_width());
        options::wish_words(
            ui,
            "Which ones",
            "Found on this PC. Turn off what you do not need.",
        );
        ui.add_space(HEADING_GAP);
        let rows = few_pick::rows(&listing, &few.outputs);
        if rows.is_empty() {
            ui.label(
                egui::RichText::new("The PC lists no outputs now.")
                    .font(crate::look::fonts::text(14.0))
                    .color(SOFT),
            );
        }
        for row in rows {
            let note = one(
                ui,
                &row,
                salt,
                owner,
                &mut few.outputs,
                &listing,
                edit,
                &mut changed,
            );
            if let Some(words) = note {
                ui.label(
                    egui::RichText::new(words)
                        .font(crate::look::fonts::text(14.0))
                        .color(SOFT),
                );
            }
            ui.add_space(ROW_GAP);
        }
    });
    changed
}

/// The places of one output's line, as x positions from the line's left edge: the name
/// uses what is left, the pencil stands `PENCIL_GAP` left of the switch, in the same column
/// on every line, and the switch is at the right end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub name: (f32, f32),
    pub pencil: (f32, f32),
    pub switch: (f32, f32),
}

pub fn places(width: f32) -> Places {
    let switch = (width - SWITCH_WIDTH, width);
    let pencil_right = switch.0 - PENCIL_GAP;
    let pencil = (pencil_right - PENCIL_SIDE, pencil_right);
    let name = (
        PICTURE_SIZE + PICTURE_GAP,
        (pencil.0 - NAME_GAP).max(PICTURE_SIZE + PICTURE_GAP),
    );
    Places {
        name,
        pencil,
        switch,
    }
}

/// One output's line. Returns what a refused change says, if one was refused.
#[allow(clippy::too_many_arguments)]
fn one(
    ui: &mut Ui,
    row: &Row,
    salt: &'static str,
    owner: &str,
    outputs: &mut Vec<deck_host::macros::few::FewOutput>,
    listing: &[deck_host::levels::few::Offered],
    edit: &mut Option<NameEdit>,
    changed: &mut Changed,
) -> Option<String> {
    let id = Id::NULL.with((salt, "way-which", row.name.as_str(), row.port.clone()));
    let editing = edit
        .as_ref()
        .is_some_and(|e| e.name == row.name && e.port == row.port);
    let mut note: Option<String> = None;
    let width = ui.available_width();
    let (line, _) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::hover());
    let at = places(width);
    let span = |(from, to): (f32, f32)| {
        Rect::from_min_max(
            pos2(line.left() + from, line.top()),
            pos2(line.left() + to, line.bottom()),
        )
    };
    picture(
        ui.painter(),
        pos2(line.left() + PICTURE_SIZE / 2.0, line.center().y),
        &row.icon,
        row.there,
    );
    // The name uses what the picture, the pencil and the switch leave: its words, or the app's
    // own field while it is changed, which stands where the name stood.
    let name_rect = span(at.name);
    if editing {
        if let Some(e) = edit.as_mut() {
            let field_id = id.with("name");
            let focus = std::mem::take(&mut e.focus);
            let mut child = place(ui, name_rect);
            let response = field::field(
                &mut child,
                field_id,
                &mut e.text,
                &row.label,
                "Name",
                name_rect.width(),
            );
            nav::register(ui.ctx(), response.id, response.rect);
            if focus {
                response.request_focus();
                select_all(ui.ctx(), field_id, e.text.chars().count());
            }
            if response.changed() {
                e.typed = true;
            }
            // The text edit gives up the focus on Escape itself: that frame is the cancel.
            let escape = (response.has_focus() || response.lost_focus())
                && ui.input(|i| i.key_pressed(Key::Escape));
            if escape {
                ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
                *edit = None;
            } else if response.lost_focus() {
                let ended = edit.as_mut().map(|e| few_pick::commit(e, owner, outputs));
                match ended {
                    Some(Ended::Stored) => changed.typed = true,
                    Some(Ended::Refused) => {
                        // A refused name stays in the field: the field takes the keys again.
                        if let Some(e) = edit.as_mut() {
                            e.focus = true;
                        }
                    }
                    Some(Ended::Unchanged) | None => *edit = None,
                }
            }
        }
    } else {
        let block = Rect::from_min_size(
            pos2(name_rect.left(), line.center().y - NAME_BLOCK / 2.0),
            vec2(name_rect.width(), NAME_BLOCK),
        );
        let mut child = place(ui, block);
        let line_two = if row.there {
            row.long.as_str()
        } else {
            NOT_CONNECTED
        };
        child.add(
            egui::Label::new(
                egui::RichText::new(&row.label)
                    .font(crate::look::fonts::medium(15.0))
                    .color(TEXT),
            )
            .truncate(),
        );
        child.add(
            egui::Label::new(
                egui::RichText::new(line_two)
                    .font(crate::look::fonts::text(12.0))
                    .color(SOFT),
            )
            .truncate(),
        );
    }
    // The pencil is in the same column on every line, while the output is on.
    let pencil = Id::NULL.with((
        salt,
        "way-which-pencil",
        row.name.as_str(),
        row.port.clone(),
    ));
    let pencil_centre = pos2(
        line.left() + (at.pencil.0 + at.pencil.1) / 2.0,
        line.center().y,
    );
    let pencil_rect = Rect::from_center_size(pencil_centre, vec2(PENCIL_SIDE, PENCIL_SIDE));
    if row.on && !editing {
        let said = format!("Change the name of {}", row.label);
        // A picture only: the name is what a screen reader says.
        let button = Button {
            picture: Some("pencil-simple"),
            width: Width::Exact(PENCIL_SIDE, PENCIL_SIDE),
            words: None,
            ..Button::new(pencil, &said)
        };
        nav::register(ui.ctx(), pencil, pencil_rect);
        let mut child = place(ui, pencil_rect);
        if key::button(&mut child, &button).acted
            && let Some(output) = outputs
                .iter()
                .find(|out| out.name == row.name && out.port == row.port)
        {
            let mut begun = NameEdit::begin(owner, output);
            begun.focus = true;
            *edit = Some(begun);
        }
    }
    // A refused name says why, under its line, for as long as the field holds it.
    if let Some(words) = edit.as_ref().filter(|_| editing).and_then(|e| e.refused) {
        note = Some(words.to_string());
    }
    let switch_rect = span(at.switch);
    let switch_rect = Rect::from_center_size(
        pos2(switch_rect.center().x, line.center().y),
        vec2(SWITCH_WIDTH, SWITCH_HEIGHT),
    );
    let switch = id.with("switch");
    let mut on = row.on;
    let mut child = place(ui, switch_rect);
    let drawn = child.scope(|ui| switch_on(ui, switch, &row.label, &mut on, true, Ground::Row));
    nav::register(ui.ctx(), switch, drawn.response.rect);
    if drawn.inner {
        match few_pick::switch(outputs, listing, &row.name, row.port.as_deref(), on) {
            Ok(()) => {
                changed.now = true;
                if !on {
                    *edit = None;
                }
            }
            Err(words) => note = Some(words.to_string()),
        }
    }
    note
}

/// Selects the whole name in its field, so that the first letter typed replaces it.
fn select_all(ctx: &egui::Context, id: Id, chars: usize) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(chars),
            )));
        state.store(ctx, id);
    }
}

/// The output's picture, dimmed while it is not connected, centred at `centre`.
fn picture(painter: &eframe::egui::Painter, centre: eframe::egui::Pos2, icon: &str, there: bool) {
    let colour = if there { TEXT } else { SOFT };
    key::picture(
        painter,
        centre,
        icon.trim_start_matches(':'),
        PICTURE_SIZE * 0.7,
        colour,
    );
}

#[cfg(test)]
mod line_tests {
    use super::*;

    /// On every width the pencil is in the same column, 12 points left of the switch, 36 points
    /// square; the name ends a gap before it and the whole line fits.
    #[test]
    fn the_pencil_stands_in_one_column_beside_the_switch_on_every_width() {
        for width in [200.0_f32, 320.0, 480.0, 640.0] {
            let at = places(width);
            assert_eq!(at.switch.1, width, "the switch is at the right end");
            assert!((at.pencil.1 - (at.switch.0 - PENCIL_GAP)).abs() < 1e-3);
            assert!(
                (at.pencil.1 - at.pencil.0 - PENCIL_SIDE).abs() < 1e-3,
                "36 points wide"
            );
            assert!(
                at.name.1 <= at.pencil.0 - NAME_GAP + 1e-3,
                "the name ends a gap before the pencil"
            );
            assert!(at.name.0 < at.name.1, "the name has room");
            assert!(at.pencil.0 >= at.name.1, "no overlap");
            assert_eq!(
                at.switch.0 - at.pencil.0,
                PENCIL_GAP + PENCIL_SIDE,
                "the same column on every line"
            );
        }
    }
}
