// Follow my PC: on by default; a deck moves to the program in front of the PC while it is on. Kept on this device only.
import { browserStorage } from '../core/persist.js';

export const FOLLOW_KEY = 'open-deck.follow-pc';

/** Returns { on(), set(on), subscribe(fn) => unsubscribe }. Storage that is blocked keeps the choice for this visit. */
export function createFollowChoice({ storage = browserStorage() } = {}) {
  const listeners = new Set();
  const read = () => {
    try {
      return JSON.parse(storage.getItem(FOLLOW_KEY)) !== false;   // anything unreadable means on
    } catch {
      return true;
    }
  };
  let wanted = read();
  return {
    on: () => wanted,
    set(on) {
      wanted = !!on;
      try { storage.setItem(FOLLOW_KEY, JSON.stringify(wanted)); } catch { /* kept for this visit */ }
      for (const fn of listeners) fn(wanted);
    },
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  };
}

export const followChoice = createFollowChoice();
