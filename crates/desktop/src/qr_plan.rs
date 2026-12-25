//! Pure sizing for the pairing QR code. The white tile takes the side the pane
//! allows, up to `QR_MAX_SIDE`; modules are whole pixels, and the code sits
//! centred in the tile with a quiet zone of at least `QR_QUIET_ZONE` modules.

/// Quiet zone around the QR modules, in modules. The QR spec requires 4.
pub const QR_QUIET_ZONE: u32 = 4;
/// Largest module size, in logical pixels per module.
pub const QR_MAX_CELL_PX: u32 = 12;

/// Whole-pixel layout of one QR tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QrLayout {
    /// Side of the white tile in logical pixels.
    pub tile_px: u32,
    /// Side of one module in logical pixels.
    pub cell_px: u32,
    /// Side of the module grid (without the quiet zone).
    pub modules_px: u32,
    /// Offset of the module grid from the tile's top-left corner, on each axis.
    pub offset_px: u32,
}

/// Whole-pixel layout for `modules` inside a tile of `side` pixels. The module
/// size is the largest that leaves the quiet zone at least four modules wide on
/// every side; any slack is white margin around the code.
pub fn plan_qr(modules: usize, side: f32) -> QrLayout {
    let cells = modules as u32 + 2 * QR_QUIET_ZONE;
    let tile = (side.max(0.0).floor() as u32).max(cells);
    let cell = (tile / cells).clamp(1, QR_MAX_CELL_PX);
    let modules_px = modules as u32 * cell;
    QrLayout {
        tile_px: tile,
        cell_px: cell,
        modules_px,
        offset_px: (tile - modules_px) / 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pairing link with a dense payload is about 77 modules.
    const DENSE_MODULES: usize = 77;

    #[test]
    fn modules_are_whole_pixels_with_a_quiet_zone_of_four_modules() {
        for side in [280.0_f32, 301.7, 340.0, 380.0, 425.0, 460.0] {
            let layout = plan_qr(DENSE_MODULES, side);
            let cells = DENSE_MODULES as u32 + 2 * QR_QUIET_ZONE;
            assert_eq!(layout.tile_px, side.floor() as u32);
            assert!(layout.cell_px >= 1);
            assert_eq!(layout.modules_px, DENSE_MODULES as u32 * layout.cell_px);
            assert!(layout.cell_px * cells <= layout.tile_px, "grid fits tile");
            // Quiet zone on each side is at least four modules.
            assert!(layout.offset_px >= QR_QUIET_ZONE * layout.cell_px);
            assert!(layout.offset_px + layout.modules_px <= layout.tile_px);
        }
    }

    #[test]
    fn the_module_size_grows_with_the_tile_and_stops_at_the_cap() {
        assert_eq!(plan_qr(DENSE_MODULES, 340.0).cell_px, 4);
        assert_eq!(plan_qr(DENSE_MODULES, 460.0).cell_px, 5);
        assert_eq!(plan_qr(DENSE_MODULES, 280.0).cell_px, 3);
        assert_eq!(plan_qr(21, 2000.0).cell_px, QR_MAX_CELL_PX);
        // Even a tiny tile never drops below one pixel per module.
        assert_eq!(plan_qr(DENSE_MODULES, 10.0).cell_px, 1);
        assert_eq!(plan_qr(DENSE_MODULES, 10.0).tile_px, 85);
    }
}
