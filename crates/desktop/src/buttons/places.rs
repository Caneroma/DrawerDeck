//! The deck's grid as the window draws it: the things of the open deck where
//! the host's rules put them (`deck_host::macros::places`), the Add place, the
//! free places around them, and the cells in points. Pure.

use deck_host::macros::places::{Place, Thing, arrange};

use super::model::{CELL_GAP, CELL_HEIGHT, Cell};

/// What stands where in the grid as it is drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cells {
    /// The place and the width of each button, in the file's order.
    pub places: Vec<Place>,
    pub spans: Vec<usize>,
    /// Where the next new button goes.
    pub add: Place,
    pub columns: usize,
    /// The rows drawn: one empty row is always there under the last one.
    pub rows: u32,
}

/// Where a new button of one place would go among `things`.
fn next_of(things: &[Thing], columns: usize) -> Place {
    let mut with_new = things.to_vec();
    with_new.push(Thing {
        span: 1,
        stored: None,
    });
    arrange(&with_new, columns)
        .last()
        .copied()
        .unwrap_or_default()
}

impl Cells {
    pub fn of(things: &[Thing], columns: usize) -> Self {
        Self::at(
            arrange(things, columns),
            things.iter().map(|thing| thing.span).collect(),
            next_of(things, columns),
            columns,
        )
    }

    /// The grid with its things at `places`, as they are while one is dragged.
    pub fn at(places: Vec<Place>, spans: Vec<usize>, add: Place, columns: usize) -> Self {
        let last = places.iter().map(|place| place.row).max();
        // Under the last button one empty row; without a button the row of Add and one more.
        let rows = last.map_or(0, |row| row + 1).max(add.row + 1) + u32::from(last.is_some());
        Self {
            rows: rows.max(2),
            places,
            spans,
            add,
            columns,
        }
    }

    /// The button that covers `place`.
    pub fn thing_at(&self, place: Place) -> Option<usize> {
        self.places.iter().zip(&self.spans).position(|(at, &span)| {
            at.row == place.row
                && at.column <= place.column
                && place.column < at.column + span as u32
        })
    }

    /// Every place without a button, row by row, the Add place left out.
    pub fn free(&self) -> Vec<Place> {
        (0..self.rows)
            .flat_map(|row| (0..self.columns as u32).map(move |column| Place::new(row, column)))
            .filter(|place| *place != self.add && self.thing_at(*place).is_none())
            .collect()
    }

    /// The button that comes first (or last) as the grid is read.
    pub fn first_read(&self) -> Option<usize> {
        (0..self.places.len()).min_by_key(|&index| self.places[index])
    }

    pub fn last_read(&self) -> Option<usize> {
        (0..self.places.len()).max_by_key(|&index| self.places[index])
    }
}

/// The width of one place of a grid `width` points wide.
pub fn column_width(columns: usize, width: f32) -> f32 {
    let columns = columns.max(1) as f32;
    ((width - (columns - 1.0) * CELL_GAP) / columns).max(0.0)
}

/// The rectangle of something of `span` at `place`: the gaps between its places
/// are part of its width.
pub fn cell(place: Place, span: usize, columns: usize, width: f32) -> Cell {
    let one = column_width(columns, width);
    let span = span.clamp(1, columns.max(1)) as f32;
    Cell {
        x: place.column as f32 * (one + CELL_GAP),
        y: place.row as f32 * (CELL_HEIGHT + CELL_GAP),
        w: span * one + (span - 1.0) * CELL_GAP,
        h: CELL_HEIGHT,
    }
}

/// The place under the point `x`, `y` of the grid.
pub fn place_under(x: f32, y: f32, columns: usize, width: f32) -> Place {
    let columns = columns.max(1);
    let one = column_width(columns, width);
    let column = (x / (one + CELL_GAP)).floor().max(0.0) as u32;
    let row = (y / (CELL_HEIGHT + CELL_GAP)).floor().max(0.0) as u32;
    Place::new(row, column.min(columns as u32 - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(span: usize, stored: Option<Place>) -> Thing {
        Thing { span, stored }
    }

    #[test]
    fn one_empty_row_is_under_the_last_button_and_add_is_where_a_new_one_goes() {
        let flow = Cells::of(&[thing(1, None), thing(2, None), thing(2, None)], 3);
        // The second wheel starts the next row; a new button goes after it.
        assert_eq!(flow.add, Place::new(1, 2));
        assert_eq!(flow.rows, 3);
        let gaps = Cells::of(&[thing(1, Some(Place::new(2, 1)))], 3);
        assert_eq!(gaps.add, Place::new(0, 0));
        assert_eq!(gaps.rows, 4);
        assert_eq!(gaps.free().len(), 4 * 3 - 2);
        assert_eq!(Cells::of(&[], 4).rows, 2);
    }

    #[test]
    fn a_wide_cell_covers_its_places_and_the_gaps_between_them() {
        let one = column_width(3, 324.0);
        assert_eq!(one, 100.0);
        let wide = cell(Place::new(1, 1), 2, 3, 324.0);
        assert_eq!((wide.x, wide.y, wide.w), (112.0, 102.0, 212.0));
        assert_eq!(place_under(230.0, 110.0, 3, 324.0), Place::new(1, 2));
        assert_eq!(place_under(-5.0, -5.0, 3, 324.0), Place::new(0, 0));
    }
}
