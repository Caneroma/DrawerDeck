// The rules of the controls that are not a button: a wheel (volume-like, or a wheel of keys), a slider, and one of a few.
// What the PC's macro is, how wide it is in the Deck's grid, what the PC's state says, which value is shown, and how
// values go to the PC: at most one on the way, the newest waiting value goes next, so the last one always arrives.
// Pure: no DOM. The screen is in deck/level.js; tested in web/test/deck/level-model.test.js.

import { pictureFor } from './model.js';

const KINDS = {
  CONTROL_WHEEL: 'wheel', 1: 'wheel',
  CONTROL_SLIDER: 'slider', 2: 'slider',
  CONTROL_ONE_OF_A_FEW: 'one', 3: 'one',
};
const ON = 'SWITCH_STATE_ON';
const OFF = 'SWITCH_STATE_OFF';
const UNKNOWN = 'SWITCH_STATE_UNKNOWN';
const STEPS = 50;               // a wheel's whole steps: 2% each
const MAX_STEPS = 20;           // the most steps in one TurnKeys

const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
const finite = (x) => typeof x === 'number' && Number.isFinite(x);

/** 'wheel' | 'slider' | 'one' for a macro that is a level; null for a button, and for anything an older PC sends. */
// A choice without a picture of its own shows the button's picture, as the button does.
export function choicePicture(choice, button) {
  return pictureFor(choice.icon ? { icon: choice.icon, iconHash: '' } : button);
}

export function levelKind(macro) {
  return KINDS[macro?.control] ?? null;
}

/** A wheel of keys: it presses keys for each step, and has no number. */
export function isBlind(macro) {
  return levelKind(macro) === 'wheel' && macro.blind === true;
}

const NOTHING = Object.freeze({ value: null, word: null, chosen: null, missing: Object.freeze([]) });

/**
 * What the PC's state says of a level. `state` is the PC's MacroState (or undefined when none is known yet); `gone` the
 * ids of the choices that are not connected now. A number is given only when the PC says one. "Not playing" and
 * "Not here" are the two words the PC may be taken at its word for; anything else is not claimed.
 */
export function readOf(macro, state, { gone = [] } = {}) {
  const kind = levelKind(macro);
  if (!state) return NOTHING;
  if (kind === 'one') {
    const missing = (gone ?? []).slice();
    if (state.state === UNKNOWN) return { value: null, word: 'Not here', chosen: null, missing };
    const chosen = state.state === ON && finite(state.chosen) ? state.chosen : null;   // nothing lit: another output is in use
    return { value: null, word: null, chosen, missing };
  }
  if (state.state === ON && finite(state.value)) return { value: clamp(state.value, 0, 1), word: null, chosen: null, missing: [] };
  if (state.state === OFF) return { value: null, word: 'Not playing', chosen: null, missing: [] };
  if (state.state === UNKNOWN) return { value: null, word: 'Not here', chosen: null, missing: [] };
  return NOTHING;
}

/** The PC's sentence why a dimmed program cannot be read (OBS closed or wrong password); '' for none. */
export function saidOf(state) {
  return state?.info?.dimmed ? (state.info.value || '') : '';
}

/**
 * The value a wheel or slider shows. While a finger is on it, or a value the device sent has not been read back by the
 * PC yet (`awaiting`), the device's own value stays; the PC's answers do not move it. Otherwise the PC's number, and
 * without one (not playing, not here) the last value, dimmed by the caller.
 */
export function shownValue({ value, local, held, awaiting }) {
  if ((held || awaiting) && local !== null) return local;
  return value ?? local ?? 0;
}

/**
 * What a wheel or slider shows over time, for one control. `wrote(v)` is a value the device sent (a finger, the keys, the
 * mouse wheel); `answered(answer, busy, state)` is the PC's answer to the last value, with whether another one is still
 * waiting and the PC's state at that time; `show({ value, state, held, online, busy })` is what the control shows now.
 * While a finger is on it, or a value the device sent is not yet read back, its own value stays. The value counts as read
 * back at the first PC state that comes after the answer. Out of reach, it does not move.
 */
export function createLevelView() {
  let local = null, awaiting = false, answeredWith = null;
  return {
    wrote(v) { local = v; awaiting = true; answeredWith = null; },
    moved(v) { local = v; },   // a move that was not sent: only what the finger sees
    answered(answer, busy, state) {
      if (!answer.ok) { if (!busy) awaiting = false; return; }   // refused: back to what the PC has
      if (!busy) answeredWith = state ?? null;
    },
    show({ value, state, held, online, busy }) {
      if (!online) return local ?? 0;
      if (awaiting && answeredWith !== null && state !== answeredWith && value !== null && !busy) { awaiting = false; answeredWith = null; }
      local = shownValue({ value, local, held, awaiting });
      return local;
    },
    pending: () => awaiting,
    reset() { local = null; awaiting = false; answeredWith = null; },
  };
}

/** The two words a failed change says on the control for 3 s. */
export function failWord(code, kind) {
  if (code === 'NOT_PLAYING') return 'Not playing';
  if (code === 'NOT_THERE') return kind === 'one' ? 'Not connected' : 'Not here';
  return 'Went wrong';
}

/** The number a wheel or slider shows: 46%. */
export function percentText(v) {
  return Math.round(v * 100) + '%';
}

/**
 * Turns a wheel's position into whole steps. `move(v)` returns how many whole 2% steps lie between the last position and
 * `v`; a part of a step is kept for the next move.
 */
export function stepCounter(start = 0) {
  let last = Math.round(start * STEPS);
  return {
    move(v) {
      const now = Math.round(v * STEPS);
      const steps = now - last;
      last = now;
      return steps;
    },
  };
}

/**
 * Sends a level's values one at a time. `push(v)` keeps only the newest value that waits; `send(v)` returns a promise of
 * the PC's answer ({ ok, code }), and `onAnswer(answer, v)` is told each one. The value that waits goes when the answer
 * comes, so the last one always goes.
 */
export function createSetSender({ send, onAnswer }) {
  let waiting = null, flying = false;
  function pump() {
    if (flying || waiting === null) return;
    const v = waiting;
    waiting = null;
    flying = true;
    let done;
    try { done = Promise.resolve(send(v)); } catch { done = Promise.resolve({ ok: false, code: 'INTERNAL' }); }
    done.then((answer) => { flying = false; onAnswer(answer, v); pump(); },
      () => { flying = false; onAnswer({ ok: false, code: 'INTERNAL' }, v); pump(); });
  }
  return {
    push(v) { waiting = v; pump(); },
    busy: () => flying || waiting !== null,
  };
}

/**
 * Sends a wheel of keys' steps: one TurnKeys on the way at a time, the steps that build up meanwhile go in the next one,
 * at most 20 at a time. `pump()` sends what waits when nothing is on the way; the caller calls it while the wheel turns,
 * so that something goes out at least every 100 ms.
 */
export function createTurnSender({ send, onAnswer }) {
  let owed = 0, flying = false;
  function pump() {
    if (flying || owed === 0) return;
    const n = clamp(owed, -MAX_STEPS, MAX_STEPS);
    owed -= n;
    flying = true;
    let done;
    try { done = Promise.resolve(send(n)); } catch { done = Promise.resolve({ ok: false, code: 'INTERNAL' }); }
    done.then((answer) => { flying = false; onAnswer(answer, n); pump(); },
      () => { flying = false; onAnswer({ ok: false, code: 'INTERNAL' }, n); pump(); });
  }
  return {
    add(steps) { owed += steps; pump(); },
    pump,
    busy: () => flying || owed !== 0,
  };
}

// ---- the mute key of a wheel of an app button (drawn beside the wheel, on the card)
export const MUTE_WIDE = 2;         // the key comes with a wheel that is at least this many tiles wide
export const MUTE_KEY_PX = 46;      // the square key (look.css, .btn.square)
export const MUTE_GAP_PX = 10;      // between the key and the wheel (client.css, .ctl .vol)
export const MUTE_MIN_WHEEL_PX = 80; // under this the wheel would be narrower than the drawing: no key

/** A wheel of an app button (`acts`, or an info that says `lit`) has a mute key; a PC volume wheel has none. */
export function hasMuteKey(macro, state) {
  return macro?.acts === true || typeof state?.info?.lit === 'boolean';
}

/** The app button's info says it is muted: its value is "Muted" (OBS: the input's mute), or it is not lit (Discord's mic: lit is "not muted"). */
export function isMuted(macro, state) {
  return hasMuteKey(macro, state) && (state?.info?.value === 'Muted' || state?.info?.lit === false);
}

/** The PC's own number of an app level, as it says it ("120%", a Discord sound above 100); null when it says none. */
export function pcPercentOf(state) {
  const value = state?.info?.value;
  return typeof value === 'string' && /^\d+%$/.test(value) ? value : null;
}

/** The picture of a level's mute key: headphones for a sound level (its app button shows headphones), else a microphone. */
export function keyIconOf(macro) {
  return String(macro?.icon ?? '').includes('headphones') ? 'headphones' : 'microphone';
}

/** Whether the key is drawn: a wheel of 2 tiles or more, and the wheel stays at least 80 px beside the key. `cardWidth` is the card's width; `pad` its side padding. */
export function muteKeyFits(macro, state, cardWidth, pad = 12) {
  if (!hasMuteKey(macro, state) || Math.max(1, macro?.wide || 1) < MUTE_WIDE) return false;
  return cardWidth - 2 * pad - MUTE_KEY_PX - MUTE_GAP_PX >= MUTE_MIN_WHEEL_PX;
}
