//! The column on the right while the deck itself is chosen: its name, its place
//! in the row, how many buttons it has, and at the foot New button and Delete
//! deck.

use deck_host::macros::MacroStore;
use eframe::egui::{self, Align2, Id, Key, Rect, Ui, pos2, vec2};

use super::edit_parts::{self, place, row};
use super::model::{self, NameChange};
use super::{ButtonsView, Snapshot};
use crate::look::colors::{BLUE, LINE, PANEL, SOFT, TEXT};
use crate::look::field::{self, FIELD_HEIGHT};
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

/// The column's corners, and the room inside it.
const CORNER: f32 = 18.0;
const SIDE: f32 = 18.0;
const TOP: f32 = 16.0;
/// "This deck": 18px on a line 1.15 times as high.
const TITLE_SIZE: f32 = 18.0;
const TITLE_LINE: f32 = 20.7;
/// Between two parts.
const GAP: f32 = 12.0;
/// The sentence about the buttons: 15px.
const COUNT_SIZE: f32 = 15.0;
const COUNT_LINE: f32 = 20.25;
/// The foot: a 1px line, 10 points, the buttons (a 44px face on a 4px side), 12 points.
const FOOT_HEIGHT: f32 = 71.0;
const FOOT_TOP: f32 = 11.0;
const BUTTON_FACE: f32 = 44.0;
const BUTTON_HEIGHT: f32 = BUTTON_FACE + key::BUTTON.lip;
const BUTTON_GAP: f32 = 10.0;

const NO_DECK: &str = "No decks yet. Make one with New deck.";

/// The deck name being typed: whose it is, what is typed, and whether another
/// deck has that name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Naming {
    pub page: String,
    pub text: String,
    pub taken: bool,
}

/// The sentence under Place.
pub(crate) fn count_sentence(buttons: usize) -> String {
    match buttons {
        0 => "No buttons yet.".to_string(),
        n => format!("{}. Click one to change it.", model::count_label(n)),
    }
}

pub(crate) fn name_id() -> Id {
    Id::NULL.with("deck-name")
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

        let title = row(&mut body, TITLE_LINE);
        body.painter().text(
            pos2(title.left(), title.center().y),
            Align2::LEFT_CENTER,
            "This deck",
            fonts::medium(TITLE_SIZE),
            TEXT,
        );
        body.add_space(GAP);
        self.deck_name(&mut body, snap, store, &page);

        // The name may have just changed: the rest is about the deck as it is now.
        let page = self.open.clone().unwrap_or(page);
        let index = self.order.iter().position(|p| *p == page).unwrap_or(0);
        body.add_space(GAP);
        edit_parts::label(&mut body, "Place");
        let at = row(&mut body, BUTTON_HEIGHT);
        let (left, right) = halves(at);
        let to_left = Button {
            enabled: index > 0,
            ..labelled("deck-to-left", "arrow-left", "To the left")
        };
        if wide_button(&mut body, left, to_left) && index > 0 {
            self.move_page(store, snap, index, index - 1);
        }
        let to_right = Button {
            enabled: index + 1 < self.order.len(),
            ..labelled("deck-to-right", "arrow-right", "To the right")
        };
        if wide_button(&mut body, right, to_right) && index + 1 < self.order.len() {
            self.move_page(store, snap, index, index + 1);
        }
        body.add_space(GAP);
        let buttons = self.page_items(snap).len();
        let at = row(&mut body, COUNT_LINE);
        body.painter().text(
            pos2(at.left(), at.center().y),
            Align2::LEFT_CENTER,
            count_sentence(buttons),
            fonts::text(COUNT_SIZE),
            SOFT,
        );
        let can_delete = self.can_delete_deck(snap);
        if !can_delete {
            body.add_space(GAP - 4.0);
            edit_parts::note(&mut body, model::LAST_STAYS, SOFT);
        }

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
    fn the_sentence_says_how_many_buttons_the_deck_has() {
        assert_eq!(count_sentence(0), "No buttons yet.");
        assert_eq!(count_sentence(1), "1 button. Click one to change it.");
        assert_eq!(count_sentence(6), "6 buttons. Click one to change it.");
    }
}
