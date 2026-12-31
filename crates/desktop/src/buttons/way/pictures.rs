//! "Choose a picture": the whole library of pictures in the sheet, nine in a
//! row, with a search over its words (`picture_find`). The one the button has is
//! lit in its colour. A choice goes back to the last page, where it was opened.
//! Only the pictures on the screen are drawn, so a scroll through all of them
//! stays at the screen's speed.

use std::cell::RefCell;
use std::rc::Rc;

use eframe::egui::{self, Id, Rect, Sense, Ui, pos2, vec2};

use super::Way;
use super::last::TITLE_PICTURES;
use super::made;
use super::nav;
use super::parts::{self, CARD_FACE, CARD_HOVER, CARD_SIDE, ROOM, scrolled};
use super::picture_find;
use super::sheet::Step;
use crate::buttons::deck::tint_of;
use crate::look::colors::{INK, SOFT, TEXT};
use crate::look::fonts;
use crate::look::key;

const COLUMNS: usize = 9;
const CELL_GAP: f32 = 9.0;
const CELL_HEIGHT: f32 = 52.0;
const LIP: f32 = 3.0;
const PICTURE: f32 = 26.0;
const TITLE_SIZE: f32 = 27.0;
const TITLE_SIDE: f32 = 60.0;
const FIELD_HEIGHT: f32 = 50.0;
const HINT: &str = "Search a picture: game, light, chat ...";
const LINE_SIZE: f32 = 16.0;
/// From the title to the line under it.
const LINE_LIFT: f32 = 6.0;
/// From the line under the title to the search field, and from the field to the pictures: 19px.
const FIELD_LIFT: f32 = 19.0;

/// The line under the title: how many pictures there are to choose from.
fn count_line() -> String {
    let count = crate::look::icons::LIBRARY.len().to_string();
    let mut grouped = String::new();
    for (index, digit) in count.chars().enumerate() {
        if index > 0 && (count.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{grouped} pictures. Search them, or look through all of them.")
}

/// The pictures a query found, shared so that a search is not copied each frame.
type Found = Rc<Vec<&'static str>>;

thread_local! {
    /// The last search: the query and the pictures it found. The page asks every
    /// frame, and the same query finds the same pictures.
    static LAST: RefCell<Option<(String, Found)>> = const { RefCell::new(None) };
}

/// The pictures a query finds, kept while the query stays the same.
fn found(query: &str) -> Found {
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        if let Some((kept, names)) = last.as_ref()
            && kept == query
        {
            return names.clone();
        }
        let names = Rc::new(picture_find::search(query));
        *last = Some((query.to_owned(), names.clone()));
        names
    })
}

/// The id of the search field of the pictures.
pub fn field_id() -> Id {
    Id::NULL.with("way-picture-search")
}

/// Shows the page in `ask` with its title and search, and the pictures in the
/// room above `foot`. Returns what a press means; a picture chosen goes back.
pub fn show(ui: &mut Ui, ask: Rect, foot: Rect, way: &mut Way, enter: bool) -> Step {
    let Some(made) = way.made.clone() else {
        return Step::Stay;
    };
    let painter = ui.painter().clone();
    let title = painter.layout(
        TITLE_PICTURES.to_owned(),
        fonts::medium(TITLE_SIZE),
        TEXT,
        ask.width() - TITLE_SIDE,
    );
    let title_height = title.size().y;
    painter.galley(ask.left_top(), title, TEXT);
    let line = painter.layout(
        count_line(),
        fonts::text(LINE_SIZE),
        SOFT,
        ask.width() - TITLE_SIDE,
    );
    let line_top = ask.top() + title_height + LINE_LIFT;
    let line_height = line.size().y;
    painter.galley(pos2(ask.left(), line_top), line, SOFT);
    let field_id = field_id();
    let field_at = Rect::from_min_size(
        pos2(ask.left(), line_top + line_height + FIELD_LIFT),
        vec2(ask.width(), FIELD_HEIGHT),
    );
    if std::mem::take(&mut way.focus_search) {
        ui.ctx().memory_mut(|memory| memory.request_focus(field_id));
    }
    parts::search(ui, field_at, &mut way.pictures, field_id, HINT);
    let names = found(way.pictures.query.trim());
    let list = Rect::from_min_max(
        pos2(ask.left(), field_at.bottom() + FIELD_LIFT),
        pos2(ask.right(), foot.top() - 8.0 - ROOM),
    );
    let now = made::picture_of_form(&made.form).to_string();
    let tint = tint_of(&made.form.colour);
    let mut chosen: Option<&'static str> = None;
    if names.is_empty() {
        painter.text(
            list.left_top(),
            egui::Align2::LEFT_TOP,
            "No picture for that. Try another word.",
            fonts::text(15.0),
            SOFT,
        );
    }
    let first = names.first().copied();
    scrolled(ui, list, |ui| {
        let width = list.width();
        let cell_width = (width - CELL_GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
        ui.spacing_mut().item_spacing = vec2(CELL_GAP, CELL_GAP);
        for line in names.chunks(COLUMNS) {
            ui.horizontal(|ui| {
                for name in line {
                    let id = Id::NULL.with(("way-picture", *name));
                    let (area, _) =
                        ui.allocate_exact_size(vec2(cell_width, CELL_HEIGHT), Sense::hover());
                    // Every picture is a stop of the keyboard, drawn or not.
                    nav::register(ui.ctx(), id, area);
                    if cell(ui, area, id, name, *name == now, tint) {
                        chosen = Some(*name);
                    }
                }
            });
        }
        Step::Stay
    });
    if enter && chosen.is_none() {
        chosen = first;
    }
    match chosen {
        // A stored button's picture is stored at once by the caller, and the sheet closes.
        Some(name) if way.change.is_some() => Step::Picture(name.to_string()),
        Some(name) => {
            if let Some(current) = way.made.as_mut() {
                current.form.icon = format!(":{name}");
                current.own_picture = true;
            }
            way.back();
            Step::Stay
        }
        None => Step::Stay,
    }
}

/// One picture of a grid, drawn in `area`: a face with its side under it, lit in
/// the button's colour when it is the one the button has. Returns true when it is
/// pressed. Only what is on the screen is drawn and takes the mouse.
pub(crate) fn cell(
    ui: &mut Ui,
    area: Rect,
    id: Id,
    name: &str,
    on: bool,
    tint: crate::look::colors::Tint,
) -> bool {
    if !ui.is_rect_visible(area) {
        return false;
    }
    let response = ui.interact(area, id, Sense::click());
    // The face is the cell; its side stands under it and takes no room in the grid.
    let face = area;
    let painter = ui.painter();
    let (fill, side, ink) = if on {
        (tint.bright, tint.deep, INK)
    } else if response.hovered() {
        (CARD_HOVER, CARD_SIDE, TEXT)
    } else {
        (CARD_FACE, CARD_SIDE, TEXT)
    };
    painter.rect_filled(face.translate(vec2(0.0, LIP)), key::corners(12.0), side);
    painter.rect_filled(face, key::corners(12.0), fill);
    if response.has_focus() {
        key::outline(painter, face, 12.0);
    }
    key::picture(painter, face.center(), name, PICTURE, ink);
    let words = name.replace('-', " ");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words.clone()));
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_searched_once_while_it_stays_the_same() {
        let first = found("lock");
        let again = found("lock");
        assert!(Rc::ptr_eq(&first, &again));
        assert!(first.contains(&"lock-simple"));
    }

    #[test]
    fn an_empty_query_offers_the_whole_library() {
        assert_eq!(found("").len(), crate::look::icons::LIBRARY.len());
    }

    #[test]
    fn nine_pictures_stand_in_a_row() {
        assert_eq!(COLUMNS, 9);
    }
}
