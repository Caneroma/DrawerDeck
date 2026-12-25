//! The first page of "Your Decks", for a person with no button yet:
//! "Make your first button",
//! the large New button and the four buttons to start with. No tabs and no
//! column. As soon as a button is there the page is the usual one; the bar with
//! Undo stays at the foot while it has something to undo.

use eframe::egui::{
    Align, Align2, Color32, Context, Id, Layout, Rect, RichText, Sense, Shape, Stroke, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};

use deck_host::macros::MacroStore;

use super::edit_parts::place;
use super::way::Page;
use super::way::starters::{self, STARTERS};
use super::{BAR_HEIGHT, ButtonsView, Snapshot, deck, keyboard};
use crate::look::colors::{BLUE, DASHED, SLATE, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key::{self, Button};

/// The heading of the page: "Make your first button", 30px medium.
pub const TITLE: &str = "Make your first button";
const TITLE_SIZE: f32 = 30.0;
const TITLE_HEIGHT: f32 = 36.0;
/// The line under the heading: 17px in two lines of 24px, 460 wide.
const LINE: &str =
    "You press it on your phone, and your PC does something. It takes less than a minute.";
const LINE_SIZE: f32 = 17.0;
const LINE_LEAD: f32 = 24.0;
const LINE_WIDTH: f32 = 460.0;
const LINE_HEIGHT: f32 = 2.0 * LINE_LEAD;
/// The large New button: 230 wide, 60 high, with 18px words.
const BIG_WIDTH: f32 = 230.0;
const BIG_HEIGHT: f32 = 60.0;
const BIG_WORDS: f32 = 18.0;
const QUIET: &str = "Or start with one of these";
const QUIET_SIZE: f32 = 15.0;
const QUIET_HEIGHT: f32 = 20.0;
/// The four to start with: 158 by 96, 14 apart, in one row.
const IDEA_WIDTH: f32 = 158.0;
const IDEA_HEIGHT: f32 = 96.0;
const IDEA_GAP: f32 = 14.0;
const IDEA_CORNER: f32 = 15.0;
const IDEA_PAD: f32 = 13.0;
const IDEA_WORDS: f32 = 15.0;
const ICON_SIZE: f32 = 28.0;
/// The space between the parts (from the top of the heading).
const LINE_GAP: f32 = 7.0;
const BIG_GAP: f32 = 28.0;
const QUIET_GAP: f32 = 43.0;
const IDEAS_GAP: f32 = 23.0;
/// The dashed border of a place is 2 points wide.
const DASH: f32 = 2.0;
/// The whole page from the top of the heading to the bottom of the four.
const BLOCK_HEIGHT: f32 = TITLE_HEIGHT
    + LINE_GAP
    + LINE_HEIGHT
    + BIG_GAP
    + BIG_HEIGHT
    + QUIET_GAP
    + QUIET_HEIGHT
    + IDEAS_GAP
    + IDEA_HEIGHT;
/// The hover ground of a place, a little lighter than the tray.
const HOVER: Color32 = Color32::from_rgb(0x11, 0x1A, 0x2C);

/// What the first page asks for: the New button, or one of the four to start with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    New,
    Starter(usize),
}

impl ButtonsView {
    /// No button is stored and there is at most one deck: the first page shows.
    pub(crate) fn first_time(&self, snap: &Snapshot) -> bool {
        snap.defs.is_empty() && self.order.len() <= 1
    }

    /// A press on the first page: the way opens for a new button, or, for one of
    /// the four to start with, on "This is your button" with that button made.
    pub(crate) fn first_pick(&mut self, ctx: &Context, pick: Pick) {
        self.open_way(ctx, "");
        let Pick::Starter(at) = pick else {
            return;
        };
        if let (Some((choice, form)), Some(way)) = (starters::made(at), self.way.as_mut()) {
            way.choose(choice, form);
            way.forward(Page::Last);
        }
    }

    /// The first page, over the whole content area. Returns what was pressed.
    pub(crate) fn first_page(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        snap: &Snapshot,
        store: &MacroStore,
    ) -> Option<Pick> {
        // The page is centred in the area, above the bar when the bar shows.
        let room = if self.bar_showing(ui) {
            BAR_HEIGHT
        } else {
            0.0
        };
        let top = area.top() + ((area.height() - BLOCK_HEIGHT - room) / 2.0).max(0.0);
        let centre = area.center().x;
        let title_at =
            Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), TITLE_HEIGHT));
        centred(ui, title_at, |ui| {
            ui.label(
                RichText::new(TITLE)
                    .font(fonts::medium(TITLE_SIZE))
                    .color(TEXT),
            );
        });
        let line_at = Rect::from_min_size(
            pos2(centre - LINE_WIDTH / 2.0, title_at.bottom() + LINE_GAP),
            vec2(LINE_WIDTH, LINE_HEIGHT),
        );
        centred(ui, line_at, |ui| {
            ui.set_max_width(LINE_WIDTH);
            ui.label(
                RichText::new(LINE)
                    .font(fonts::text(LINE_SIZE))
                    .line_height(Some(LINE_LEAD))
                    .color(SOFT),
            );
        });
        let big_at = Rect::from_min_size(
            pos2(centre - BIG_WIDTH / 2.0, line_at.bottom() + BIG_GAP),
            vec2(BIG_WIDTH, BIG_HEIGHT),
        );
        let mut pick = None;
        let big = Button {
            picture: Some("plus"),
            tint: BLUE,
            lit: true,
            width: key::Width::Exact(BIG_WIDTH, BIG_HEIGHT),
            words_size: BIG_WORDS,
            ..Button::new(keyboard::new_button_id(), "New button")
        };
        if key::button(&mut place(ui, big_at), &big).acted {
            pick = Some(Pick::New);
        }
        let quiet_at = Rect::from_min_size(
            pos2(area.left(), big_at.bottom() + QUIET_GAP),
            vec2(area.width(), QUIET_HEIGHT),
        );
        centred(ui, quiet_at, |ui| {
            ui.label(
                RichText::new(QUIET)
                    .font(fonts::text(QUIET_SIZE))
                    .color(SOFT),
            );
        });
        let row_width = 4.0 * IDEA_WIDTH + 3.0 * IDEA_GAP;
        let row_top = quiet_at.bottom() + IDEAS_GAP;
        for at in 0..STARTERS.len() {
            let left = centre - row_width / 2.0 + at as f32 * (IDEA_WIDTH + IDEA_GAP);
            let rect = Rect::from_min_size(pos2(left, row_top), vec2(IDEA_WIDTH, IDEA_HEIGHT));
            if self.idea(ui, rect, at) {
                pick = Some(Pick::Starter(at));
            }
        }
        if self.bar_showing(ui) {
            let bar = Rect::from_min_size(
                pos2(area.left(), area.bottom() - BAR_HEIGHT),
                vec2(area.width(), BAR_HEIGHT),
            );
            ui.scope_builder(UiBuilder::new().max_rect(bar), |ui| {
                self.bar(ui, snap, store)
            });
        }
        pick
    }

    /// One of the four to start with: its picture and words, on a dashed place.
    /// Returns true when it was pressed.
    fn idea(&self, ui: &mut Ui, rect: Rect, at: usize) -> bool {
        let label = STARTERS[at];
        let found = starters::found(at);
        let tint = found
            .as_ref()
            .map_or(SLATE, |found| deck::tint_of(found.colour));
        let picture = found.as_ref().map_or("star", starters::picture);
        let id = Id::NULL.with(("first-idea", at));
        let response = ui
            .interact(rect, id, Sense::click())
            .on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
        let name = label.to_owned();
        response
            .widget_info(|| WidgetInfo::labeled(eframe::egui::Role::Button, true, name.clone()));
        key::keep_arrows(ui, &response);
        let painter = ui.painter();
        if response.hovered() {
            painter.rect_filled(rect, key::corners(IDEA_CORNER), HOVER);
        }
        painter.extend(Shape::dashed_line(
            &deck::rounded_line(rect.shrink(DASH / 2.0), IDEA_CORNER - DASH / 2.0),
            Stroke::new(DASH, DASHED),
            6.0,
            5.0,
        ));
        if response.has_focus() && key::keyboard_in_use(ui) {
            key::outline(ui.painter(), rect, IDEA_CORNER);
        }
        let painter = ui.painter();
        key::picture(
            painter,
            pos2(
                rect.left() + IDEA_PAD + ICON_SIZE / 2.0,
                rect.top() + IDEA_PAD + ICON_SIZE / 2.0,
            ),
            picture,
            ICON_SIZE,
            tint.bright,
        );
        painter.text(
            pos2(rect.left() + IDEA_PAD, rect.bottom() - IDEA_PAD),
            Align2::LEFT_BOTTOM,
            label,
            fonts::medium(IDEA_WORDS),
            TEXT,
        );
        response.clicked()
    }
}

/// A block centred in `at`, sideways and up and down as its own text lies.
fn centred(ui: &mut Ui, at: Rect, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(at)
            .layout(Layout::top_down(Align::Center)),
        add,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_the_mock_up_sizes_and_the_four_places_in_one_row() {
        assert_eq!(TITLE, "Make your first button");
        assert_eq!(BIG_WIDTH, 230.0);
        assert_eq!(BIG_HEIGHT, 60.0);
        assert_eq!(IDEA_WIDTH, 158.0);
        assert_eq!(4.0 * IDEA_WIDTH + 3.0 * IDEA_GAP, 674.0);
        assert_eq!(QUIET, "Or start with one of these");
        // From the heading's top to the New button's top is 119px.
        assert_eq!(TITLE_HEIGHT + LINE_GAP + LINE_HEIGHT + BIG_GAP, 119.0);
        assert_eq!(BLOCK_HEIGHT, 361.0);
    }
}
