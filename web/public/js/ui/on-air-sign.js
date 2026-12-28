// The Settings switch "Large On air sign" (off at first): while something is on air the calm clock shows "On air" very large
// instead of the time (ui/calm.js). The choice is kept in the browser, as the calm clock's is (ui/calm.js createCalmChoice).
import { browserStorage } from '../core/persist.js';

export const SIGN_KEY = 'open-deck.large-on-air';

function readChoice(storage) {
  try {
    return JSON.parse(storage.getItem(SIGN_KEY)) === true;   // anything unreadable means off
  } catch {
    return false;
  }
}

/** { on(), set(on), subscribe(fn) }: the switch's choice. Off at first. */
export function createSignChoice({ storage = browserStorage() } = {}) {
  const listeners = new Set();
  let wanted = readChoice(storage);
  return {
    on: () => wanted,
    set(on) {
      wanted = Boolean(on);
      try {
        storage.setItem(SIGN_KEY, JSON.stringify(wanted));
      } catch {
        // Storage blocked: the choice lasts for this visit.
      }
      for (const fn of listeners) fn();
    },
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  };
}
