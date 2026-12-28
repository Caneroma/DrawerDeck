// "Follows OBS Studio": the line the header shows for LINE_MS while a deck follows a program (deck/follow.js). The Deck
// shows it; the header draws it in place of the connection's words and the On air line, which come back after it.
import { LINE_MS } from './follow.js';

/** Returns { show(words), current(), subscribe(fn) => unsubscribe }. `current()` is the words now, or null. */
export function createFollowLine({ ms = LINE_MS } = {}) {
  const listeners = new Set();
  let words = null;
  let stop = null;
  const tell = () => { for (const fn of listeners) fn(words); };
  return {
    current: () => words,
    show(text) {
      clearTimeout(stop);
      words = text;
      stop = setTimeout(() => { words = null; stop = null; tell(); }, ms);
      tell();
    },
    subscribe(fn) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
  };
}

export const followLine = createFollowLine();
