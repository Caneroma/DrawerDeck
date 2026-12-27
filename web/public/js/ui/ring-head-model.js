// The ringing timer's key in the header of the Music, Touchpad and PC pages (ui/ring-head.js draws it). What it shows and when:
// only on those pages, while the PC is connected and this device is paired, not under the calm clock and not on the join page.
// The timers it names are the ones the registry still rings (deck/timer-model.js createRinging), the same as the Deck's row. A
// device with no right to run buttons sees it say "Time up" and cannot press it. A press takes only after the key has been
// on the screen for TOUCH_WAIT_MS, so that a finger on its way does nothing. The page watches the timers exactly while the key
// could show. Pure: the tests are in web/test/ui/ring-head.test.js.
import { timerView, stopRinging, TAP_TO_STOP } from '../deck/timer-model.js';

export { stopRinging };

export const TOUCH_WAIT_MS = 400;   // a press takes only after the key has been on the screen this long
const PAGES = ['music', 'touch', 'pc'];

/** Whether the key may show, and the page may watch the timers: a page of the three, connected, paired, not covered, not joining. */
export function ringHeadOnPage({ tab, covered = false, joining = false, online = false, paired = false } = {}) {
  return PAGES.includes(tab) && !covered && !joining && Boolean(online) && Boolean(paired);
}

/**
 * The timers that ring now on this device, the one that went up first first: each { macroId, name, since }. `ringing` is the
 * registry (createRinging); `receivedAt` and `nowAt` are as timerView's. A timer that is up but whose ringing is over is not in it.
 */
export function ringHeadList(timers, ringing, { receivedAt = 0, nowAt = 0 } = {}) {
  const list = [];
  for (const entry of timers ?? []) {
    if (timerView(entry, { receivedAt, nowAt }).state !== 'up') continue;
    if (ringing.leftMs(entry.macroId, nowAt) <= 0) continue;
    list.push({ macroId: entry.macroId, name: String(entry.name ?? ''), since: ringing.since(entry.macroId) ?? 0 });
  }
  return list.sort((a, b) => a.since - b.since);
}

/**
 * The words of the key: null when it does not show. One timer: its name ("Timer" without one); two or more: "2 timers". With
 * the right to run buttons the small line is "Tap to stop"; without it, "Time up" and the key cannot be pressed.
 */
export function ringHeadView({ list = [], online = false, canRun = false, onPage = false } = {}) {
  if (!onPage || !online || list.length === 0) return null;
  const count = list.length;
  const who = count > 1 ? `${count} timers` : (list[0].name || 'Timer');
  return {
    ids: list.map((x) => x.macroId),
    count,
    who,
    canRun,
    sub: canRun ? TAP_TO_STOP : 'Time up',
    label: canRun ? `${who}, ${TAP_TO_STOP.toLowerCase()}` : `${who}, time up`,
  };
}

const HIDDEN = Object.freeze({ shown: false, appearedAt: 0, announced: Object.freeze([]) });

/**
 * What the key does as the words change. `prev` is the state it had ({ shown, appearedAt, announced }); `view` is ringHeadView's
 * result; `focused` says the key had the focus. Returns { state, show, hide, announce, focusGear }: `announce` is the words for
 * the screen reader when a timer rings that was not said yet; `focusGear` is set when the key goes away while it had the focus.
 */
export function ringHeadStep(prev = HIDDEN, view = null, { nowAt = 0, focused = false } = {}) {
  if (!view) return { state: HIDDEN, show: false, hide: Boolean(prev.shown), announce: null, focusGear: Boolean(prev.shown && focused) };
  const appearedAt = prev.shown ? prev.appearedAt : nowAt;
  const fresh = view.ids.some((id) => !prev.announced.includes(id));
  const announce = fresh ? (view.count > 1 ? `${view.count} timers: time is up` : `${view.who}: time is up`) : null;
  return { state: { shown: true, appearedAt, announced: [...view.ids] }, show: !prev.shown, hide: false, announce, focusGear: false };
}

export const KEY_MIN_PX = 120, KEY_MAX_PX = 170, HEAD_GAP_PX = 8, NARROW_PX = 380;

/**
 * Where the key stands in the header: 'name', in the place of the PC's name (the name is hidden for the eye only, and the key
 * is as wide as the room before the next box), or 'flow', beside the name. On the Touchpad of a phone on its side the key always
 * takes the name's place, so that the switch and full screen do not move; under NARROW_PX it takes it when the name, the key and
 * the rest do not fit.
 */
export function headKeyMode({ narrow = false, touchSide = false, fits = true } = {}) {
  if (touchSide) return 'name';
  return narrow && !fits ? 'name' : 'flow';
}

/** The key's width in the place of the name: as wide as the room before the next box, at most KEY_MAX_PX, never negative. */
export function nameKeyWidth(roomPx) {
  return Math.max(0, Math.min(KEY_MAX_PX, Math.floor(roomPx)));
}

/** Whether the name, the key (at least KEY_MIN_PX) and the rest of the header fit inside `available`, with HEAD_GAP_PX between them. */
export function headFits({ available, nameW = 0, othersW = 0, gaps = 0 }) {
  return nameW + othersW + KEY_MIN_PX + gaps * HEAD_GAP_PX <= available;
}

/** Whether a press on the key takes: it is shown, the device may run buttons, and the key has been on the screen TOUCH_WAIT_MS. */
export function tapAllowed(state, view, nowAt) {
  return Boolean(state?.shown && view && view.canRun && nowAt - state.appearedAt >= TOUCH_WAIT_MS);
}

/**
 * A page change, in the order that keeps the list: the watch the new page needs begins first, then the old page lets its own go
 * (a store that counts watches clears the list only when the count reaches zero), and the shell's own watch goes last.
 */
export function switchPage({ watch, wantNext, hide = () => {}, show = () => {} }) {
  if (wantNext) watch.sync(true);
  hide();
  show();
  watch.sync(wantNext);
}

/** The Settings button that is on the screen: the header's on a phone and a narrow tablet, the rail's on a wide one. */
export function settingsFocusTarget({ gearShown = true, gear, rail }) {
  return gearShown ? gear : rail;
}

/**
 * The page's watch on the timers, counted: `sync(want)` watches the timers when `want` is true and was not, and unwatches
 * when it goes false (the store counts watches, so a watch the Deck makes is its own).
 */
export function createTimerWatch(store) {
  let on = false;
  return {
    sync(want) {
      if (want && !on) { on = true; store.watch('timers'); }
      else if (!want && on) { on = false; store.unwatch('timers'); }
    },
    watching: () => on,
  };
}
