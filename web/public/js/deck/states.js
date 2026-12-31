// What the PC says about the buttons that show a state, and what a key shows of it. A key says On, Muted or
// Running only when the PC said so and has not been out of reach since. Pure: tested in web/test/deck/states.test.js.

import { clockText, keyView } from './model.js';
import { crossedOf } from './crossed.js';

const ON = 'SWITCH_STATE_ON';
const OFF = 'SWITCH_STATE_OFF';
const FINAL = new Set(['MACRO_RUN_STATE_SUCCEEDED', 'MACRO_RUN_STATE_FAILED', 'MACRO_RUN_STATE_TIMED_OUT']);
const PRESS_MS = 1500;      // a press shows its result this long at most without the PC saying anything
const CLOSED_MS = 3000;     // how long Done shows after a program was closed
const SETTLE_MS = 250;      // a program a press just started says Running after this long, as a run does
const LATE_MS = 2000;       // one open for longer than this was not started just now
const UNKNOWN_MS = 3000;    // a mute switch the PC cannot tell about for this long says so (Cannot tell)

export function createStates() {
  let fresh = false;              // the PC's states arrived and it has not been out of reach since
  let primed = false;             // a list was seen: a later close is news
  let ended = [];                 // [macroId, runId] of every ended run in the last list
  const known = new Map();        // id -> { on, sinceMs, seenAt, closedAtMs, doneUntil, program, unknownSince }
  const pressed = new Map();      // id -> { want, until, runs } while a press waits for the PC

  /** A new list from the PC: its `macros`, `states` and `runs`. */
  function update(catalog, now, pcNow) {
    const switches = new Set((catalog?.macros ?? []).filter((m) => m.isSwitch).map((m) => m.id));
    const there = new Set();
    for (const s of catalog?.states ?? []) {
      there.add(s.macroId);
      const before = known.get(s.macroId);
      const on = s.state === ON ? true : s.state === OFF ? false : null;
      const closed = primed && on === false && s.closedAtMs > 0 && s.closedAtMs !== before?.closedAtMs;
      let seenAt = before?.on === true && on === true ? before.seenAt : now;
      if (on === true && before?.on !== true && pcNow - s.sinceMs > LATE_MS) seenAt = now - SETTLE_MS;
      const doneUntil = closed ? now + CLOSED_MS : on === false ? before?.doneUntil ?? 0 : 0;
      const unknownSince = on === null ? (before?.on === null && before.unknownSince != null ? before.unknownSince : now) : null;
      known.set(s.macroId, { on, sinceMs: s.sinceMs, closedAtMs: s.closedAtMs, seenAt, doneUntil, opening: s.opening === true, program: !switches.has(s.macroId), unknownSince });
    }
    for (const id of [...known.keys()]) if (!there.has(id)) known.delete(id);
    ended = (catalog?.runs ?? []).filter((r) => FINAL.has(r.state)).map((r) => [r.macroId, r.runId]);
    // a run that has ended since the press is told together with what it changed
    for (const [id, press] of pressed) {
      if (ended.some(([of, run]) => of === id && !press.runs.has(run))) pressed.delete(id);
    }
    primed = true;
    fresh = true;
  }

  /** The PC is out of reach, or the page stopped looking: what it said is old. */
  function stale() {
    fresh = false;
    primed = false;
    pressed.clear();
    for (const k of known.values()) { k.doneUntil = 0; k.unknownSince = null; }
  }

  /** A switch was pressed: it shows the other side at once, if its side is known. */
  function press(id, now) {
    const k = known.get(id);
    if (!fresh || !k || k.program || k.on === null) return;
    const runs = new Set(ended.filter(([of]) => of === id).map(([, run]) => run));
    pressed.set(id, { want: !k.on, until: now + PRESS_MS, runs });
  }

  function refused(id) { pressed.delete(id); }

  /** What is known of button `id` now; null for a button that has no state. */
  function of(id, now) {
    const k = known.get(id);
    if (!k) return null;
    if (!fresh) return { on: null, sinceMs: 0, done: false, settling: false, opening: false, unknown: false };
    const press = pressed.get(id);
    if (press && now >= press.until) pressed.delete(id);
    return {
      on: press && now < press.until ? press.want : k.on,
      sinceMs: k.sinceMs,
      done: now < k.doneUntil,
      settling: k.program && k.on === true && now - k.seenAt < SETTLE_MS,
      opening: k.opening,
      unknown: k.on === null && k.unknownSince != null && now - k.unknownSince >= UNKNOWN_MS,
    };
  }

  /** In how many ms something here changes by itself; null when nothing will. */
  function next(now) {
    if (!fresh) return null;
    let soonest = null;
    const at = (ms) => { if (ms > 0 && (soonest === null || ms < soonest)) soonest = ms; };
    for (const press of pressed.values()) at(press.until - now);
    for (const k of known.values()) {
      at(k.doneUntil - now);
      // a switch the PC cannot tell about says so when its wait is over
      if (k.on === null && k.unknownSince != null) at(k.unknownSince + UNKNOWN_MS - now);
      // only a program's key counts time
      if (k.program && k.on === true) at(now - k.seenAt < SETTLE_MS ? SETTLE_MS - (now - k.seenAt) : 1000 - (now % 1000));
    }
    return soonest;
  }

  return { update, stale, press, refused, of, next };
}

/**
 * What a key shows. `base` is the key at rest, `look` what the run memory says, `icon` the button's own picture,
 * `macro` the button as the PC told it, `known` what `states.of` says of it (null: it has no state).
 * `pcNow` is the PC's clock now, for the time beside Running.
 */
export function stateView(base, look, icon, macro, known, pcNow) {
  const isSwitch = Boolean(macro?.isSwitch);
  // nobody knows how things are while the PC is away: only a lamp that is always there stays
  if (base.away) return { ...base, state: 'ready', lamp: isSwitch, warn: false, icon };
  if (isSwitch) return switchView(base, look, icon, macro, known);
  if (!known) return keyView(base, look, icon);
  // a program on its way: its light moves, and it says so until its window is there or the PC gives up on it
  if (known.on === true && known.opening) return opening(base, icon);
  // an open program: its light stands still, and it shows since when
  if (known.on === true && !known.settling) {
    return { ...base, state: 'open', lamp: true, icon, word: 'Running', time: clockText((pcNow - known.sinceMs) / 1000) };
  }
  // a press the PC has not answered yet is a program starting
  if (look.state === 'running' && known.on !== true) return opening(base, icon);
  // a failure from before the latest the PC said about the program is over
  const failed = look.state === 'failed';
  if (failed && !(known.sinceMs > look.failedAtMs)) return keyView(base, look, icon);
  if (known.done) return keyView(base, { state: 'done' }, icon);
  if (known.on === true) return keyView(base, { state: 'ready' }, icon);
  // a run that ended without the program being seen has handed over: it was not closed
  if (known.on === false && (look.state === 'done' || look.state === 'sent')) return keyView(base, { state: 'sent' }, icon);
  return keyView(base, failed ? { state: 'ready' } : look, icon);
}

/** A program that is starting: the light moves, and no time yet. */
function opening(base, icon) {
  return { ...base, state: 'running', lamp: true, icon, word: 'Opening', time: '' };
}

function switchView(base, look, icon, macro, known) {
  const key = { ...base, state: 'off', lamp: true, warn: false, icon };
  // a failure shows until the PC says something newer about the button
  if (look.state === 'failed' && !(known?.sinceMs > look.failedAtMs)) return { ...keyView(base, look, icon), warn: false };
  if (known?.on === true) return { ...key, state: 'on', word: macro.onWord || 'On' };
  // the PC cannot tell (a press still goes): no lamp and no guess, the picture as it is
  if (known?.unknown && macro.warnWhenOff) return { ...key, state: 'ready', lamp: false, color: 'slate', word: 'Cannot tell' };
  if (known?.on !== false) return key;
  const word = macro.offWord || 'Off';
  // every picture of the library has an outline, so the outline of any name is asked for
  const { icon: crossed, slash } = crossedOf(icon);
  // a switch that does not warn shows its outline, as the look has it, unless it has a crossed picture of its own
  if (!macro.warnWhenOff) return { ...key, icon: slash ? icon + ':o' : crossed, word };
  return { ...key, warn: true, color: 'coral', icon: crossed, ...(slash ? { slash: true } : {}), word };
}
