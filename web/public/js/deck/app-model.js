// What the buttons of other programs (OBS, Docker, Steam) need on the device: the key they are drawn as (deck/deck.js), the
// time a running state has counted (the device counts it itself from the PC's clock), the question before a tap, and what a row of
// a list can do (deck/info-sheet.js). A game is the one with a picture of its own: its tile is deck/info-tile.js. The PC decides all
// of it (MacroState.info); nothing here is sent. Pure: tested in web/test/deck/app-model.test.js.

import { crossedOf } from './crossed.js';

// the rows the PC sends for "all of them": they are the two keys under the list, not switches
export const START_ALL = 'all:start';
export const STOP_ALL = 'all:stop';

const pad = (n) => String(n).padStart(2, '0');
/** A state line with no break between a number and its unit ("3 h", "12 min"): the pair stays on one line. */
export function noBreak(text) {
  return String(text ?? '').replace(/(\d) (?=[A-Za-z%])/g, '$1\u00a0');
}
const INFO_CONTROL = ['CONTROL_INFO', 8];
const TONE = { INFO_TONE_RUNNING: 'running', 4: 'running', INFO_TONE_WAITS: 'waits', 2: 'waits', INFO_TONE_FAILED: 'failed', 3: 'failed' };

/** Whether a button of the PC is an app key: an info button with no reading of its own (not a connection's, not a game's picture). */
export function isAppKey(macro) {
  return INFO_CONTROL.includes(macro?.control) && !macro.infoOf && !macro.iconHash;
}

/**
 * The key of a button of another program: its name (the PC's label while it sends one: "Go live" / "Live"), its state and its
 * words. Lit: the lit state with its red lamp and the time it counts ("0:12:43"). A tone RUNNING is the running key (the moving
 * lamp); WAITS the amber "stopped by itself" state; FAILED the failed one (on a key that acts: at rest, coral, the ring lamp). Dimmed (or the PC away): the key lies flat, and its
 * words are only the ones the PC sends. `icon` and `color` are the caller's. Returns the view deckKey().update() takes.
 */
export function appKeyView({ macro, info, online = true, pcNow = 0, icon }) {
  const tone = TONE[info?.tone] ?? '';
  let state = 'ready', lamp = false, time = '';
  if (info?.lit === true) { state = 'on'; lamp = true; time = startedText(info.startedMs, pcNow); }
  else if (tone === 'running') { state = 'running'; lamp = true; }        // starting: the key's moving lamp
  else if (tone === 'waits') { state = 'auto'; lamp = true; }             // stopped by itself: the round amber lamp, its words amber
  else if (tone === 'failed') state = 'failed';
  // a key that acts and says FAILED is at rest, not broken: a muted mic. Dark red with the hollow ring, as Leave rests
  const rests = state === 'failed' && macro?.acts === true;
  if (rests) { state = 'ready'; lamp = true; }
  // a muted key shows its picture crossed out (deck/crossed.js); the picture is the caller's
  const crossed = rests && icon ? crossedOf(icon) : null;
  return {
    id: macro?.id, name: String(info?.label || macro?.label || macro?.id || ''), state, lamp, time,
    word: noBreak(info?.value || info?.line || ''), say: '', away: info?.dimmed === true || !online, warn: rests, ...(rests ? { color: 'coral' } : {}),
    ...(crossed ? { icon: crossed.icon, ...(crossed.slash ? { slash: true } : {}) } : {}),
  };
}

/** The word on the question's key: the PC's own (ask_key), else "Yes" as the protocol says. */
export function askKeyOf(info) {
  return String(info?.askKey || 'Yes');
}

/**
 * The time a running state has counted, from `startedMs` (the PC's clock) to `pcNow`, or '' when it has not started.
 * `full` writes it as the value of a tile ("0:12:41"); else as a word in a line, "1:14" under an hour and "1:02:03" over it.
 */
export function startedText(startedMs, pcNow, { full = true } = {}) {
  if (!(startedMs > 0) || !(pcNow > 0)) return '';
  const s = Math.max(0, Math.floor((pcNow - startedMs) / 1000));
  const hours = Math.floor(s / 3600), minutes = Math.floor(s / 60) % 60, seconds = s % 60;
  if (full || hours > 0) return `${hours}:${pad(minutes)}:${pad(seconds)}`;
  return `${minutes}:${pad(seconds)}`;
}

/** The question a tap on a button waits for, or '' when the tap runs at once. The PC sends the question only when it must be asked. */
export function askOf(info) {
  return String(info?.ask ?? '');
}

/** What a row of a list can do now: 'start', 'stop' or 'none' (a row the PC has no action for). Accepts the enum's name or number. */
export function rowCanOf(row) {
  const can = row?.can;
  if (can === 'ROW_CAN_START' || can === 1) return 'start';
  if (can === 'ROW_CAN_STOP' || can === 2) return 'stop';
  return 'none';
}

/** The rows of a list split in two: the switches (rows the PC lets a tap change) and the two keys for all of them. */
export function splitRows(rows = []) {
  const switches = [], all = [];
  for (const row of rows) (row.id === START_ALL || row.id === STOP_ALL ? all : switches).push(row);
  return { switches, all };
}
