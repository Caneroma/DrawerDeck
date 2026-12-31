//! "How do you want to use it?": the way a level is used, as cards in one column:
//! a wheel, a slider, or two buttons (only for the PC's volume, and not when a
//! stored level is changed). A press on a card makes the level's button at once
//! (`Step::Take`), or the two ordinary buttons of "Two buttons": the louder one is
//! the button made, and the quieter one waits beside it (`Way::also`).

use eframe::egui::{Id, Rect, Ui, pos2};

use super::level::{self, How, Pick};
use super::parts::{self, Card, Label, row, scrolled};
use super::results;
use super::sheet::Step;
use super::{Made, Way};
use crate::buttons::choices::Choice;
use deck_host::macros::level::LevelHow;

pub const TITLE: &str = "How do you want to use it?";
const LINE: &str = "You can change this later.";
const CARD_HEIGHT: f32 = 104.0;
const CARD_GAP: f32 = 14.0;
const LINE_BELOW_TITLE: f32 = 6.0;
const LINE_TO_CARDS: f32 = 16.0;

/// Shows the page in `ask`, above `foot`. Returns the step of a press on a card.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, pick: &Pick) -> Step {
    let title = parts::title(ui, ask, TITLE);
    let line_at = pos2(ask.left(), ask.top() + title + LINE_BELOW_TITLE);
    let painter = ui.painter().clone();
    let line = parts::quiet(&painter, line_at, LINE, ask.width());
    let body = Rect::from_min_max(
        pos2(ask.left(), line_at.y + line + LINE_TO_CARDS),
        pos2(ask.right(), foot.top() - 8.0 - parts::ROOM),
    );
    let hows = level::hows(pick.of, way.change.is_some());
    scrolled(ui, body, |ui| {
        let mut step = Step::Stay;
        for how in hows {
            let (title, line, picture) = level::card(how);
            let cells = row(ui, 1, CARD_HEIGHT, CARD_GAP);
            let words = Label {
                title,
                line: Some(line),
                key: now(way, pick, how).then_some("Now"),
            };
            let id = Id::NULL.with(("way-use", title));
            if parts::card(ui, cells[0], id, picture, pick.colour, &words, Card::Big) {
                step = take(way, pick, how);
            }
            ui.add_space(CARD_GAP);
        }
        step
    })
}

/// Whether the stored level button being changed is used this way now.
fn now(way: &Way, pick: &Pick, how: How) -> bool {
    way.change.as_ref().is_some_and(|change| {
        super::sound::is_now(&super::sound::Answer::Level(pick.clone(), how), change)
    })
}

/// What a press on `how` makes: the level's button, or the two ordinary buttons.
pub(super) fn take(way: &mut Way, pick: &Pick, how: How) -> Step {
    match how {
        How::Wheel => Step::Take(
            Choice::Level,
            Box::new(level::form_of(pick, LevelHow::Wheel)),
        ),
        How::Slider => Step::Take(
            Choice::Level,
            Box::new(level::form_of(pick, LevelHow::Slider)),
        ),
        How::Two => {
            way.also = Some(Made::new(Choice::Volume, results::thing_form("Quieter")));
            Step::Take(Choice::Volume, Box::new(results::thing_form("Louder")))
        }
    }
}
