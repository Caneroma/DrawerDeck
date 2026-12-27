// What the mic's lamps and words say, from the level the PC sends (STREAM_MIC_LEVEL): how many lamps are lit, how
// the quiet falls, when "No sound" is said, and when the level is watched at all. Pure: no DOM, no store. The drawing
// is in mic-slot.js, the key in deck.js. Tested in web/test/deck/mic-level-model.test.js.

const LOUD = 0.1;          // a level above this is heard; at or below it is quiet
const QUIET_MS = 5000;     // quiet for more than this, from the last thing heard (or the first level), says "No sound"
const FALL = 0.17;         // how far the lamps fall for each 50 ms: loud shows at once, quiet goes slowly
const STEP_MS = 50;

/** How many of `n` lamps are lit for a level: none under .1, at least one above it, all at 1 (or more). */
export function lampsLit(level, n) {
  return level > LOUD ? Math.min(n, Math.max(1, Math.ceil(level * n))) : 0;
}

/** The look of lamp `i` (0 is the lowest or leftmost) when lit: the last two of five or ten are amber, the last one of three. */
export function lampTone(i, n) {
  return i >= n - (n >= 5 ? 2 : 1) ? 'hot' : 'on';
}

/**
 * How many lamps the slot has: 10 on a key two tiles wide; on a 1 by 1 tile 5 from 84 px and 3 under that (a phone's small
 * tile). It depends on the size only, never on the words or the state, so nothing jumps when the state changes.
 */
export function lampCountOf(wide, tile = 84) {
  if (wide > 1) return 10;
  return tile >= 84 ? 5 : 3;
}

/**
 * The falling level and the "No sound" rule, stepped by the paint (every 50 ms, or 4 times a second with reduced motion).
 * `step(level, now)` takes the PC's latest level (a number, or null when it claims none) and the time in ms, and returns
 * { shown, quiet } where `shown` is what the lamps show and `quiet` says No sound. A null level clears the count, so the
 * next level starts it again.
 */
export function createMicSound() {
  let shown = 0, last = null, firstAt = null, heardAt = null;
  return {
    step(level, now) {
      if (typeof level !== 'number') {
        shown = 0; last = null; firstAt = null; heardAt = null;
        return null;
      }
      const dt = last === null ? 0 : Math.min(now - last, 1000);
      last = now;
      if (firstAt === null) firstAt = now;
      shown = Math.max(level, shown - FALL * (dt / STEP_MS));
      if (shown > LOUD) heardAt = now;
      return { shown, quiet: now - (heardAt ?? firstAt) > QUIET_MS };
    },
  };
}

/**
 * What a mic key shows of the level: 'on' with the lamps (the PC is on and says a level), 'off' with the slot dark (muted),
 * or 'none' for today's button with no slot (an older PC, away, a state not known, or no level). `on` is true, false or null.
 */
export function micSlotOf({ shows, online, on, level }) {
  if (!shows || !online) return 'none';
  if (on === false) return 'off';
  if (on === true && typeof level === 'number') return 'on';
  return 'none';
}

/** Whether the phone watches the mic level now: the Deck is in view, the screen is seen, the PC is there, and a mic button of the page is on. */
export function wantsMicLevel({ showing, visible, online, micOn }) {
  return Boolean(showing && visible && online && micOn);
}

/** The level the PC sent, or null when it claims none. */
export function levelOf(state) {
  const level = state?.micLevel?.level;
  return typeof level === 'number' ? level : null;
}

/**
 * The view of a mic that is on and has been quiet too long: still on (its state does not change), with the amber face, and
 * "No sound" as its word and what is said. `quiet` tells the key apart.
 */
export function quietView(view) {
  return { ...view, quiet: true, color: 'amber', word: 'No sound', say: 'No sound' };
}

/**
 * Whether the slot has room on its key: it stays at least 4 px above the lower edge of the face, and no word of the name or
 * the state reaches it (boxes of `words`, each the box of one line of text). Boxes are { left, right, top, bottom }.
 */
export function slotRoomOf({ slot, face, words }) {
  if (slot.bottom > face.bottom - 4) return false;
  return !words.some((w) => w.right > slot.left - 2 && w.left < slot.right + 2 && w.bottom > slot.top - 2 && w.top < slot.bottom + 2);
}
