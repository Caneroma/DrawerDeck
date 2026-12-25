//! Where each button of a deck stands in its grid. A deck has two grids, the
//! phone's with 3 columns and the tablet's with 4, each with places of its own.
//! A button takes one place, a wheel and a slider two places next to each
//! other, one of a few one place for each output, at most the row. A grid in
//! which nothing was moved fills itself in order; once something is moved, each
//! thing keeps its place, and the gaps stay. In `macros.toml` the places are the
//! optional table `[macros.place]`, `phone = [row, column]` and
//! `tablet = [row, column]`, counted from 0. Used by the host and by the window.

use std::collections::HashSet;

use deck_protocol::GridPlace;
use toml::{Table, Value};

use super::MacroDefinition;
use super::registry::MacroKind;

/// The last row something can be put in.
pub const LAST_ROW: u32 = 99;

/// The two grids a deck is arranged in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grid {
    #[default]
    Phone,
    Tablet,
}

impl Grid {
    pub fn columns(self) -> usize {
        match self {
            Grid::Phone => 3,
            Grid::Tablet => 4,
        }
    }
}

/// A row and a column, from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    pub row: u32,
    pub column: u32,
}

impl Place {
    pub fn new(row: u32, column: u32) -> Self {
        Self { row, column }
    }

    fn wire(self) -> GridPlace {
        GridPlace {
            row: self.row,
            column: self.column,
        }
    }
}

/// The places a button was put in, one for each grid; none: it was not moved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub phone: Option<Place>,
    pub tablet: Option<Place>,
}

impl Placed {
    pub fn get(&self, grid: Grid) -> Option<Place> {
        match grid {
            Grid::Phone => self.phone,
            Grid::Tablet => self.tablet,
        }
    }

    pub fn set(&mut self, grid: Grid, place: Option<Place>) {
        match grid {
            Grid::Phone => self.phone = place,
            Grid::Tablet => self.tablet = place,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.phone.is_none() && self.tablet.is_none()
    }
}

/// One thing of a grid as it is placed: how many places it takes of its row, and
/// where it was put.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thing {
    pub span: usize,
    pub stored: Option<Place>,
}

/// How many places of a row a button takes in a grid of `columns`.
pub fn span_of(definition: &MacroDefinition, columns: usize) -> usize {
    let wanted = match definition.kind {
        MacroKind::Level => 2,
        MacroKind::Few => definition.few.as_ref().map_or(1, |few| few.outputs.len()),
        _ => 1,
    };
    wanted.clamp(1, columns.max(1))
}

/// The places taken of a grid.
#[derive(Default)]
struct Taken(HashSet<(u32, u32)>);

impl Taken {
    fn free(&self, at: Place, span: usize) -> bool {
        (at.column..at.column + span as u32).all(|column| !self.0.contains(&(at.row, column)))
    }

    fn take(&mut self, at: Place, span: usize) {
        for column in at.column..at.column + span as u32 {
            self.0.insert((at.row, column));
        }
    }

    /// The first free place for `span` from `from` on, row by row.
    fn first(&self, from: Place, span: usize, columns: usize) -> Place {
        let mut at = from;
        loop {
            if at.column as usize + span > columns {
                at = Place::new(at.row + 1, 0);
                continue;
            }
            if self.free(at, span) {
                return at;
            }
            at.column += 1;
        }
    }

    /// Where a row is free after the last thing in it.
    fn end_of(&self, row: u32) -> Place {
        let end = self
            .0
            .iter()
            .filter(|(of, _)| *of == row)
            .map(|(_, column)| column + 1)
            .max();
        Place::new(row, end.unwrap_or(0))
    }
}

/// The things of a grid in order, each after the one before it: one that does
/// not fit in the rest of a row starts the next, and what it leaves stays empty.
fn in_order(things: &[Thing], columns: usize) -> Vec<Place> {
    let mut next = Place::default();
    things
        .iter()
        .map(|thing| {
            let span = thing.span.clamp(1, columns);
            if next.column as usize + span > columns {
                next = Place::new(next.row + 1, 0);
            }
            let at = next;
            next.column += span as u32;
            at
        })
        .collect()
}

/// Whether something was moved in this grid.
pub fn arranged(things: &[Thing]) -> bool {
    things.iter().any(|thing| thing.stored.is_some())
}

/// The place of every thing of a grid of `columns`, in the order given (the
/// file's). Without a single stored place they fill in order. Else each stored
/// place is taken; one that overlaps one before it, does not fit its row or lies
/// past the last row goes to the first free place after the last thing of its
/// row, then anywhere after; a thing without a place gets the first free one.
/// Nothing is ever lost and nothing overlaps.
pub fn arrange(things: &[Thing], columns: usize) -> Vec<Place> {
    let columns = columns.max(1);
    if !arranged(things) {
        return in_order(things, columns);
    }
    let span = |thing: &Thing| thing.span.clamp(1, columns);
    let mut taken = Taken::default();
    let mut places: Vec<Option<Place>> = things
        .iter()
        .map(|thing| {
            let at = thing.stored?;
            let fits = at.row <= LAST_ROW
                && at.column as usize + span(thing) <= columns
                && taken.free(at, span(thing));
            fits.then(|| {
                taken.take(at, span(thing));
                at
            })
        })
        .collect();
    for (thing, place) in things.iter().zip(&mut places) {
        if place.is_some() {
            continue;
        }
        let from = match thing.stored {
            Some(at) if at.row <= LAST_ROW => taken.end_of(at.row),
            _ => Place::default(),
        };
        let at = taken.first(from, span(thing), columns);
        taken.take(at, span(thing));
        *place = Some(at);
    }
    places.into_iter().flatten().collect()
}

/// The first free place for something of `span` in a grid whose things stand
/// at `places` with `spans`.
pub fn first_free(spans: &[usize], places: &[Place], span: usize, columns: usize) -> Place {
    let columns = columns.max(1);
    let mut taken = Taken::default();
    for (at, span) in places.iter().zip(spans) {
        taken.take(*at, *span);
    }
    taken.first(Place::default(), span.clamp(1, columns), columns)
}

/// Where a thing of `span` lands when it is let go over `at`: a two-wide thing
/// that would leave the row moves to the left, and nothing goes past the last row.
pub fn landing(at: Place, span: usize, columns: usize) -> Place {
    let span = span.clamp(1, columns.max(1));
    let last_column = columns.max(1) - span;
    Place::new(at.row.min(LAST_ROW), at.column.min(last_column as u32))
}

fn overlaps(a: Place, a_span: usize, b: Place, b_span: usize) -> bool {
    a.row == b.row && a.column < b.column + b_span as u32 && b.column < a.column + a_span as u32
}

/// The places after the thing `moved` is let go at `to`: it gets the place, and
/// what stood there goes to the first free places after it.
pub fn dropped(
    spans: &[usize],
    places: &[Place],
    moved: usize,
    to: Place,
    columns: usize,
) -> Vec<Place> {
    let columns = columns.max(1);
    let span = |index: usize| spans[index].clamp(1, columns);
    let to = landing(to, span(moved), columns);
    let mut after = places.to_vec();
    after[moved] = to;
    let mut taken = Taken::default();
    taken.take(to, span(moved));
    let mut displaced = Vec::new();
    for (index, at) in places.iter().enumerate() {
        if index == moved {
            continue;
        }
        if overlaps(*at, span(index), to, span(moved)) {
            displaced.push(index);
        } else {
            taken.take(*at, span(index));
        }
    }
    displaced.sort_by_key(|&index| places[index]);
    let next = Place::new(to.row, to.column + span(moved) as u32);
    for index in displaced {
        let at = taken.first(next, span(index), columns);
        taken.take(at, span(index));
        after[index] = at;
    }
    after
}

/// The places after the thing `moved` goes one place left, right, up or down, as
/// `rows` and `columns_on` say. Beside a neighbour in its row the two change
/// sides; a thing of its own width above or below changes places with it; else
/// it is let go there (`dropped`). None at the edge of the grid.
pub fn stepped(
    spans: &[usize],
    places: &[Place],
    moved: usize,
    rows: i32,
    columns_on: i32,
    columns: usize,
) -> Option<Vec<Place>> {
    let columns = columns.max(1);
    let span = |index: usize| spans[index].clamp(1, columns);
    let from = places[moved];
    let row = from.row.checked_add_signed(rows)?;
    let column = from.column.checked_add_signed(columns_on)?;
    if row > LAST_ROW || column as usize + span(moved) > columns {
        return None;
    }
    let to = Place::new(row, column);
    let there: Vec<usize> = (0..places.len())
        .filter(|&index| index != moved && overlaps(places[index], span(index), to, span(moved)))
        .collect();
    if let [other] = there[..] {
        let at = places[other];
        let mut after = places.to_vec();
        // Side by side in a row: they change sides.
        if rows == 0 {
            let left = from.column.min(at.column);
            let (first, second) = if columns_on > 0 {
                (other, moved)
            } else {
                (moved, other)
            };
            after[first] = Place::new(row, left);
            after[second] = Place::new(row, left + span(first) as u32);
            return Some(after);
        }
        if span(other) == span(moved) && at == to {
            after[moved] = at;
            after[other] = from;
            return Some(after);
        }
    }
    Some(dropped(spans, places, moved, to, columns))
}

/// The things of a deck's grid, from its buttons in the file's order.
pub fn things<'a>(
    definitions: impl IntoIterator<Item = &'a MacroDefinition>,
    grid: Grid,
) -> Vec<Thing> {
    definitions
        .into_iter()
        .map(|definition| Thing {
            span: span_of(definition, grid.columns()),
            stored: definition.place.get(grid),
        })
        .collect()
}

/// A button that comes back to its deck keeps its place in a grid when nothing
/// of the deck stands there now; else the place is forgotten, as is one outside
/// the grid.
pub(super) fn keep_where_free(button: &mut MacroDefinition, others: &[MacroDefinition]) {
    for grid in [Grid::Phone, Grid::Tablet] {
        let Some(at) = button.place.get(grid) else {
            continue;
        };
        let span = span_of(button, grid.columns());
        if at.row > LAST_ROW || at.column as usize > grid.columns() - span {
            button.place.set(grid, None);
            continue;
        }
        let deck = things(others.iter().filter(|d| d.group == button.group), grid);
        if !arranged(&deck) {
            continue;
        }
        let taken = arrange(&deck, grid.columns())
            .into_iter()
            .zip(&deck)
            .any(|(place, thing)| overlaps(place, thing.span, at, span));
        if taken {
            button.place.set(grid, None);
        }
    }
}

/// Writes into what the devices are told the places of every deck that was
/// arranged by hand, for each grid it was arranged in. `told` is in the order of
/// `definitions`. A deck is the buttons of one group.
pub(super) fn tell(definitions: &[MacroDefinition], told: &mut [deck_protocol::Macro]) {
    let mut decks: Vec<&str> = Vec::new();
    for definition in definitions {
        let group = definition.group.as_str();
        if !decks.contains(&group) {
            decks.push(group);
        }
    }
    for deck in decks {
        let members: Vec<usize> = (0..definitions.len())
            .filter(|&index| definitions[index].group == deck)
            .collect();
        for grid in [Grid::Phone, Grid::Tablet] {
            let things = things(members.iter().map(|&index| &definitions[index]), grid);
            if !arranged(&things) {
                continue;
            }
            for (&index, at) in members.iter().zip(arrange(&things, grid.columns())) {
                let place = Some(at.wire());
                match grid {
                    Grid::Phone => told[index].phone_place = place,
                    Grid::Tablet => told[index].tablet_place = place,
                }
            }
        }
    }
}

/// The table `[macros.place]` as the file has it.
pub(super) fn parse(table: &Table) -> Result<Placed, String> {
    if let Some(key) = table
        .keys()
        .find(|key| !matches!(key.as_str(), "phone" | "tablet"))
    {
        return Err(format!("unknown field 'place.{key}'"));
    }
    let place = |key: &str| -> Result<Option<Place>, String> {
        let Some(value) = table.get(key) else {
            return Ok(None);
        };
        let number = |value: &Value| u32::try_from(value.as_integer()?).ok();
        match value.as_array().map(Vec::as_slice) {
            Some([row, column]) => number(row).zip(number(column)),
            _ => None,
        }
        .map(|(row, column)| Some(Place::new(row, column)))
        .ok_or_else(|| format!("field 'place.{key}' must be a row and a column, such as [0, 2]"))
    };
    Ok(Placed {
        phone: place("phone")?,
        tablet: place("tablet")?,
    })
}

/// The lines of the table, as the file writes them.
pub(super) fn lines(placed: &Placed) -> Vec<(&'static str, String)> {
    [("phone", placed.phone), ("tablet", placed.tablet)]
        .into_iter()
        .filter_map(|(key, place)| {
            let at = place?;
            Some((key, format!("[{}, {}]", at.row, at.column)))
        })
        .collect()
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
