// Tracks the height that is actually visible when the phone's on-screen keyboard opens. The
// keyboard page sizes itself to that height, so the entry and its Send button stay on screen.

/** The visual viewport height in CSS pixels, or the fallback when it is missing or unusable. */
export function visibleHeight(visualViewport, fallback) {
  const h = visualViewport?.height;
  return Number.isFinite(h) && h > 0 ? Math.round(h) : fallback;
}

/** Calls onChange now and on every visual viewport change. Returns a function that stops it. */
export function followVisualViewport(win, onChange) {
  const vv = win.visualViewport;
  const report = () => onChange(visibleHeight(vv, win.innerHeight));
  report();
  if (!vv || typeof vv.addEventListener !== 'function') return () => {};
  vv.addEventListener('resize', report);
  vv.addEventListener('scroll', report);
  return () => {
    vv.removeEventListener('resize', report);
    vv.removeEventListener('scroll', report);
  };
}
