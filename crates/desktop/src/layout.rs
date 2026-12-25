//! Pure layout decisions for the desktop window: which layout the content
//! beside the sidebar gets, how wide the two columns are, and how large the
//! pairing QR code can be.

/// Content width (the window less the sidebar) from which the two-column layout is used.
pub const WIDE_MIN_WIDTH: f32 = 700.0;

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
}
