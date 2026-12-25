//! What the windows over "Your Decks" share: the dialog that holds the keyboard
//! until it is closed (Esc, X or a press beside it), the search field that keeps
//! the typing while the arrows go between the entries and Enter takes one, and
//! the tiles.

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Frame, Id, Key, Modifiers, Rect, Sense, Stroke, StrokeKind,
    Ui, vec2,
};

use super::widgets;
use crate::look::colors::TEXT;
use crate::look::field;
use crate::look::fonts;
use crate::look::key::{self, Button, Width};

/// A tile: its face, the side under it, and how far the face stands above it.
const TILE_FACE: Color32 = Color32::from_rgb(0x20, 0x2D, 0x46);
const TILE_SIDE: Color32 = Color32::from_rgb(0x14, 0x1D, 0x30);
const TILE_LIP: f32 = 3.0;
const TILE_CORNER: f32 = 12.0;
/// The white frame of the chosen entry stands this far outside it.
const RING_GAP: f32 = 2.0;
/// The room behind a dialog that dims the window.
pub const DIM: Color32 = Color32::from_rgba_unmultiplied_const(4, 8, 18, 158);
/// The close button's face, and the gap between the parts of a top row.
const CLOSE: f32 = 46.0;
pub const TOP_GAP: f32 = 14.0;
pub const TOP_HEIGHT: f32 = 48.0;

/// The search of an open window and where its choice is.
#[derive(Debug, Default)]
pub struct Search {
    pub query: String,
    /// The chosen entry, as the arrows left it.
    pub at: usize,
    /// Just opened: the press that opened the window is not for it.
    pub fresh: bool,
    /// The choice has moved: it is scrolled into view.
    pub moved: bool,
    /// What had the keyboard before, to give it back.
    pub return_to: Option<Id>,
}

/// The keys of this frame that a window acts on itself.
#[derive(Default)]
pub struct Keys {
    pub enter: bool,
    pub arrows: Vec<Key>,
}

impl Search {
    pub fn open(ctx: &egui::Context) -> Self {
        Self {
            fresh: true,
            return_to: ctx.memory(|m| m.focused()),
            ..Self::default()
        }
    }

    /// Takes the arrows and Enter of this frame, before the field sees them.
    pub fn keys(&self, ctx: &egui::Context, field: Id) -> Keys {
        if self.fresh {
            return Keys::default();
        }
        let on_field = ctx.memory(|m| m.focused()).is_none_or(|id| id == field);
        // In another field of the window the arrows and Enter are that field's.
        if !on_field {
            return Keys::default();
        }
        ctx.input_mut(|input| {
            let arrows = [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ]
            .into_iter()
            .filter(|key| input.consume_key(Modifiers::NONE, *key))
            .collect();
            Keys {
                enter: input.key_pressed(Key::Enter),
                arrows,
            }
        })
    }

    /// The field. It has the keyboard from the start, and keeps the arrows from
    /// moving it. Returns true when the words have changed.
    pub fn field(&mut self, ui: &mut Ui, at: Rect, id: Id, hint: &str) -> bool {
        self.field_leading(ui, at, id, hint, 0.0)
    }

    /// `field`, with `lead` points at its left for a picture (see `field::leading_field`).
    pub fn field_leading(&mut self, ui: &mut Ui, at: Rect, id: Id, hint: &str, lead: f32) -> bool {
        let response = field::leading_field(
            &mut super::edit_parts::place(ui, at),
            id,
            &mut self.query,
            hint,
            "Search",
            at.width(),
            lead,
        );
        if self.fresh {
            // Asked for after the field is drawn, so that the key that opened
            // the window is not typed into it.
            response.request_focus();
            self.fresh = false;
            ui.ctx().request_repaint();
        } else if ui.ctx().memory(|m| m.focused()).is_none() && !ui.input(|i| i.pointer.any_down())
        {
            response.request_focus();
        }
        if response.has_focus() {
            ui.ctx().memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..egui::EventFilter::default()
                    },
                );
            });
        }
        if response.changed() {
            self.moved = true;
        }
        response.changed()
    }
}

/// A dialog at `rect` over the window, with `backdrop` behind it. It holds the
/// keyboard. Returns true when Esc or a press beside it asked to close it.
pub fn dialog(
    ctx: &egui::Context,
    id: Id,
    rect: Rect,
    backdrop: Color32,
    fresh: bool,
    content: impl FnOnce(&mut Ui, Rect),
) -> bool {
    let area = egui::Modal::default_area(id)
        .anchor(Align2::LEFT_TOP, rect.min.to_vec2())
        .fade_in(false);
    let response = egui::Modal::new(id)
        .area(area)
        .backdrop_color(backdrop)
        .frame(Frame::NONE)
        .show(ctx, |ui| {
            ui.set_min_size(rect.size());
            ui.set_max_size(rect.size());
            let inside = Rect::from_min_size(ui.max_rect().min, rect.size());
            super::edit_parts::look(ui);
            content(ui, inside);
        });
    !fresh && response.should_close()
}

/// The close button at the right of a top row.
pub fn close_button(ui: &mut Ui, row: Rect, id: Id) -> bool {
    let at = Rect::from_min_size(
        egui::pos2(row.right() - CLOSE, row.top()),
        vec2(CLOSE, widgets::BUTTON_HEIGHT),
    );
    let button = Button {
        picture: Some("x"),
        words: None,
        width: Width::Square,
        ..Button::new(id, "Close")
    };
    key::button(&mut super::edit_parts::place(ui, at), &button).acted
}

/// The title of a top row.
pub fn title(ui: &Ui, row: Rect, words: &str) {
    ui.painter().text(
        egui::pos2(row.left(), row.center().y - 1.0),
        Align2::LEFT_CENTER,
        words,
        fonts::medium(22.0),
        TEXT,
    );
}

/// A tile whose face stands at `face`: a press takes it. It does not take the
/// keyboard, which stays in the search field; `chosen` draws the white frame
/// that Enter acts on. `content` draws on the face.
pub fn tile(
    ui: &mut Ui,
    face: Rect,
    id: Id,
    name: &str,
    chosen: bool,
    content: impl FnOnce(&egui::Painter, Rect),
) -> bool {
    tile_ringed(ui, face, id, name, chosen.then_some(TEXT), content)
}

/// `tile` with its frame in `ring` (None: no frame), for a tile that is the one
/// Enter takes in another colour from the white of the chooser.
pub fn tile_ringed(
    ui: &mut Ui,
    face: Rect,
    id: Id,
    name: &str,
    ring: Option<Color32>,
    content: impl FnOnce(&egui::Painter, Rect),
) -> bool {
    // A tile takes the keyboard: its sense is focusable, as a card's is.
    let response = ui.interact(face, id, Sense::click());
    if !ui.is_rect_visible(face) {
        return false;
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let down = response.is_pointer_button_down_on() && response.hovered();
    let travel = if down { TILE_LIP - 1.0 } else { 0.0 };
    let painter = ui.painter();
    painter.rect_filled(
        face.translate(vec2(0.0, TILE_LIP)),
        key::corners(TILE_CORNER),
        TILE_SIDE,
    );
    let face = face.translate(vec2(0.0, travel));
    painter.rect_filled(face, key::corners(TILE_CORNER), TILE_FACE);
    content(painter, face);
    if let Some(ring) = ring {
        painter.rect_stroke(
            face.expand(RING_GAP),
            key::corners(TILE_CORNER + RING_GAP),
            Stroke::new(3.0, ring),
            StrokeKind::Outside,
        );
    }
    let name = name.to_owned();
    let chosen = ring.is_some();
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, chosen, name.clone())
    });
    response.clicked()
}
