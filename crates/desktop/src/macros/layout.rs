//! Layout decisions for the Macros section: when the list and the editor sit
//! side by side, how many symbols fit a row of the icon grid, and how tall the
//! script editor is. Pure functions, so the breakpoints are tested without a window.

/// Width of one cell in the icon grid, including its gap.
const ICON_CELL_PX: f32 = 44.0;
const MIN_ICON_COLUMNS: usize = 4;
const MAX_ICON_COLUMNS: usize = 8;
/// Visible lines of the script editor. The brief asks for at least 12.
pub const SCRIPT_EDITOR_ROWS: usize = 12;

/// Symbols per row of the icon grid for a grid `width` pixels wide.
pub fn icon_columns(width: f32) -> usize {
    ((width / ICON_CELL_PX).floor().max(0.0) as usize).clamp(MIN_ICON_COLUMNS, MAX_ICON_COLUMNS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_grid_has_between_four_and_eight_columns() {
        assert_eq!(icon_columns(0.0), 4);
        assert_eq!(icon_columns(180.0), 4);
        assert_eq!(icon_columns(260.0), 5);
        assert_eq!(icon_columns(352.0), 8);
        assert_eq!(icon_columns(2000.0), 8);
        assert_eq!(icon_columns(-10.0), 4);
    }

    #[test]
    fn script_editor_shows_at_least_twelve_lines() {
        assert_eq!(SCRIPT_EDITOR_ROWS, 12);
    }
}
