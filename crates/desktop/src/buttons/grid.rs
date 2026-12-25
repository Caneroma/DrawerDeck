//! Where the arrow keys go among the entries of a window: tiles, programs,
//! pictures. The entries stand in rows from left to right, in groups that may
//! stand side by side.

use eframe::egui::{Key, Rect};

/// The entry the choice goes to from `at` with `key`. Left and right go
/// through the entries in their order; up and down go to the entry of the next
/// row that is closest sideways. Any other key stays.
pub fn neighbour(entries: &[Rect], at: usize, key: Key) -> usize {
    let Some(last) = entries.len().checked_sub(1) else {
        return 0;
    };
    let at = at.min(last);
    let from = entries[at].center();
    let down = match key {
        Key::ArrowLeft => return at.saturating_sub(1),
        Key::ArrowRight => return (at + 1).min(last),
        Key::ArrowDown => 1.0,
        Key::ArrowUp => -1.0,
        _ => return at,
    };
    // How far down, or up, a row is: the next row is the nearest one.
    let rows = |rect: &Rect| (rect.center().y - from.y) * down;
    let next = entries
        .iter()
        .map(rows)
        .filter(|far| *far > 1.0)
        .fold(f32::INFINITY, f32::min);
    entries
        .iter()
        .enumerate()
        .filter(|(_, rect)| (rows(rect) - next).abs() <= 1.0)
        .min_by(|(_, a), (_, b)| {
            let off = |r: &Rect| (r.center().x - from.x).abs();
            off(a).total_cmp(&off(b))
        })
        .map_or(at, |(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    /// Two groups of three tiles side by side, then a row of three wide ones
    /// with one below, then one button under everything at the right.
    fn tiles() -> Vec<Rect> {
        let at = |x: f32, y: f32, w: f32| Rect::from_min_size(pos2(x, y), vec2(w, 56.0));
        let mut all = vec![];
        for x in [0.0, 70.0, 140.0, 230.0, 300.0, 370.0] {
            all.push(at(x, 0.0, 60.0));
        }
        for x in [0.0, 148.0, 296.0] {
            all.push(at(x, 100.0, 136.0));
        }
        all.push(at(0.0, 166.0, 136.0));
        all.push(at(340.0, 300.0, 90.0));
        all
    }

    #[test]
    fn left_and_right_go_through_the_entries_and_stop_at_the_ends() {
        let tiles = tiles();
        assert_eq!(neighbour(&tiles, 0, Key::ArrowRight), 1);
        assert_eq!(
            neighbour(&tiles, 2, Key::ArrowRight),
            3,
            "into the next group"
        );
        assert_eq!(neighbour(&tiles, 6, Key::ArrowLeft), 5);
        assert_eq!(neighbour(&tiles, 0, Key::ArrowLeft), 0);
        assert_eq!(neighbour(&tiles, 10, Key::ArrowRight), 10);
    }

    #[test]
    fn up_and_down_go_to_the_closest_entry_of_the_next_row() {
        let tiles = tiles();
        assert_eq!(neighbour(&tiles, 0, Key::ArrowDown), 6);
        assert_eq!(neighbour(&tiles, 4, Key::ArrowDown), 8);
        assert_eq!(neighbour(&tiles, 6, Key::ArrowDown), 9);
        assert_eq!(
            neighbour(&tiles, 8, Key::ArrowDown),
            9,
            "the only one of its row"
        );
        assert_eq!(neighbour(&tiles, 9, Key::ArrowDown), 10);
        assert_eq!(neighbour(&tiles, 10, Key::ArrowUp), 9);
        assert_eq!(neighbour(&tiles, 8, Key::ArrowUp), 4);
        assert_eq!(neighbour(&tiles, 1, Key::ArrowUp), 1, "the first row stays");
        assert_eq!(neighbour(&tiles, 10, Key::ArrowDown), 10);
    }

    #[test]
    fn a_place_past_the_end_and_no_entries_at_all_do_no_harm() {
        assert_eq!(neighbour(&[], 0, Key::ArrowDown), 0);
        assert_eq!(neighbour(&tiles(), 99, Key::ArrowDown), 10);
        assert_eq!(neighbour(&tiles(), 3, Key::Home), 3);
    }
}
