// Column count and key size for the macro key grid, in CSS px. Pure: tested in
// web/test/pages/macros-grid.test.js. Port of the Android MacroGridSpec.

export const MACRO_GRID = Object.freeze({
  MAX_KEY_PX: 120,
  GUTTER_PX: 20,
  GAP_PX: 10,
  TABLET_MIN_PX: 600,
  TABLET_PITCH_PX: 112,
  PHONE_LANDSCAPE_WIDE_PX: 800,
  PORTRAIT_COLUMNS: 3,
  LANDSCAPE_COLUMNS: 5,
  LANDSCAPE_WIDE_COLUMNS: 6,
  TABLET_MIN_COLUMNS: 4,
  TABLET_MAX_COLUMNS: 6,
});

const G = MACRO_GRID;

/**
 * Columns for the space the grid has. A tablet's shorter side is at least 600 px. Phones get three
 * columns in portrait and five or six in landscape. Tablets get four to six, following the width.
 */
export function macroColumns(widthPx, heightPx) {
  const tablet = Math.min(widthPx, heightPx) >= G.TABLET_MIN_PX;
  if (tablet) {
    return Math.min(G.TABLET_MAX_COLUMNS, Math.max(G.TABLET_MIN_COLUMNS, Math.floor(widthPx / G.TABLET_PITCH_PX)));
  }
  if (widthPx > heightPx) {
    return widthPx >= G.PHONE_LANDSCAPE_WIDE_PX ? G.LANDSCAPE_WIDE_COLUMNS : G.LANDSCAPE_COLUMNS;
  }
  return G.PORTRAIT_COLUMNS;
}

/** Column count, square key edge and gap for the grid. Keys fill the width between the gutters, capped. */
export function macroGridSpec({ widthPx, heightPx = widthPx, gutterPx = G.GUTTER_PX, gapPx = G.GAP_PX } = {}) {
  const columns = macroColumns(widthPx, heightPx);
  const usable = widthPx - 2 * gutterPx;
  const keySizePx = Math.min(G.MAX_KEY_PX, Math.max(1, Math.floor((usable - gapPx * (columns - 1)) / columns)));
  return { columns, keySizePx, gapPx };
}
