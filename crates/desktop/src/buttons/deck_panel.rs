//! The column on the right while the deck itself is chosen: its name, its place
//! in the row, how many buttons it has, and at the foot New button and Delete
//! deck.

use deck_host::macros::deck_file::{self, DeckFile};
use deck_host::macros::steps::Action;
use deck_host::macros::{MacroDefinition, MacroKind, MacroStore};
use eframe::egui::{self, Align2, Id, Key, Rect, ScrollArea, Ui, pos2, vec2};

use super::choices;
use super::edit_parts::{self, place, row};
use super::model::{self, NameChange};
use super::{ButtonsView, Snapshot};
use crate::look::colors::{BLUE, LINE, PANEL, SOFT, TEXT};
use crate::look::field::{self, FIELD_HEIGHT};
use crate::look::key::{self, Button, Width};
use crate::look::{fonts, switch};

/// The column's corners, and the room inside it.
const CORNER: f32 = 18.0;
const SIDE: f32 = 18.0;
const TOP: f32 = 16.0;
/// "This deck": 18px on a line 1.15 times as high.
const TITLE_SIZE: f32 = 18.0;
const TITLE_LINE: f32 = 20.7;
/// Between two parts.
const GAP: f32 = 12.0;
/// Between the note that the front is unknown and what follows it.
const NOTE_GAP: f32 = 8.0;
/// The foot: a 1px line, 10 points, the buttons (a 44px face on a 4px side), 12 points.
const FOOT_HEIGHT: f32 = 71.0;
const FOOT_TOP: f32 = 11.0;
const BUTTON_FACE: f32 = 44.0;
const BUTTON_HEIGHT: f32 = BUTTON_FACE + key::BUTTON.lip;
const BUTTON_GAP: f32 = 10.0;
/// The card of the saved file: its height, corners, side room and colour.
const CARD_HEIGHT: f32 = 56.0;
const CARD_CORNER: f32 = 14.0;
const CARD_SIDE: f32 = 14.0;
const CARD: egui::Color32 = egui::Color32::from_rgb(0x0B, 0x11, 0x20);
/// The room kept at the right of the column for its scroll bar.
const SCROLL_ROOM: f32 = 14.0;

const NO_DECK: &str = "No decks yet. Make one with New deck.";
const FRONT_UNKNOWN: &str = "This desktop does not tell which program is in front.";
const NO_PROGRAM: &str = "Without a program, this deck never moves by itself.";

/// The deck name being typed: whose it is, what is typed, and whether another
/// deck has that name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Naming {
    pub page: String,
    pub text: String,
    pub taken: bool,
}

/// What the saved file holds, said under its button: the count and whether scripts are in it.
pub(crate) fn file_sentence(buttons: usize, scripts: bool) -> String {
    let scripts = if scripts {
        " Scripts are written out in it, too."
    } else {
        ""
    };
    format!(
        "{}. No passwords, no sign-ins.{scripts}",
        model::count_label(buttons)
    )
}

/// Whether a button runs a script (its own, a step's or a check's).
fn runs_script(def: &MacroDefinition) -> bool {
    def.kind == MacroKind::Script
        || !def.script.is_empty()
        || def
            .steps
            .iter()
            .any(|step| matches!(step.action, Action::Script { .. }))
}

/// Whether this PC tells which program is in front; a test answers for its own thread.
fn front_known() -> bool {
    #[cfg(test)]
    {
        if let Some(known) = TEST_FRONT.get() {
            return known;
        }
    }
    deck_host::follow::front_known()
}

#[cfg(test)]
thread_local! {
    static TEST_FRONT: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(super) fn answer_front_for_this_test(known: bool) {
    TEST_FRONT.set(Some(known));
}

pub(crate) fn name_id() -> Id {
    Id::NULL.with("deck-name")
}

/// The buttons of the deck `page`, as stored.
fn deck_defs(snap: &Snapshot, page: &str) -> Vec<MacroDefinition> {
    snap.defs
        .iter()
        .filter(|def| model::page_of_group(&def.group) == page)
        .cloned()
        .collect()
}

/// The two equal buttons of a row `area` wide.
fn halves(area: Rect) -> (Rect, Rect) {
    let width = (area.width() - BUTTON_GAP) / 2.0;
    let left = Rect::from_min_size(area.min, vec2(width, area.height()));
    let right = left.translate(vec2(width + BUTTON_GAP, 0.0));
    (left, right)
}

/// A button filling `at`.
fn wide_button(ui: &mut Ui, at: Rect, button: Button) -> bool {
    let button = Button {
        width: Width::Exact(at.width(), BUTTON_FACE),
        ..button
    };
    key::button(&mut place(ui, at), &button).acted
}

fn labelled<'a>(id: &str, picture: &'a str, words: &'a str) -> Button<'a> {
    Button {
        picture: Some(picture),
        ..Button::new(Id::NULL.with(id), words)
    }
}

impl ButtonsView {
    /// Stores the typed deck name if it is free. An empty or a taken one is
    /// dropped, and the deck keeps its name.
    pub(crate) fn commit_naming(&mut self, store: &MacroStore, snap: &Snapshot) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        if !self.order.contains(&naming.page) {
            return;
        }
        let others = self.others_than(&naming.page);
        if let NameChange::Use(name) = model::resolve_name(&naming.text, &naming.page, &others) {
            self.rename(store, snap, &naming.page, &name);
        }
    }

    fn others_than(&self, page: &str) -> Vec<String> {
        self.order.iter().filter(|p| *p != page).cloned().collect()
    }

    pub(crate) fn deck_column_panel(&mut self, ui: &mut Ui, snap: &Snapshot, store: &MacroStore) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, key::corners(CORNER), PANEL);
        edit_parts::look(ui);
        let line_y = rect.bottom() - FOOT_HEIGHT;
        ui.painter()
            .hline(rect.x_range(), line_y + 0.5, egui::Stroke::new(1.0, LINE));
        let foot = Rect::from_min_size(
            pos2(rect.left() + SIDE, line_y + FOOT_TOP),
            vec2(rect.width() - 2.0 * SIDE, BUTTON_HEIGHT),
        );
        let mut body = place(
            ui,
            Rect::from_min_max(
                pos2(rect.left() + SIDE, rect.top() + TOP),
                pos2(rect.right() - SIDE, line_y),
            ),
        );
        body.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let new_button = Button {
            tint: BLUE,
            lit: true,
            ..labelled("deck-new-button", "plus", "New button")
        };

        let Some(page) = self.open.clone() else {
            self.naming = None;
            edit_parts::note(&mut body, NO_DECK, SOFT);
            let (first, _) = halves(foot);
            if wide_button(ui, first, new_button) {
                self.open_way(ui.ctx(), "");
            }
            return;
        };

        let mut can_delete = false;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body, |body| {
                // The floating bar of the scroll lies over the right edge: the words keep clear of it.
                let width = body.max_rect().width() - SCROLL_ROOM;
                body.set_max_width(width);
                can_delete = self.deck_column_body(body, snap, store, &page);
            });

        // Delete deck stands at the right of the foot, as wide as its words.
        let delete = Button {
            enabled: can_delete,
            ..labelled("deck-delete", "trash", "Delete deck")
        };
        let pressed = place(ui, foot)
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                key::button(ui, &delete).acted
            })
            .inner;
        if pressed && can_delete {
            // A name typed just before is the deck's name by now.
            self.delete_page(store, snap);
        }
    }

    /// The programs that bring this deck to the front, each one a button that takes it off,
    /// and the list that adds one.
    fn follow_part(&mut self, ui: &mut Ui, page: &str) {
        edit_parts::label(ui, "Show it by itself");
        if !front_known() {
            edit_parts::note(ui, FRONT_UNKNOWN, SOFT);
            ui.add_space(NOTE_GAP);
        }
        let names = self.followed(page);
        for name in &names {
            // The chip: the program's picture at the left, its name, and a cross at the right.
            let at = row(ui, BUTTON_HEIGHT);
            let picture = self
                .programs
                .list()
                .iter()
                .find(|program| program.name == *name)
                .map_or("app-window", choices::picture_of);
            let (chip_at, cross_at) = (
                Rect::from_min_max(
                    at.min,
                    pos2(at.right() - BUTTON_HEIGHT - BUTTON_GAP, at.bottom()),
                ),
                Rect::from_min_size(
                    pos2(at.right() - BUTTON_HEIGHT, at.top()),
                    vec2(BUTTON_HEIGHT, BUTTON_HEIGHT),
                ),
            );
            // A long name is cut short with dots, so that the picture stays on the chip.
            let room = ((chip_at.width() - 64.0) / 7.5).max(4.0) as usize;
            let shown: String = if name.chars().count() > room {
                let head: String = name.chars().take(room.saturating_sub(1)).collect();
                format!("{head}…")
            } else {
                name.clone()
            };
            let chip = Button {
                picture: Some(picture),
                ..Button::new(Id::NULL.with(("follow", name)), &shown)
            };
            wide_button(ui, chip_at, chip);
            let cross = Button {
                picture: Some("x"),
                words: None,
                width: Width::Square,
                ..Button::new(Id::NULL.with(("unfollow", name)), "Take it away")
            };
            if key::button(&mut place(ui, cross_at), &cross).acted {
                self.unfollow(page, name);
            }
        }
        let at = row(ui, BUTTON_HEIGHT);
        let add = labelled(
            "deck-add-program",
            "plus",
            if names.is_empty() {
                "Choose a program"
            } else {
                "Add a program"
            },
        );
        if wide_button(ui, at, add) {
            let ctx = ui.ctx().clone();
            self.open_deck_programs(&ctx, page);
        }
        if names.is_empty() {
            edit_parts::note(ui, NO_PROGRAM, SOFT);
        }
    }

    /// "As a file": the switch for project names, the button that saves the deck to Downloads,
    /// what the file holds, and the file once it is saved.
    fn file_part(&mut self, ui: &mut Ui, snap: &Snapshot, page: &str) {
        edit_parts::label(ui, "As a file");
        let at = row(ui, BUTTON_HEIGHT);
        ui.painter().text(
            pos2(at.left(), at.center().y),
            Align2::LEFT_CENTER,
            "Projects' names",
            fonts::text(15.0),
            TEXT,
        );
        let spot = Rect::from_center_size(
            pos2(at.right() - switch::TRACK.x / 2.0 - 6.0, at.center().y),
            switch::TRACK + vec2(12.0, 12.0),
        );
        switch::switch(
            &mut place(ui, spot),
            Id::NULL.with("keep-project-names"),
            "Projects' names",
            &mut self.keep_project_names,
            true,
        );
        let save = labelled("deck-save-file", "floppy-disk", "Save as a file");
        let at = row(ui, BUTTON_HEIGHT);
        if wide_button(ui, at, save) {
            self.save_deck_file(ui.ctx().input(|i| i.time), snap, page);
        }
        let defs = deck_defs(snap, page);
        let scripts = defs.iter().any(runs_script);
        edit_parts::note(ui, &file_sentence(defs.len(), scripts), SOFT);
        let saved = self
            .saved_file
            .as_ref()
            .filter(|(saved, _)| saved == page)
            .map(|(_, path)| path.clone());
        if let Some(path) = saved {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            // The saved file as a card: its name and place, and Show it at the right.
            let at = row(ui, CARD_HEIGHT);
            ui.painter()
                .rect_filled(at, key::corners(CARD_CORNER), CARD);
            let icon = at.left_center() + vec2(CARD_SIDE + 9.0, 0.0);
            key::picture(ui.painter(), icon, "file-code", 20.0, SOFT);
            // The name wraps before Show it, as the drawing has it.
            let words_width = at.width() - 2.0 * CARD_SIDE - 28.0 - 110.0;
            let words = ui.painter().layout(
                format!("{name}, in Downloads"),
                fonts::text(15.0),
                TEXT,
                words_width.max(60.0),
            );
            let words_at = pos2(
                at.left() + CARD_SIDE + 28.0,
                at.center().y - words.size().y / 2.0,
            );
            ui.painter().galley(words_at, words, TEXT);
            let show_at = Rect::from_center_size(
                pos2(at.right() - CARD_SIDE - 40.0, at.center().y),
                vec2(96.0, BUTTON_HEIGHT),
            );
            let show = Button {
                width: Width::Exact(96.0, BUTTON_FACE),
                ..Button::new(Id::NULL.with("deck-show-file"), "Show it")
            };
            if key::button(&mut place(ui, show_at), &show).acted
                && let Some(folder) = path.parent()
            {
                crate::notices::open_folder(folder);
            }
        }
    }

    /// Writes the deck `page` to a new file in Downloads and remembers it for the row under the
    /// button. Nothing is overwritten.
    fn save_deck_file(&mut self, now: f64, snap: &Snapshot, page: &str) {
        let downloads =
            dirs::download_dir().or_else(|| dirs::home_dir().map(|home| home.join("Downloads")));
        let Some(dir) = downloads else {
            self.notice(
                "There is no Downloads folder. Nothing was saved.".into(),
                now,
            );
            return;
        };
        let file = DeckFile {
            name: page.to_string(),
            buttons: deck_defs(snap, page),
        };
        match deck_file::write_new(&dir, &file, self.keep_project_names) {
            Ok(path) => self.saved_file = Some((page.to_string(), path)),
            Err(_) => self.notice(
                "The file could not be saved. Nothing was changed.".into(),
                now,
            ),
        }
    }

    /// The programs that bring `page` to the front, as the layout file keeps them.
    fn followed(&self, page: &str) -> Vec<String> {
        let Some(layout) = &self.layout else {
            return Vec::new();
        };
        layout
            .follows()
            .into_iter()
            .filter(|follow| follow.deck == page)
            .map(|follow| follow.program)
            .collect()
    }

    fn unfollow(&mut self, page: &str, program: &str) {
        if let Some(layout) = &self.layout {
            // A failed save leaves the program where it was: the list still shows it.
            let _ = layout.remove_follow(page, program);
        }
    }

    /// The column's words and controls of the deck `page`: the name, the place, the programs
    /// that bring it to the front and the file. Returns whether the deck can be deleted.
    fn deck_column_body(
        &mut self,
        body: &mut Ui,
        snap: &Snapshot,
        store: &MacroStore,
        page: &str,
    ) -> bool {
        let title = row(body, TITLE_LINE);
        body.painter().text(
            pos2(title.left(), title.center().y),
            Align2::LEFT_CENTER,
            "This deck",
            fonts::medium(TITLE_SIZE),
            TEXT,
        );
        body.add_space(GAP);
        self.deck_name(body, snap, store, page);

        // The name may have just changed: the rest is about the deck as it is now.
        let page = self.open.clone().unwrap_or_else(|| page.to_string());
        let index = self.order.iter().position(|p| *p == page).unwrap_or(0);
        body.add_space(GAP);
        edit_parts::label(body, "Place");
        let at = row(body, BUTTON_HEIGHT);
        let (left, right) = halves(at);
        let to_left = Button {
            enabled: index > 0,
            ..labelled("deck-to-left", "arrow-left", "To the left")
        };
        if wide_button(body, left, to_left) && index > 0 {
            self.move_page(store, snap, index, index - 1);
        }
        let to_right = Button {
            enabled: index + 1 < self.order.len(),
            ..labelled("deck-to-right", "arrow-right", "To the right")
        };
        if wide_button(body, right, to_right) && index + 1 < self.order.len() {
            self.move_page(store, snap, index, index + 1);
        }
        body.add_space(GAP);
        self.follow_part(body, &page);
        body.add_space(GAP);
        self.file_part(body, snap, &page);
        let can_delete = self.can_delete_deck(snap);
        if !can_delete {
            body.add_space(GAP - 4.0);
            edit_parts::note(body, model::LAST_STAYS, SOFT);
        }
        can_delete
    }

    /// The name field with its line under it. Typing is kept until the field is
    /// left: Enter or leaving stores a free name, Esc keeps the old one.
    fn deck_name(&mut self, ui: &mut Ui, snap: &Snapshot, store: &MacroStore, page: &str) {
        edit_parts::label(ui, "Name");
        let at = row(ui, FIELD_HEIGHT);
        let typed = self.naming.as_ref().filter(|naming| naming.page == page);
        let mut text = typed.map_or_else(|| page.to_string(), |naming| naming.text.clone());
        let taken = typed.is_some_and(|naming| naming.taken);
        let id = name_id();
        let wanted = self.keyboard.focus_name;
        let response = field::field(
            &mut place(ui, at),
            id,
            &mut text,
            "Deck name",
            "Name of the deck",
            at.width(),
        );
        if taken {
            edit_parts::note(ui, model::TAKEN_NAME, SOFT);
        }

        if response.has_focus() && self.naming.is_none() {
            self.naming = Some(Naming {
                page: page.to_string(),
                text: page.to_string(),
                taken: false,
            });
        }
        if response.changed() {
            let text: String = text.chars().take(model::NAME_LIMIT).collect();
            let taken = matches!(
                model::resolve_name(&text, page, &self.others_than(page)),
                NameChange::Taken
            );
            self.naming = Some(Naming {
                page: page.to_string(),
                text,
                taken,
            });
        }
        if response.lost_focus() {
            let (escape, enter) =
                ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
            if escape {
                self.naming = None;
            } else {
                self.commit_naming(store, snap);
                if enter {
                    // Back to the tab, which carries the new name now.
                    self.keyboard.to_chosen = true;
                }
            }
            ui.ctx().request_repaint();
        }
        if wanted {
            self.keyboard
                .focus_field(ui, &response, text.chars().count());
        }
    }
}

/// Selects the whole text of the field `id`, so that what is typed replaces it.
/// Set after the field is drawn: egui drops a selection of a field without the focus.
pub(super) fn select_all(ctx: &egui::Context, id: Id, chars: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(chars),
        )));
    state.store(ctx, id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentence_says_how_many_buttons_the_file_holds_and_about_scripts() {
        assert_eq!(
            file_sentence(1, false),
            "1 button. No passwords, no sign-ins."
        );
        assert_eq!(
            file_sentence(12, true),
            "12 buttons. No passwords, no sign-ins. Scripts are written out in it, too."
        );
    }
}
