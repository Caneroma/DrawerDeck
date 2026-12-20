//! Pure rules for the Pages section: column widths, which controls are enabled,
//! the symbol on each row, and how long the saved line stays. The window draws
//! them; nothing here touches egui.

use std::time::Duration;

use deck_host::layout::LayoutError;

use crate::layout::LayoutMode;

/// Widest the Pages column grows in the wide window.
pub const PAGES_MAX_WIDTH: f32 = 720.0;
/// How long "Saved. Phones updated." stays on screen.
pub const SAVED_NOTE_DURATION: Duration = Duration::from_secs(3);

pub const INTRO: &str =
    "Every phone and tablet paired with this PC shows these pages in this order.";
pub const SAVED: &str = "Saved. Phones updated.";
pub const LAST_PAGE_TOOLTIP: &str = "At least one page stays on.";
pub const LEAVE_REFUSED: &str = "Save or revert the pages first.";
pub const SAVE_FAILED: &str = "Couldn't save the page list. Nothing changed on the phones.";

/// The widest the Pages column may be for a window layout. The wide window
/// centres a column of at most 720 px; the narrow window uses the full width.
pub fn pages_max_width(mode: LayoutMode) -> f32 {
    match mode {
        LayoutMode::Wide => PAGES_MAX_WIDTH,
        LayoutMode::Narrow => f32::INFINITY,
    }
}

/// One character drawn in the row's tile. ASCII only, because the window's
/// monospace face covers ASCII and nothing else on every platform.
pub fn page_symbol(id: &str) -> &'static str {
    match id {
        "usage" => "%",
        "system" => "#",
        "macros" => "*",
        "media" => ">",
        "keyboard" => "=",
        "touchpad" => "+",
        _ => "?",
    }
}

/// Whether a row's switch can be used. The last page that is on stays on, so
/// its switch is disabled; every other switch can be used.
pub fn switch_allowed(row_enabled: bool, enabled_count: usize) -> bool {
    !(row_enabled && enabled_count <= 1)
}

/// Up is off on the first row and down is off on the last.
pub fn move_allowed(index: usize, total: usize) -> (bool, bool) {
    (index > 0, index + 1 < total)
}

/// Whether the saved line is still shown `elapsed` after the save.
pub fn saved_note_visible(elapsed: Duration) -> bool {
    elapsed < SAVED_NOTE_DURATION
}

/// The plain sentence shown when the store refuses a save.
pub fn save_error_text(error: &LayoutError) -> &'static str {
    match error {
        LayoutError::Invalid(message) => message,
        LayoutError::Save => SAVE_FAILED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages_model::PAGE_INFO;

    #[test]
    fn wide_window_caps_the_column_and_narrow_takes_the_full_width() {
        assert_eq!(pages_max_width(LayoutMode::Wide), 720.0);
        assert_eq!(pages_max_width(LayoutMode::Narrow), f32::INFINITY);
    }

    #[test]
    fn every_page_has_a_distinct_ascii_symbol() {
        let symbols: Vec<&str> = PAGE_INFO.iter().map(|info| page_symbol(info.id)).collect();
        for symbol in &symbols {
            assert_eq!(symbol.len(), 1, "{symbol}");
            assert!(symbol.chars().all(|c| c.is_ascii_graphic()), "{symbol}");
            assert_ne!(*symbol, "?");
        }
        for (index, symbol) in symbols.iter().enumerate() {
            assert!(
                !symbols[index + 1..].contains(symbol),
                "{symbol} used twice"
            );
        }
        assert_eq!(page_symbol("lock"), "?");
    }

    #[test]
    fn only_the_last_page_that_is_on_is_locked() {
        assert!(switch_allowed(true, 2));
        assert!(!switch_allowed(true, 1));
        assert!(switch_allowed(false, 1));
        assert!(switch_allowed(false, 0));
    }

    #[test]
    fn up_is_off_on_the_first_row_and_down_on_the_last() {
        assert_eq!(move_allowed(0, 6), (false, true));
        assert_eq!(move_allowed(3, 6), (true, true));
        assert_eq!(move_allowed(5, 6), (true, false));
        assert_eq!(move_allowed(0, 1), (false, false));
    }

    #[test]
    fn saved_line_shows_for_three_seconds_only() {
        assert!(saved_note_visible(Duration::ZERO));
        assert!(saved_note_visible(Duration::from_millis(2999)));
        assert!(!saved_note_visible(Duration::from_secs(3)));
        assert!(!saved_note_visible(Duration::from_secs(10)));
    }

    #[test]
    fn save_errors_read_as_plain_sentences() {
        assert_eq!(save_error_text(&LayoutError::Save), SAVE_FAILED);
        assert_eq!(
            save_error_text(&LayoutError::Invalid("Keep at least one page on")),
            "Keep at least one page on"
        );
        for text in [INTRO, SAVED, LAST_PAGE_TOOLTIP, LEAVE_REFUSED, SAVE_FAILED] {
            assert!(!text.contains('!'), "{text}");
            assert!(!text.contains('—'), "{text}");
        }
    }
}
