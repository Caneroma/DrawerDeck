// What a connection's tile says (docs/features/connection-buttons.md; the look is docs/mockups/step-36): a tile of one of the
// connection kinds (pulls, reviews, release, workflow, inbox, meeting, today, chats, newest_chat, alert). The PC sends the
// reading (MacroState.info) with its tone, its rows and whether the PC can open the page; the device shows the PC's words and
// never a number of its own. A reading with no tone shows as before (a warning is amber). Pure: tested in
// web/test/deck/conn-model.test.js.
import { AGO, agoLine, lineFor } from './info-model.js';
import { pictureFor } from './model.js';

// the connection kinds (the PC's `info_of`) and the picture each shows when the button has none of its own
export const CONNECTION_PICTURES = Object.freeze({
  pulls: 'git-pull-request', reviews: 'eye', release: 'rocket-launch', workflow: 'lightning', inbox: 'chat-circle-dots',
  meeting: 'calendar-blank', today: 'calendar-check', chats: 'chats', newest_chat: 'list', alert: 'bell',
});
// the colour of a picture by its tone; the others (and no tone) are the soft colour of the page
export const PICTURE_COLOUR = Object.freeze({ good: '#4FD69A', waits: '#FFBE55', failed: '#FF7A66' });
const SOFT = '#A3B0CB';
const ROWS_MAX = 10;             // what a tap opens: at most this many rows
const OFF_WORDS = 'Off on this device';
const DASH = '—';
const TONE = {
  INFO_TONE_GOOD: 'good', 1: 'good', INFO_TONE_WAITS: 'waits', 2: 'waits', INFO_TONE_FAILED: 'failed', 3: 'failed',
  INFO_TONE_RUNNING: 'running', 4: 'running', INFO_TONE_LATER: 'later', 5: 'later',
};
const KIND = { INFO_KIND_OLD: 'old', 2: 'old', INFO_KIND_NO_ANSWER: 'none', 3: 'none' };
// the picture of a row by its tone: the picture, and the class that colours it (ok, wait, bad, run, todo)
const ROW_LOOK = {
  good: { icon: 'check-circle', cls: 'ok' }, waits: { icon: 'hand-palm', cls: 'wait' }, failed: { icon: 'warning', cls: 'bad' },
  running: { icon: 'arrow-clockwise', cls: 'run' }, later: { icon: 'dots-three', cls: 'todo' },
};
const PLAIN_ROW = { icon: 'dots-three', cls: '' };

/** Whether an info tile is one of the connection kinds (`info_of`: pulls, reviews, ...). The others keep their own look. */
export function isConnectionKind(infoOf) {
  return Object.hasOwn(CONNECTION_PICTURES, infoOf);
}

/** The picture of a connection tile: the button's own when it has one (its icon), else the picture of its kind. */
export function connectionPicture(macro) {
  if (String(macro?.icon ?? '').trim()) return pictureFor(macro);
  return CONNECTION_PICTURES[macro?.infoOf] ?? 'star';
}

/** The tone the PC sent as a name of its enum ("INFO_TONE_WAITS") or its number; '' for none or one this device does not know. */
export function toneOf(tone) {
  return TONE[tone] ?? '';
}

/** The picture and the class of a row of the sheet for its tone. */
export function rowLookOf(tone) {
  return ROW_LOOK[tone] ?? PLAIN_ROW;
}

/** Whether a name (the title of a tile) is in a text as whole words, ignoring case: "drawer-shop" in "drawer-shop 0.3.0". */
export function namedIn(title, text) {
  const words = (s) => ` ${String(s ?? '').trim().toLowerCase().split(/\s+/).filter(Boolean).join(' ')} `;
  const name = words(title);
  return name.trim() !== '' && words(text).includes(name);
}

/**
 * What a connection tile shows. `name` is the button's name, `picture` its picture (connectionPicture), `info` the PC's reading
 * (MacroState.info, or undefined), `pcNow` the PC's clock now (ms), `nowMs` this device's clock, `online` whether the PC is there.
 * Returns { state: 'empty' | 'ok' | 'old' | 'none' | 'off', name, picture, tone, outline, value, line, meter, dim, offline, tick,
 * rows, rowsTitle, rowsHint, opens }: `tone` the colour of the picture ('good', 'waits', 'failed', 'running', 'later' or ''),
 * `outline` 'waits' or 'failed' (the tile's outline and its line take that colour too), `value` '' when the PC sent none (it is then
 * left out), `dim` the name and the value are dimmed, `tick` the words count on, `rows` at most 10 { title, line, tone }.
 * "Off on this device" (the PC's words for a device without the right) has no value and no rows, and nothing of the reading.
 */
export function connectionView({ name = '', picture = 'star', info, pcNow = 0, nowMs = Date.now(), online = true } = {}) {
  const base = { state: 'empty', name, picture, tone: '', outline: '', value: '', line: '', meter: null, dim: false, offline: !online,
    tick: false, rows: [], rowsTitle: name, rowsHint: '', opens: false };
  if (!info) return { ...base, value: DASH, line: 'No value yet' };
  const value = String(info.value ?? '');
  const said = agoLine(info.line, info.atMs, pcNow);
  const line = lineFor(said, name);
  const tick = info.atMs > 0 && AGO.test(said);   // a line with a time of its own counts on, whatever it says now
  if (!value && line === OFF_WORDS) return { ...base, state: 'off', line, dim: true };
  const kind = KIND[info.kind] ?? 'ok';
  const rows = (Array.isArray(info.rows) ? info.rows : []).slice(0, ROWS_MAX)
    .map((row) => ({ title: String(row?.title ?? ''), line: String(row?.line ?? ''), tone: toneOf(row?.tone) }));
  const shown = { ...base, value, line, tick, rows, rowsTitle: String(info.rowsTitle || name), rowsHint: String(info.rowsHint ?? ''), opens: info.opens === true && rows.length > 0 };
  if (kind === 'old') return { ...shown, state: 'old', dim: true };
  if (kind === 'none') return { ...shown, state: 'none', value: value || (line ? '' : 'No answer'), dim: true };
  const tone = toneOf(info.tone) || (info.warn === true ? 'waits' : '');
  const meter = Number.isFinite(info.meter) ? Math.min(1, Math.max(0, info.meter)) : null;
  return { ...shown, state: 'ok', tone, outline: tone === 'waits' || tone === 'failed' ? tone : '', meter };
}
