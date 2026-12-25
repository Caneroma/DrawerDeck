//! The control of one of a few on the last page of the way: the made button's outputs,
//! drawn as the deck draws them. A press on an output (or Left and Right, with the
//! keyboard) chooses it at once: the PC's default output changes, so the choice is
//! real and nothing is stored here. An output that is not connected cannot be chosen,
//! and the PC's words ("On", "Off", "Not connected", "Not here") are read back from
//! the reading of the control, as the deck reads them.

use deck_host::macros::few::FewSpec;
use eframe::egui::{Id, Rect, Role, Sense, Ui, WidgetInfo};

use super::Made;
use super::change::Change;
use super::hero_control::PREVIEW;
use super::nav;
use crate::buttons::controls::{self, Send};
use crate::buttons::deck::tint_of;
use crate::buttons::deck_controls::keys_pressed;
use crate::buttons::levels::{Levels, Target};
use crate::look::control;
use crate::look::one_of;
use crate::macros::picture::picture_for;

/// The control of `made` as the way reads and chooses it: the stored button's id when
/// the way changes a stored one with the same outputs, else the control being made.
pub fn control_of(made: &Made, change: Option<&Change>) -> Option<(String, FewSpec)> {
    let spec = made.form.few.clone()?;
    let stored = change
        .filter(|change| !change.form.id.is_empty() && change.form.few.as_ref() == Some(&spec))
        .map(|change| change.form.id.clone());
    Some((stored.unwrap_or_else(|| PREVIEW.to_string()), spec))
}

/// The control of `made` that the way registers as a button not stored yet.
pub fn preview_of(made: &Made, change: Option<&Change>) -> Option<(String, FewSpec)> {
    control_of(made, change).filter(|(id, _)| id == PREVIEW)
}

/// The keyboard stop of the control.
pub fn focus_id(made: &Made, change: Option<&Change>) -> Id {
    let id = control_of(made, change).map_or_else(|| PREVIEW.to_string(), |(id, _)| id);
    Id::NULL.with(("way-few-control", id.as_str()))
}

/// Draws the control in `at`, and chooses what its press or key asks, when `live`.
pub fn show(
    ui: &mut Ui,
    at: Rect,
    made: &Made,
    change: Option<&Change>,
    live: bool,
    levels: &mut Levels,
) {
    let Some((macro_id, spec)) = control_of(made, change) else {
        return;
    };
    let id = focus_id(made, change);
    let response = ui.interact(at, id, Sense::click());
    nav::register(ui.ctx(), id, at);
    let reading = levels.reading(&macro_id);
    let count = spec.outputs.len();
    // The outputs fill the control, as they are drawn: a press on any of them is a press on its place.
    let segments = one_of::segments(at, count);
    if live {
        let pressed = response
            .clicked()
            .then(|| ui.input(|input| input.pointer.interact_pos()))
            .flatten()
            .filter(|point| at.contains(*point))
            .and_then(|point| one_of::at(&segments, point));
        let key = response
            .has_focus()
            .then(|| {
                keys_pressed(ui)
                    .first()
                    .and_then(|key| {
                        controls::few_key_choice(
                            reading.as_ref().and_then(|r| r.chosen),
                            count,
                            *key,
                        )
                    })
                    .map(|next| next as usize - 1)
            })
            .flatten();
        if let Some(index) = pressed.or(key)
            && controls::output_can_choose(reading.as_ref(), index as u32 + 1)
        {
            levels.offer(
                &macro_id,
                Target::Few(spec.clone()),
                Send::Choice(index as u32 + 1),
            );
        }
    }
    let unknown = reading
        .as_ref()
        .is_some_and(|reading| reading.state() == deck_protocol::SwitchState::Unknown);
    let pieces: Vec<one_of::Piece> = spec
        .outputs
        .iter()
        .enumerate()
        .map(|(index, output)| {
            let number = index as u32 + 1;
            let gone = !controls::output_can_choose(reading.as_ref(), number);
            let chosen = controls::output_lit(reading.as_ref(), number);
            let word = if unknown {
                "Not here"
            } else if gone {
                "Not connected"
            } else if chosen {
                "On"
            } else {
                "Off"
            };
            one_of::Piece {
                name: &output.label,
                word,
                picture: picture_for(&output.icon, false),
                chosen,
                gone,
            }
        })
        .collect();
    // The outputs alone, as tall as the control.
    let painter = ui.painter();
    one_of::paint_plain(painter, at, tint_of(&made.form.colour), &pieces);
    if response.has_focus() {
        control::outline(painter, at);
    }
    response.widget_info(|| WidgetInfo::labeled(Role::Group, true, made.form.label.clone()));
}
