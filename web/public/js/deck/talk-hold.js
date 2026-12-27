// The hold of a talk tile (CONTROL_TALK): the PC's mic is open while a finger is on the tile. Each way out of a hold sends the
// release, once; a kept hold (the finger slid up to the lock and went) is said again each second until the next tap; a lost
// connection sends nothing, because the PC closes the mic by itself. Pure: the timer and the PC are passed in, and tested
// in web/test/deck/talk-hold.test.js.
//   hold(again) and release(keep) are the PC's requests and resolve with { ok, code, message }.
//   state(mode) is told each change of 'rest' | 'held' | 'kept'; failed(result) when the PC refused the first hold;
//   lost(was) when the connection went while the mic was held or kept (`was` is that mode), however it was noticed.

export const AGAIN_MS = 1000;   // the PC closes a hold after 5 seconds without a word, so it is said again each second
const GONE = new Set(['LOST', 'NOT_CONNECTED']);   // nothing reached the PC: nothing is held there

export function createTalkHold({
  hold,
  release,
  every = (fn, ms) => setInterval(fn, ms),
  stop = (timer) => clearInterval(timer),
  state = () => {},
  failed = () => {},
  lost = () => {},
}) {
  let mode = 'rest';
  let lifted = false;   // the finger is above the lock line
  let token = null;     // the press that is on; an answer for another press says nothing here
  let timer = null;

  const set = (next) => { mode = next; state(next); };
  const halt = () => { if (timer !== null) { stop(timer); timer = null; } };
  // the press is over: nothing more is said, and the PC is told to let the mic go (keep: it stays open)
  function over(keep = false) {
    halt();
    token = null;
    set('rest');
    release(keep);
  }
  // the PC let go, or cannot be reached: the press is over here, and nothing is sent
  function gone() {
    const was = mode;
    halt();
    token = null;
    set('rest');
    if (was !== 'rest') lost(was);
  }

  function keepAlive(mine) {
    if (token !== mine) { halt(); return; }
    hold(true).then((result) => {
      if (token !== mine || result.ok) return;
      if (result.code === 'NOT_HELD' || GONE.has(result.code)) gone();
      else over(false);
    });
  }

  return {
    /** The finger is on the tile. False when a press is on already (or the mic is kept: then the tap is a close). */
    down() {
      if (mode !== 'rest') return false;
      const mine = {};
      token = mine;
      lifted = false;
      set('held');
      timer = every(() => keepAlive(mine), AGAIN_MS);
      hold(false).then((result) => {
        if (token !== mine || result.ok) return;
        if (GONE.has(result.code)) { gone(); return; }
        failed(result);
        over(false);
      });
      return true;
    },
    /** The finger is above the lock line (true) or back below it (false). Only a held press cares. */
    above(on) {
      if (mode === 'held') lifted = on === true;
    },
    /** The finger went: kept when it was slid up to the lock, else the mic goes back at once. */
    up() {
      if (mode !== 'held') return;
      if (lifted) { set('kept'); release(true); return; }
      over(false);
    },
    /** A tap on a kept mic closes it. Nothing else: a press on a mic that is not kept opens it (down). */
    close() {
      if (mode === 'kept') over(false);
    },
    /** Any other way out of a press (a second finger, a cancelled pointer, a slide off, a hidden page, a blur, a removed tile). */
    end() {
      if (mode !== 'rest') over(false);
    },
    /** The connection is gone: the PC closes the mic itself. Nothing is sent. */
    lost() {
      gone();
    },
    state: () => mode,
  };
}
