// Touchpad page sizing: the buttons sit in a column beside the pad when the window is wider than
// it is tall, and below the pad otherwise (ported from ui/pages/input/InputLayout.kt).

export function touchpadArrangement(width, height) {
  return width > height ? 'side' : 'below';
}

const MIN_PAD_HEIGHT_PX = 200;

/** The page's visible height less its vertical padding: the pad fills what is left. */
export function touchpadHeight(viewportPx, paddingTopPx, paddingBottomPx) {
  const free = viewportPx - paddingTopPx - paddingBottomPx;
  return Math.max(MIN_PAD_HEIGHT_PX, Math.round(free));
}
