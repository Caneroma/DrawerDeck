//! Pure layout decisions for the desktop window: which layout the content
//! beside the sidebar gets, how wide the two columns are, and how large the
//! pairing QR code can be.

/// Content width (the window less the sidebar) from which the two-column layout is used.
pub const WIDE_MIN_WIDTH: f32 = 700.0;
/// Gap between the two columns, and the outer padding of the wide layout.
pub const COLUMN_GAP: f32 = 20.0;
const LEFT_FRACTION: f32 = 0.4;
const LEFT_MIN_WIDTH: f32 = 340.0;
const LEFT_MAX_WIDTH: f32 = 460.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    /// One column, scrolling vertically.
    Narrow,
    /// Two independently scrolling columns: controls on the left, pairing on the right.
    Wide,
}

/// Wide from 700 logical pixels of content, narrow below.
pub fn layout_mode(width: f32) -> LayoutMode {
    if width >= WIDE_MIN_WIDTH {
        LayoutMode::Wide
    } else {
        LayoutMode::Narrow
    }
}

/// Widths of the left and right columns for a row of `total` pixels that holds
/// one `gap`. The left column is about 40 percent, kept between 340 and 460
/// pixels; the right column takes the rest. The two never exceed the row.
pub fn column_widths(total: f32, gap: f32) -> (f32, f32) {
    let usable = (total - gap).max(0.0);
    let left = (total * LEFT_FRACTION)
        .clamp(LEFT_MIN_WIDTH, LEFT_MAX_WIDTH)
        .min(usable);
    let right = (usable - left).max(0.0);
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_pick_narrow_below_700_and_wide_from_700() {
        assert_eq!(layout_mode(699.0), LayoutMode::Narrow);
        assert_eq!(layout_mode(699.9), LayoutMode::Narrow);
        assert_eq!(layout_mode(700.0), LayoutMode::Wide);
        assert_eq!(layout_mode(912.0), LayoutMode::Wide);
        assert_eq!(layout_mode(560.0), LayoutMode::Narrow);
    }

    #[test]
    fn left_column_clamps_at_the_minimum_and_maximum() {
        // 880 window, 840 content: 40 percent is 336, so the 340 minimum applies.
        let (left, right) = column_widths(840.0, COLUMN_GAP);
        assert_eq!(left, 340.0);
        assert_eq!(right, 480.0);

        // 1120 window, 1080 content: 40 percent is 432, inside the clamps.
        let (left, right) = column_widths(1080.0, COLUMN_GAP);
        assert_eq!(left, 432.0);
        assert_eq!(right, 628.0);

        // 1920 window, 1880 content: 40 percent is 752, so the 460 maximum applies.
        let (left, right) = column_widths(1880.0, COLUMN_GAP);
        assert_eq!(left, 460.0);
        assert_eq!(right, 1400.0);
    }

    #[test]
    fn clamps_hold_for_totals_just_outside_the_fraction_range() {
        assert_eq!(column_widths(600.0, COLUMN_GAP).0, 340.0);
        assert_eq!(column_widths(1400.0, COLUMN_GAP).0, 460.0);
    }

    #[test]
    fn left_gap_and_right_never_exceed_the_total() {
        // Totals below the gap cannot hold a gap at all, so the sweep starts at it.
        let mut total = COLUMN_GAP;
        while total <= 3000.0 {
            let (left, right) = column_widths(total, COLUMN_GAP);
            assert!(left >= 0.0 && right >= 0.0, "negative width at {total}");
            assert!(
                left + COLUMN_GAP + right <= total + 1e-3,
                "overflow at {total}: {left} + {COLUMN_GAP} + {right}"
            );
            total += 37.0;
        }
        let (left, right) = column_widths(10.0, COLUMN_GAP);
        assert_eq!((left, right), (0.0, 0.0));
    }
}
