//! The hold-to-talk tile's two rows in the column of a stored one: "While I hold it" (the mic is
//! open or muted) and "Where it works" (everywhere, or in one program). A change is stored at
//! once. Also what muting while held means for the form. Nothing here opens or mutes a mic.

use eframe::egui::{self, Id, Rect, Sense, Ui, pos2, vec2};

use super::parts;
use super::sentence;
use crate::buttons::choices;
use crate::buttons::edit_parts::place;
use crate::look::colors::{SOFT, TEXT};
use crate::look::fonts;
use crate::macros::model::MacroForm;
use deck_host::macros::registry::WhileHeld;
use deck_host::programs::Program;

/// The sides of "While I hold it" and of "Where it works".
pub const WHILE: [&str; 2] = ["My mic is open", "My mic is muted"];
pub const WHERE: [&str; 2] = ["Everywhere", "Only in one program"];
const HEADING_HEIGHT: f32 = 20.0;
const HEADING_BELOW: f32 = 9.0;
const GROUP_GAP: f32 = 18.0;
const SWITCH_HEIGHT: f32 = 44.0;
const CHANGE_WORDS: &str = "Change";
const CHOOSE_WORDS: &str = "Choose";
const NO_PROGRAM: &str = "No program yet";
const CHANGE_HEIGHT: f32 = 44.0;

/// What a row of the talk tile did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Nothing,
    /// "While I hold it": true when the mic is muted while held.
    Muted(bool),
    /// "Where it works": everywhere.
    Everywhere,
    /// "Where it works": in one program, which is asked for (a press on the side, or on "Change").
    OneProgram,
}

/// Whether the tile mutes the mic while held.
pub fn muted_of(form: &MacroForm) -> bool {
    form.while_held == Some(WhileHeld::Muted)
}

/// Sets the form's mute while held, with the name and look the tile has for it.
pub fn set_muted(form: &mut MacroForm, muted: bool) {
    form.while_held = muted.then_some(WhileHeld::Muted);
    apply_look(form);
}

/// The name, picture and colour a hold-to-talk tile has as its form stands.
pub fn apply_look(form: &mut MacroForm) {
    let look = choices::talk_look(form);
    form.label = look.name;
    form.icon = format!(":{}", look.picture);
    form.colour = look.colour.to_string();
}

/// The rows of the tile: "While I hold it", and "Where it works" when this PC can
/// do one program (`offered`), with the note and, for a program that is chosen, its
/// name and "Change". `one` says that "Only in one program" is the side on, with or
/// without a program yet. Returns what a press did.
pub fn rows(
    ui: &mut Ui,
    width: f32,
    form: &MacroForm,
    offered: bool,
    one: bool,
    programs: &[Program],
    salt: &'static str,
) -> Row {
    let mut did = Row::Nothing;
    ui.vertical(|ui| {
        ui.set_width(width);
        let (at, _) = ui.allocate_exact_size(vec2(width, HEADING_HEIGHT), Sense::hover());
        parts::heading(ui.painter(), at.left_top(), "While I hold it");
        ui.add_space(HEADING_BELOW);
        let (at, _) = ui.allocate_exact_size(vec2(width, SWITCH_HEIGHT), Sense::hover());
        let chosen = usize::from(muted_of(form));
        match parts::tabs(ui, at, Id::NULL.with((salt, "talk-while")), &WHILE, chosen) {
            Some(side) if side != chosen => did = Row::Muted(side == 1),
            _ => {}
        }
        if !offered {
            return;
        }
        ui.add_space(GROUP_GAP);
        let (at, _) = ui.allocate_exact_size(vec2(width, HEADING_HEIGHT), Sense::hover());
        parts::heading(ui.painter(), at.left_top(), "Where it works");
        ui.add_space(HEADING_BELOW);
        let (at, _) = ui.allocate_exact_size(vec2(width, SWITCH_HEIGHT), Sense::hover());
        let chosen = usize::from(one);
        match parts::tabs(ui, at, Id::NULL.with((salt, "talk-where")), &WHERE, chosen) {
            Some(side) if side != chosen => {
                did = if side == 1 {
                    Row::OneProgram
                } else {
                    Row::Everywhere
                };
            }
            _ => {}
        }
        ui.add_space(8.0);
        let note = parts::experimental_galley(ui.painter(), width, 15.0);
        let (at, _) = ui.allocate_exact_size(vec2(width, note.size().y), Sense::hover());
        ui.painter().galley(at.left_top(), note, SOFT);
        if one {
            ui.add_space(12.0);
            let name = form
                .of
                .as_ref()
                .map(|of| sentence::named_program(of, programs));
            let words = if name.is_some() {
                CHANGE_WORDS
            } else {
                CHOOSE_WORDS
            };
            let (at, _) = ui.allocate_exact_size(vec2(width, CHANGE_HEIGHT), Sense::hover());
            let button_width = 2.0 * 16.0
                + ui.painter()
                    .layout_no_wrap(words.to_owned(), fonts::medium(15.0), TEXT)
                    .size()
                    .x;
            let change = Rect::from_min_size(
                pos2(at.right() - button_width, at.top()),
                vec2(button_width, CHANGE_HEIGHT),
            );
            // The name is cut with "…" where the row has no room left for it, as the mic's option does.
            let room = Rect::from_min_max(at.left_top(), pos2(change.left() - 12.0, at.bottom()));
            let mut child = place(ui, room);
            match name {
                Some(name) => {
                    child.add(
                        egui::Label::new(
                            egui::RichText::new(name)
                                .font(fonts::medium(16.0))
                                .color(TEXT),
                        )
                        .truncate(),
                    );
                }
                None => {
                    child.add(egui::Label::new(
                        egui::RichText::new(NO_PROGRAM)
                            .font(fonts::text(15.0))
                            .color(SOFT),
                    ));
                }
            }
            if parts::button(
                ui,
                change,
                Id::NULL.with((salt, "talk-change")),
                words,
                None,
            ) {
                did = Row::OneProgram;
            }
        }
    });
    did
}
