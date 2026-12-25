//! The icon's menu as plain data: its rows, their words and what a click on one asks for.

use super::Signal;

/// The root of the menu, and its rows from the top.
pub const ROOT: i32 = 0;
pub const DEVICES: i32 = 1;
pub const LINE: i32 = 2;
pub const OPEN: i32 = 3;
pub const QUIT: i32 = 4;

/// The rows under the root, from the top.
pub const ROWS: [i32; 4] = [DEVICES, LINE, OPEN, QUIT];

/// What one row is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// Words that only say something: soft, and a click does nothing.
    Said(String),
    Line,
    Action(&'static str),
}

/// The first row's words for the number of devices with a connection open.
pub fn devices_line(count: usize) -> String {
    match count {
        0 => "No device connected".to_string(),
        1 => "1 device connected".to_string(),
        many => format!("{many} devices connected"),
    }
}

/// The row `id` with `devices` connected; `None` when the menu has no such row.
pub fn row(id: i32, devices: usize) -> Option<Row> {
    match id {
        DEVICES => Some(Row::Said(devices_line(devices))),
        LINE => Some(Row::Line),
        OPEN => Some(Row::Action("Open DrawerDeck")),
        QUIT => Some(Row::Action("Quit")),
        _ => None,
    }
}

/// What a click on the row `id` asks of the app.
pub fn clicked(id: i32) -> Option<Signal> {
    match id {
        OPEN => Some(Signal::Open),
        QUIT => Some(Signal::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_row_counts_the_connected_devices() {
        assert_eq!(devices_line(0), "No device connected");
        assert_eq!(devices_line(1), "1 device connected");
        assert_eq!(devices_line(2), "2 devices connected");
        assert_eq!(devices_line(11), "11 devices connected");
    }

    #[test]
    fn the_menu_is_the_count_a_line_open_and_quit() {
        let rows: Vec<Row> = ROWS.iter().filter_map(|&id| row(id, 2)).collect();
        assert_eq!(
            rows,
            [
                Row::Said("2 devices connected".to_string()),
                Row::Line,
                Row::Action("Open DrawerDeck"),
                Row::Action("Quit"),
            ]
        );
        assert_eq!(row(ROOT, 0), None);
        assert_eq!(row(5, 0), None);
    }

    #[test]
    fn only_open_and_quit_ask_for_something() {
        assert_eq!(clicked(OPEN), Some(Signal::Open));
        assert_eq!(clicked(QUIT), Some(Signal::Quit));
        for id in [ROOT, DEVICES, LINE, 5, -1] {
            assert_eq!(clicked(id), None, "{id}");
        }
    }
}
