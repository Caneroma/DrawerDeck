// The mic's slot on a key: a dark socket with small lamps, lit by the loudness (deck/mic-level-model.js). It stands in the
// face of the key, beside the lamp, and is read by no screen reader (aria-hidden). Only the lamps whose look changes are
// written, so a paint every 50 ms touches almost nothing.

import { h } from '../look/core.js';
import { lampsLit, lampTone } from './mic-level-model.js';

/** Makes the slot in `cap` (the key's face). Returns { el, show(on), paint(level, count) }; `count` is 5 or 10 lamps. */
export function createMicSlot(cap) {
  const el = h('span', { class: 'mic-lamps', 'aria-hidden': 'true' });
  cap.append(el);
  let count = 0, lit = -1;
  return {
    el,
    /** The slot is there, or left out (no room, an older PC, away): the key's words say the rest. */
    show(on) { el.hidden = !on; },
    /** Lights the lamps for `level` (a number from 0 to 1). A level of 0 leaves them all dark, as a muted mic does. */
    paint(level, n) {
      if (n !== count) {
        count = n;
        el.replaceChildren(...Array.from({ length: n }, () => h('i')));
        el.setAttribute('data-lamps', String(n));
        lit = -1;
      }
      const now = lampsLit(level, n);
      if (now === lit) return;
      lit = now;
      [...el.children].forEach((lamp, i) => {
        const look = i < now ? (lampTone(i, n) === 'hot' ? 'on hot' : 'on') : '';
        if (lamp.className !== look) lamp.className = look;
      });
    },
  };
}
