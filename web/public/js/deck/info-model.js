// What an info tile (1 by 1 or 2 by 1, sunk: nothing is pressed) says. The PC sends the reading (MacroState.info); the device
// shows its words, and never a number of its own, except the time in another city, which the device counts from its own
// clock. A line that says how long ago ("2 min ago") counts on from the PC's clock. Pure: tested in
// web/test/deck/info-model.test.js.

const DASH = '—';
const KIND = {
  INFO_KIND_OK: 'ok', 1: 'ok',
  INFO_KIND_OLD: 'old', 2: 'old',
  INFO_KIND_NO_ANSWER: 'none', 3: 'none',
};
export const AGO = /(\d+) (s|min|h|days?) ago$/;
// the info tiles with a picture of their own (the Internet tile's globe); the tone of the reading colours it, as a connection's does
const INFO_PICTURES = Object.freeze({ internet: 'globe' });
/** The picture of an info tile by its `info_of`, or null: only the Internet tile has one. */
export function infoPictureOf(infoOf) {
  return Object.hasOwn(INFO_PICTURES, infoOf) ? INFO_PICTURES[infoOf] : null;
}
const MINUTE = 60_000, HOUR = 60 * MINUTE, DAY = 24 * HOUR;

/** The time of a city now, as the device writes it ("17:05"), or null when the device does not know the city. */
export function cityTime(zone, nowMs) {
  try {
    return new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit', timeZone: zone }).format(new Date(nowMs));
  } catch {
    return null;
  }
}

/** A line that ends in "N min ago" (or s, h, days) with the PC's time of the reading: the same words, the time counted from `pcNow`. */
export function agoLine(line, atMs, pcNow) {
  const text = String(line ?? '');
  const match = AGO.exec(text);
  if (!match || !(atMs > 0) || !(pcNow > 0)) return text;
  const age = Math.max(0, pcNow - atMs);
  const head = text.slice(0, match.index);
  if (age < MINUTE) return `${head}just now`;
  if (age < HOUR) return `${head}${Math.floor(age / MINUTE)} min ago`;
  if (age < DAY) return `${head}${Math.floor(age / HOUR)} h ago`;
  return `${head}${Math.floor(age / DAY)} days ago`;
}

/**
 * What an info tile shows. `name` is the button's name; `info` the PC's reading (MacroState.info, or undefined); `pcNow` the
 * PC's clock now (ms); `nowMs` this device's clock now (for a city's time); `online` whether the PC is there. Returns
 * { state: 'empty' | 'ok' | 'need' | 'old' | 'none', name, value, line, meter, warn, dim, tick }: `tick` says the words count on
 * (a city's time, a line with "ago") and the tile is painted again once a while.
 */
/** A line that only repeats the tile's name ("CI" under "CI") is left out: the name is already on the tile. */
export function lineFor(line, name) {
  const text = String(line ?? '');
  const same = text.trim() !== '' && text.trim().toLowerCase() === String(name ?? '').trim().toLowerCase();
  return same ? '' : text;
}

export function infoView({ name = '', info, pcNow = 0, nowMs = Date.now(), online = true } = {}) {
  const off = !online;
  if (!info) return { state: 'empty', name, value: DASH, line: 'No value yet', meter: null, warn: false, dim: off, tick: false };
  if (info.zone) {
    const time = cityTime(info.zone, nowMs);
    if (time === null) return { state: 'none', name, value: DASH, line: 'No answer', meter: null, warn: false, dim: true, tick: false };
    return { state: 'ok', name, value: time, line: lineFor(agoLine(info.line, info.atMs, pcNow), name), meter: null, warn: false, dim: off, tick: true };
  }
  const state = KIND[info.kind] ?? 'ok';
  const value = state === 'none' && !info.value ? 'No answer' : (info.value || DASH);
  const said = agoLine(info.line, info.atMs, pcNow);
  const line = lineFor(said, name);
  const counts = said !== String(info.line ?? '');
  const meter = Number.isFinite(info.meter) ? Math.min(1, Math.max(0, info.meter)) : null;
  if (state === 'ok' && info.warn) return { state: 'need', name, value, line, meter, warn: true, dim: off, tick: counts };
  return { state, name, value, line, meter, warn: false, dim: off || state === 'old' || state === 'none', tick: counts };
}
