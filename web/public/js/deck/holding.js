// The keys of the buttons that are held right now: said to the PC at the touch, said again while the finger stays
// (the PC lets go after 5 seconds without it) and let go once. Pure: tested in web/test/deck/holding.test.js.

const AGAIN_MS = 1000;
const GONE = ['LOST', 'NOT_CONNECTED'];

/**
 * `hold(id, again)` and `release(id)` ask the PC and resolve with { ok, code }. `lost(id)`: the PC no longer holds
 * them, so the button comes up; `failed(id)`: they could not be pressed at all.
 */
export function createHolding({ hold, release, every = (fn, ms) => setInterval(fn, ms), stop = (t) => clearInterval(t), lost = () => {}, failed = () => {} }) {
  const held = new Map();   // button id -> its press

  // the press is over here; `say`: the PC is told
  function end(id, press, say) {
    if (held.get(id) !== press) return;
    held.delete(id);
    stop(press.timer);
    if (say) release(id);
  }

  function ask(id, press, again) {
    hold(id, again).then((result) => {
      // an answer for a press that is over says nothing about the next one
      if (result.ok || held.get(id) !== press) return;
      // without an answer the keys may be down all the same, so the PC is told to let them go
      end(id, press, result.code === 'TIMEOUT');
      // a lost connection is no failure to press: the PC lets go by itself then
      if (!again && !GONE.includes(result.code)) failed(id);
      lost(id);
    });
  }

  return {
    /** The finger is on the button. Returns what lifting it does. */
    down(id) {
      const before = held.get(id);
      if (before) end(id, before, true);
      const press = {};
      held.set(id, press);
      press.timer = every(() => ask(id, press, true), AGAIN_MS);
      ask(id, press, false);
      return () => end(id, press, true);
    },
    /** Lets go of one button, or of every one: the page is left or out of sight. */
    up(id) {
      const press = held.get(id);
      if (press) end(id, press, true);
    },
    upAll() {
      for (const [id, press] of [...held]) end(id, press, true);
    },
    /** The connection is gone: the PC lets go by itself, so nothing is sent. */
    lost() {
      for (const [id, press] of [...held]) end(id, press, false);
    },
    ids: () => [...held.keys()],
  };
}
