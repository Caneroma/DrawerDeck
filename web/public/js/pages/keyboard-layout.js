// Keyboard page sizing. Landscape splits the entry from the keys; the key grid gets 3, 4 or 6
// columns from the width it receives (ported from ui/pages/input/InputLayout.kt).

const TWO_PANE_MIN_WIDTH_PX = 480;
const WIDE_PANE_MIN_WIDTH_PX = 720;

export function keyboardArrangement(width, height) {
  return width > height ? 'split' : 'stack';
}

export function keyGridColumns(availableWidthPx) {
  if (availableWidthPx < TWO_PANE_MIN_WIDTH_PX) return 3;
  if (availableWidthPx < WIDE_PANE_MIN_WIDTH_PX) return 4;
  return 6;
}
