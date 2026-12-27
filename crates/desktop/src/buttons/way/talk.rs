//! "What should holding the button do?": the page of the hold-to-talk tile, the
//! only page it has. Two switches: "While I hold it" (the mic is open or muted)
//! and "Where it works" (everywhere, or in one program, which asks for the program
//! on the page of the mic). The same rows are drawn in the column of a stored tile
//! (`rows`), where a change is stored at once. Nothing here opens or mutes a mic.

use eframe::egui::{self, Id, Rect, Sense, Ui, pos2, vec2};

use super::last;
use super::parts::{self, scrolled};
use super::reach;
use super::sentence;
use super::sheet::Step;
use super::{OneOf, Page, Way};
use crate::buttons::choices;
use crate::buttons::edit_parts::place;
use crate::look::colors::{SOFT, TEXT, TRAY};
use crate::look::fonts;
use crate::look::key::corners;
use crate::macros::model::MacroForm;
use deck_host::macros::registry::WhileHeld;
use deck_host::programs::Program;

pub const TITLE: &str = "What should holding the button do?";
/// The sides of "While I hold it" and of "Where it works".
pub const WHILE: [&str; 2] = ["My mic is open", "My mic is muted"];
pub const WHERE: [&str; 2] = ["Everywhere", "Only in one program"];
const CHOOSE_FIRST: &str = "Choose a program first.";
const SUB_SIZE: f32 = 16.0;
const SUB_GAP: f32 = 6.0;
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

/// The sentence under the title: what holding the button does.
pub fn said_under(muted: bool) -> &'static str {
    if muted {
        "Hold it to mute. Let go, and the mic opens again."
    } else {
        "Hold it to talk. Let go, and the mic closes at once."
    }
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

/// Shows the page in `ask`, with "Add to my deck" at the bottom right of `foot`.
/// Returns the step of a press: the program asked for, or the tile added.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, programs: &[Program]) -> Step {
    let Some(made) = way.made.clone() else {
        return Step::Stay;
    };
    let painter = ui.painter().clone();
    let title = parts::title(ui, ask, TITLE);
    let sub = painter.layout(
        said_under(muted_of(&made.form)).to_owned(),
        fonts::text(SUB_SIZE),
        SOFT,
        ask.width(),
    );
    let sub_height = sub.size().y;
    painter.galley(pos2(ask.left(), ask.top() + title + SUB_GAP), sub, SOFT);
    let top = ask.top() + title + SUB_GAP + sub_height + GROUP_GAP;
    let body = Rect::from_min_max(
        pos2(ask.left(), top),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let offered = reach::now().mic;
    let one = way.talk_one || made.form.of.is_some();
    let mut step = Step::Stay;
    let mut did = Row::Nothing;
    scrolled(ui, body, |ui| {
        did = rows(
            ui,
            body.width(),
            &made.form,
            offered,
            one,
            programs,
            "way-talk",
        );
        Step::Stay
    });
    match did {
        Row::Nothing => {}
        Row::Muted(muted) => {
            if let Some(made) = way.made.as_mut() {
                set_muted(&mut made.form, muted);
            }
        }
        Row::Everywhere => {
            way.talk_one = false;
            if let Some(made) = way.made.as_mut() {
                made.form.of = None;
            }
        }
        Row::OneProgram => {
            if made.form.of.is_none() {
                way.talk_one = true;
            }
            step = Step::Forward(Page::ProgramOf(OneOf::Talk));
        }
    }
    // "Add to my deck" is dimmed until the program is chosen, when this tile works in one program.
    let waiting = way.talk_one && made.form.of.is_none();
    let add = last::add_rect(ui, foot);
    if waiting {
        let words = painter.layout_no_wrap(CHOOSE_FIRST.to_owned(), fonts::text(15.0), SOFT);
        painter.galley(
            pos2(
                add.left() - 16.0 - words.size().x,
                add.center().y - words.size().y / 2.0,
            ),
            words,
            SOFT,
        );
        painter.rect_filled(add, corners(14.0), TRAY);
        painter.text(
            add.center(),
            egui::Align2::CENTER_CENTER,
            last::ADD_WORDS,
            fonts::medium(15.0),
            SOFT,
        );
    } else if last::add_button(ui, add) {
        step = Step::Add;
    }
    step
}
