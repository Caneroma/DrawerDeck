use super::*;
use eframe::egui::{pos2, vec2};

fn stop(name: &str, x: f32, y: f32) -> Stop {
    Stop {
        id: Id::NULL.with(name),
        rect: Rect::from_min_size(pos2(x, y), vec2(100.0, 60.0)),
    }
}

fn id(name: &str) -> Id {
    Id::NULL.with(name)
}

/// Two cards side by side, one under the first, and a tile far to the right.
fn grid() -> Vec<Stop> {
    vec![
        stop("field", 0.0, 0.0),
        stop("a", 0.0, 100.0),
        stop("b", 120.0, 100.0),
        stop("c", 0.0, 220.0),
        stop("d", 120.0, 220.0),
    ]
}

#[test]
fn right_goes_to_the_stop_that_lies_on_the_same_row() {
    assert_eq!(nearest(&grid(), id("a"), Dir::Right), Some(id("b")));
}

#[test]
fn down_goes_to_the_stop_that_lies_below_by_where_it_is() {
    assert_eq!(nearest(&grid(), id("a"), Dir::Down), Some(id("c")));
    assert_eq!(nearest(&grid(), id("b"), Dir::Down), Some(id("d")));
}

#[test]
fn up_from_the_top_row_has_no_stop_above_so_the_field_takes_it_by_the_caller() {
    assert_eq!(nearest(&grid(), id("a"), Dir::Up), Some(id("field")));
    assert_eq!(nearest(&grid(), id("b"), Dir::Right), None);
}

#[test]
fn an_arrow_from_the_last_stop_that_lies_nowhere_finds_nothing() {
    assert_eq!(nearest(&grid(), id("d"), Dir::Right), None);
    assert_eq!(nearest(&grid(), id("d"), Dir::Down), None);
}

#[test]
fn a_stop_that_is_not_drawn_has_no_neighbour() {
    assert_eq!(nearest(&grid(), id("missing"), Dir::Down), None);
}

#[test]
fn a_stop_off_to_the_side_costs_more_than_one_straight_on() {
    let stops = vec![
        stop("here", 200.0, 100.0),
        stop("far_side", 0.0, 180.0),
        stop("straight", 200.0, 180.0),
    ];
    assert_eq!(nearest(&stops, id("here"), Dir::Down), Some(id("straight")));
}

#[test]
fn tab_goes_through_the_stops_in_order_and_wraps_both_ways() {
    let stops = grid();
    assert_eq!(tab_to(&stops, None, false), Some(id("field")));
    assert_eq!(tab_to(&stops, Some(id("field")), false), Some(id("a")));
    assert_eq!(tab_to(&stops, Some(id("d")), false), Some(id("field")));
    assert_eq!(tab_to(&stops, None, true), Some(id("d")));
    assert_eq!(tab_to(&stops, Some(id("a")), true), Some(id("field")));
    assert_eq!(tab_to(&[], None, false), None);
}

#[test]
fn the_stops_steered_by_are_the_ones_of_the_frame_before() {
    let ctx = Context::default();
    begin_frame(&ctx);
    register(
        &ctx,
        id("a"),
        Rect::from_min_size(pos2(0.0, 0.0), vec2(10.0, 10.0)),
    );
    assert!(
        last(&ctx).is_empty(),
        "this frame's stops are not steered by yet"
    );
    begin_frame(&ctx);
    assert_eq!(last(&ctx).len(), 1);
    assert_eq!(last(&ctx)[0].id, id("a"));
}

/// A grid of pictures: `columns` cells in a row, 52px high with 9px gaps, from `top`.
fn picture_grid(columns: usize, rows: usize, top: f32) -> Vec<Stop> {
    let mut stops = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            stops.push(Stop {
                id: Id::NULL.with(("pic", row * columns + column)),
                rect: Rect::from_min_size(
                    pos2(column as f32 * 61.0, top + row as f32 * 61.0),
                    vec2(52.0, 52.0),
                ),
            });
        }
    }
    stops
}

#[test]
fn the_arrows_go_through_the_pictures_of_a_grid_along_its_rows_and_columns() {
    let grid = picture_grid(9, 3, 40.0);
    let pic = |at: usize| Id::NULL.with(("pic", at));
    assert_eq!(nearest(&grid, pic(0), Dir::Right), Some(pic(1)));
    assert_eq!(nearest(&grid, pic(1), Dir::Left), Some(pic(0)));
    assert_eq!(nearest(&grid, pic(0), Dir::Down), Some(pic(9)));
    assert_eq!(nearest(&grid, pic(9), Dir::Up), Some(pic(0)));
    assert_eq!(
        nearest(&grid, pic(0), Dir::Left),
        None,
        "the first of a row"
    );
    assert_eq!(
        nearest(&grid, pic(8), Dir::Right),
        None,
        "the last of a row"
    );
    assert_eq!(nearest(&grid, pic(4), Dir::Down), Some(pic(13)));
}

#[test]
fn the_arrows_go_along_the_seven_colours_and_down_into_the_options() {
    let mut stops: Vec<Stop> = (0..7)
        .map(|index| Stop {
            id: Id::NULL.with(("swatch", index)),
            rect: Rect::from_min_size(pos2(index as f32 * 57.0, 300.0), vec2(48.0, 40.0)),
        })
        .collect();
    stops.push(Stop {
        id: id("first-option"),
        rect: Rect::from_min_size(pos2(0.0, 380.0), vec2(400.0, 60.0)),
    });
    let swatch = |at: usize| Id::NULL.with(("swatch", at));
    assert_eq!(nearest(&stops, swatch(0), Dir::Right), Some(swatch(1)));
    assert_eq!(nearest(&stops, swatch(6), Dir::Left), Some(swatch(5)));
    assert_eq!(
        nearest(&stops, swatch(3), Dir::Down),
        Some(id("first-option"))
    );
    // Straight up from the middle of the options is the fourth swatch, the one in the middle.
    assert_eq!(
        nearest(&stops, id("first-option"), Dir::Up),
        Some(swatch(3))
    );
}

#[test]
fn the_arrows_go_down_the_options_and_their_switches_stand_at_the_right() {
    let options = [
        Stop {
            id: id("hold"),
            rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 60.0)),
        },
        Stop {
            id: id("ask"),
            rect: Rect::from_min_size(pos2(0.0, 69.0), vec2(400.0, 60.0)),
        },
    ];
    assert_eq!(nearest(&options, id("hold"), Dir::Down), Some(id("ask")));
    assert_eq!(nearest(&options, id("ask"), Dir::Up), Some(id("hold")));
    assert_eq!(nearest(&options, id("hold"), Dir::Right), None);
}

#[test]
fn a_plain_key_is_taken_and_a_key_with_a_modifier_is_left_to_the_page() {
    use eframe::egui::{Event, Key, Modifiers};
    let press = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    let mut events = vec![press(Key::Escape, ctrl), press(Key::Tab, alt)];
    assert!(
        !take_plain_key(&mut events, Key::Escape),
        "Ctrl + Esc is a chord"
    );
    assert!(
        !take_plain_key(&mut events, Key::Tab),
        "Alt + Tab is a chord"
    );
    assert_eq!(events.len(), 2, "neither is taken away");
    events.push(press(Key::Escape, Modifiers::NONE));
    assert!(take_plain_key(&mut events, Key::Escape));
    assert_eq!(events.len(), 2, "only the plain one is taken");
}
