// Allow on an ask is held for 0.7 s. The face fills from the left while it is held; letting go, sliding off the face, a
// second finger on the page, a key let go, a lost pointer, a hidden page or a blur empties it, and nothing is sent. Only
// a hold that reaches the end calls onDone, once. `createHold` is the timing (times are the page's performance.now()),
// `bindHold` the pointer and key events. Tested in web/test/deck/answer-hold.test.js; the events are checked in WebKit.
export const HOLD_MS = 700;
const SLIP = 10;   // a finger this far outside the face counts as gone

// the browser's short buzz, where the page has been touched (browsers refuse one before the first touch)
function buzz(pattern) {
  const nav = globalThis.navigator;
  if (nav?.vibrate && nav.userActivation?.hasBeenActive !== false) nav.vibrate(pattern);
}

/** The timing of one hold: `down(t)` starts it (false when one is on), `frame(t)` moves it, `cancel()` lets it go. */
export function createHold({ ms = HOLD_MS, onFill = () => {}, onDone = () => {} }) {
  let start = null;
  return {
    down(t) {
      if (start !== null) return false;
      start = t;
      onFill(0);
      return true;
    },
    frame(t) {
      if (start === null) return;
      const p = Math.min(1, Math.max(0, (t - start) / ms));
      onFill(p);
      if (p >= 1) {
        start = null;
        onDone();
      }
    },
    cancel() {
      if (start === null) return;
      start = null;
      onFill(0);
    },
    active: () => start !== null,
  };
}

/**
 * Holds the Allow face `el`. `canStart()` says whether a hold may begin now (connected, the ask seen to its end, the
 * lock is over, the device's time is not gone). `onFill(p)` paints 0 to 1; `onDone()` runs when the hold is complete.
 * Returns { cancel, dispose }.
 */
export function bindHold(el, { canStart = () => true, onFill = () => {}, onDone = () => {}, win = globalThis, doc = globalThis.document } = {}) {
  const pointers = new Set();   // every pointer on the page now
  let spoiled = false;          // a second pointer came: nothing starts until every finger is up
  let raf = 0;
  const frames = () => (win.requestAnimationFrame ? win.requestAnimationFrame(tick) : setTimeout(tick, 16));
  const hold = createHold({
    onFill,
    onDone: () => { stopFrames(); onDone(); },
  });
  function stopFrames() {
    if (raf) (win.cancelAnimationFrame ? win.cancelAnimationFrame(raf) : clearTimeout(raf));
    raf = 0;
  }
  function tick() {
    raf = 0;
    hold.frame(win.performance?.now?.() ?? Date.now());
    if (hold.active()) raf = frames();
  }
  function begin() {
    if (spoiled || !canStart()) return;
    if (!hold.down(win.performance?.now?.() ?? Date.now())) return;
    buzz(8);
    raf = frames();
  }
  const cancel = () => { stopFrames(); hold.cancel(); };
  const onWindowDown = (e) => {
    pointers.add(e.pointerId);
    if (pointers.size > 1 && hold.active()) cancel();
    if (pointers.size > 1) spoiled = true;
  };
  const onWindowUp = (e) => {
    pointers.delete(e.pointerId);
    if (pointers.size === 0) spoiled = false;
  };
  const onDown = (e) => {
    if (e.button !== 0) return;
    el.setPointerCapture?.(e.pointerId);
    begin();
  };
  const onMove = (e) => {
    if (!hold.active()) return;
    const r = el.getBoundingClientRect();
    const near = e.clientX > r.left - SLIP && e.clientX < r.right + SLIP && e.clientY > r.top - SLIP && e.clientY < r.bottom + SLIP;
    if (!near) cancel();
  };
  const onKeyDown = (e) => {
    if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) { e.preventDefault(); begin(); }
  };
  const onKeyUp = (e) => {
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); cancel(); }
  };
  const onHide = () => { if (doc.visibilityState === 'hidden') cancel(); };
  el.addEventListener('pointerdown', onDown);
  el.addEventListener('pointermove', onMove);
  el.addEventListener('pointerup', cancel);
  el.addEventListener('pointercancel', cancel);
  el.addEventListener('lostpointercapture', cancel);
  el.addEventListener('keydown', onKeyDown);
  el.addEventListener('keyup', onKeyUp);
  el.addEventListener('blur', cancel);
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  win.addEventListener?.('pointerdown', onWindowDown, true);
  win.addEventListener?.('pointerup', onWindowUp, true);
  win.addEventListener?.('pointercancel', onWindowUp, true);
  win.addEventListener?.('blur', cancel);
  doc.addEventListener?.('visibilitychange', onHide);
  return {
    cancel,
    dispose() {
      cancel();
      win.removeEventListener?.('pointerdown', onWindowDown, true);
      win.removeEventListener?.('pointerup', onWindowUp, true);
      win.removeEventListener?.('pointercancel', onWindowUp, true);
      win.removeEventListener?.('blur', cancel);
      doc.removeEventListener?.('visibilitychange', onHide);
    },
  };
}
