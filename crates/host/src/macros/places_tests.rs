//! The rules of the grid: filling in order until something is moved, keeping
//! places and gaps, never an overlap, and where a moved thing and what stood
//! there go.

use super::*;
use crate::macros::MacroRegistry;

fn at(row: u32, column: u32) -> Place {
    Place::new(row, column)
}

fn thing(span: usize, stored: Option<Place>) -> Thing {
    Thing { span, stored }
}

fn loose(spans: &[usize]) -> Vec<Thing> {
    spans.iter().map(|&span| thing(span, None)).collect()
}

#[test]
fn a_grid_nothing_was_moved_in_fills_itself_in_order() {
    // Three buttons, a wheel that does not fit the rest of its row, a button.
    let places = arrange(&loose(&[1, 1, 1, 1, 2, 2, 1]), 3);
    assert_eq!(
        places,
        [
            at(0, 0),
            at(0, 1),
            at(0, 2),
            at(1, 0),
            at(1, 1),
            at(2, 0),
            at(2, 2)
        ]
    );
}

#[test]
fn stored_places_keep_their_gaps_and_a_thing_without_one_gets_the_first_free() {
    let things = [
        thing(1, Some(at(3, 2))),
        thing(1, Some(at(0, 1))),
        thing(2, None),
        thing(1, None),
    ];
    assert_eq!(
        arrange(&things, 3),
        [at(3, 2), at(0, 1), at(1, 0), at(0, 0)]
    );
}

#[test]
fn a_place_that_cannot_be_taken_goes_after_the_last_thing_of_its_row() {
    // Taken already, past the row, and past the last row.
    let things = [
        thing(1, Some(at(1, 0))),
        thing(1, Some(at(1, 0))),
        thing(2, Some(at(2, 2))),
        thing(1, Some(at(100, 0))),
    ];
    assert_eq!(
        arrange(&things, 3),
        [at(1, 0), at(1, 1), at(2, 0), at(0, 0)]
    );
    // Nothing is free in the row any more: anywhere after.
    let full = [
        thing(2, Some(at(0, 0))),
        thing(1, Some(at(0, 2))),
        thing(1, Some(at(0, 1))),
    ];
    assert_eq!(arrange(&full, 3), [at(0, 0), at(0, 2), at(1, 0)]);
}

/// A plain generator of numbers, so that the decks are the same on every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }
}

fn assert_apart(spans: &[usize], places: &[Place], columns: usize, what: &str) {
    assert_eq!(spans.len(), places.len(), "nothing is lost: {what}");
    let mut seen = HashSet::new();
    for (span, place) in spans.iter().zip(places) {
        let span = (*span).clamp(1, columns);
        assert!(
            place.column as usize + span <= columns,
            "in its row: {what}"
        );
        for column in place.column..place.column + span as u32 {
            assert!(seen.insert((place.row, column)), "two overlap: {what}");
        }
    }
}

#[test]
fn over_random_decks_nothing_ever_overlaps_or_is_lost() {
    let mut numbers = Numbers(7);
    for _ in 0..4000 {
        let columns = 3 + numbers.below(2) as usize;
        let count = 1 + numbers.below(14) as usize;
        let things: Vec<Thing> = (0..count)
            .map(|_| {
                let span = 1 + numbers.below(4) as usize;
                let stored = (numbers.below(4) > 0)
                    .then(|| at(numbers.below(6) as u32, numbers.below(5) as u32));
                thing(span, stored)
            })
            .collect();
        let spans: Vec<usize> = things.iter().map(|t| t.span).collect();
        let places = arrange(&things, columns);
        assert_apart(&spans, &places, columns, &format!("{things:?}"));
        let moved = numbers.below(count as u64) as usize;
        let to = at(numbers.below(7) as u32, numbers.below(5) as u32);
        let after = dropped(&spans, &places, moved, to, columns);
        assert_apart(
            &spans,
            &after,
            columns,
            &format!("{places:?} {moved} {to:?}"),
        );
        let rows = numbers.below(3) as i32 - 1;
        let across = if rows == 0 { 1 } else { 0 };
        for across in [across, -across] {
            if let Some(after) = stepped(&spans, &places, moved, rows, across, columns) {
                assert_apart(&spans, &after, columns, &format!("{places:?} step {moved}"));
            }
        }
    }
}

#[test]
fn a_dropped_thing_gets_the_place_and_what_stood_there_goes_after_it() {
    let places = [at(0, 0), at(0, 1), at(0, 2)];
    let spans = [1, 1, 1];
    // Onto a free place far below: the others stay.
    assert_eq!(
        dropped(&spans, &places, 0, at(4, 2), 3),
        [at(4, 2), at(0, 1), at(0, 2)]
    );
    // Onto the second: that one goes to the first free place after it.
    assert_eq!(
        dropped(&spans, &places, 0, at(0, 1), 3),
        [at(0, 1), at(1, 0), at(0, 2)]
    );
}

#[test]
fn a_two_wide_thing_let_go_in_the_last_column_moves_one_to_the_left() {
    assert_eq!(landing(at(1, 2), 2, 3), at(1, 1));
    assert_eq!(landing(at(200, 0), 1, 3), at(LAST_ROW, 0));
    let after = dropped(&[2, 1], &[at(0, 0), at(1, 2)], 0, at(1, 2), 3);
    assert_eq!(after, [at(1, 1), at(2, 0)]);
}

#[test]
fn one_step_changes_sides_with_a_neighbour_and_goes_into_gaps() {
    let spans = [1, 2, 1];
    let places = [at(0, 0), at(0, 1), at(1, 0)];
    assert_eq!(
        stepped(&spans, &places, 0, 0, 1, 3),
        Some(vec![at(0, 2), at(0, 0), at(1, 0)])
    );
    // Back again from the other side.
    assert_eq!(
        stepped(&spans, &[at(0, 2), at(0, 0), at(1, 0)], 0, 0, -1, 3),
        Some(vec![at(0, 0), at(0, 1), at(1, 0)])
    );
    // Down onto one of its width: they change places; into a gap: it just goes.
    assert_eq!(
        stepped(&spans, &places, 0, 1, 0, 3),
        Some(vec![at(1, 0), at(0, 1), at(0, 0)])
    );
    assert_eq!(
        stepped(&spans, &places, 2, 0, 1, 3),
        Some(vec![at(0, 0), at(0, 1), at(1, 1)])
    );
    assert_eq!(stepped(&spans, &places, 0, -1, 0, 3), None);
    assert_eq!(stepped(&spans, &places, 0, 0, -1, 3), None);
    assert_eq!(
        stepped(&spans, &places, 1, 0, 1, 3),
        None,
        "it would leave the row"
    );
}

const DECK: &str = "[[macros]]\nid = \"wheel\"\nlabel = \"Wheel\"\ngroup = \"One\"\nkind = \"level\"\n[macros.level]\nof = \"pc\"\nhow = \"wheel\"\n\n\
[[macros]]\nid = \"app\"\nlabel = \"App\"\ngroup = \"One\"\ncommand = \"app\"\n[macros.place]\nphone = [2, 1]\n\n\
[[macros]]\nid = \"other\"\nlabel = \"Other\"\ngroup = \"Two\"\ncommand = \"app\"\n";

#[test]
fn places_are_read_from_the_file_and_written_back() {
    let registry = MacroRegistry::from_toml(DECK).expect("valid");
    let app = &registry.macros()[1];
    assert_eq!(app.place.phone, Some(at(2, 1)));
    assert_eq!(app.place.tablet, None);
    assert!(registry.macros()[0].place.is_empty());
    let written = crate::macros::writer::write_definitions(registry.macros());
    assert!(
        written.contains("[macros.place]\nphone = [2, 1]\n"),
        "{written}"
    );
    let again = MacroRegistry::from_toml(&written).expect("read back");
    assert_eq!(again.macros(), registry.macros());
}

#[test]
fn a_place_that_is_not_a_row_and_a_column_is_refused() {
    for bad in [
        "phone = [1]",
        "phone = [-1, 0]",
        "tablet = \"0 1\"",
        "desk = [0, 0]",
    ] {
        let text = format!(
            "[[macros]]\nid = \"a\"\nlabel = \"A\"\ncommand = \"app\"\n[macros.place]\n{bad}\n"
        );
        assert!(MacroRegistry::from_toml(&text).is_err(), "{bad}");
    }
}

/// The devices are told places only for a deck arranged by hand, and only in
/// the grid it was arranged in; a wheel there takes two places.
#[test]
fn only_an_arranged_grid_of_a_deck_is_told() {
    let told = MacroRegistry::from_toml(DECK).expect("valid").metadata();
    let phone: Vec<Option<(u32, u32)>> = told
        .iter()
        .map(|m| m.phone_place.map(|p| (p.row, p.column)))
        .collect();
    assert_eq!(phone, [Some((0, 0)), Some((2, 1)), None]);
    assert!(told.iter().all(|m| m.tablet_place.is_none()));
}

/// Undo gives a button its old place back while it is free, and a copy never
/// takes the place of what it copies.
#[test]
fn a_restored_button_keeps_its_place_only_while_it_is_free() {
    let registry = MacroRegistry::from_toml(DECK).expect("valid");
    let others = &registry.macros()[1..];
    let mut back = registry.macros()[0].clone();
    back.group = "One".into();
    back.place.phone = Some(at(0, 0));
    keep_where_free(&mut back, others);
    assert_eq!(back.place.phone, Some(at(0, 0)));
    // The app stands at row 2, column 1: a two-wide wheel over it is moved.
    back.place.phone = Some(at(2, 0));
    keep_where_free(&mut back, others);
    assert_eq!(back.place.phone, None);
}

/// A place written by hand outside the grid counts as none when the button comes back.
#[test]
fn a_restored_place_outside_the_grid_counts_as_none() {
    let registry = MacroRegistry::from_toml(DECK).expect("valid");
    let others = &registry.macros()[1..];
    let mut back = registry.macros()[0].clone();
    back.group = "One".into();
    for outside in [at(2, u32::MAX), at(0, u32::MAX), at(u32::MAX, 0), at(0, 2)] {
        back.place.phone = Some(outside);
        keep_where_free(&mut back, others);
        assert_eq!(back.place.phone, None, "{outside:?}");
    }
}
