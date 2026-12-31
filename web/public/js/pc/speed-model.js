// The speed test sheet of the PC page as data: what each phase shows, the buttons a person may press, the warning about data,
// the last tests, the list of what a line is good for and the line behind the number. The words of a failure come from the PC
// (`words`); the numbers are the PC's too, shown as whole Mbit/s from 10 on. Pure, no DOM. Tested in web/test/pc/speed-model.test.js.
import { rateText } from './network-model.js';

export const SPEED_TITLE = 'Internet speed';
export const SPEED_INTRO = 'About 20 seconds, with a server of Cloudflare. It sees your internet address, like any website.';
export const SPEED_FAILED = 'The test did not finish. Try again.';
const NO_RIGHT = 'Not allowed on this device';
const OTHER_DEVICE = 'Another device started this test.';
const HOTSPOT = ' On a mobile hotspot that can cost you money.';
const SECONDS = 8;            // each way, the PC's own limit (speed/link.rs)
const METERED_MB = 100;       // what a test moves at most on a connection that counts its data
const DAY = 86_400_000;
const pad = (n) => String(n).padStart(2, '0');
const WEEKDAY = new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short' });

/** A result's day and time on this phone: "Today, 09:40", "Yesterday, 20:12", then "Thu 24 Dec, 08:03". `atMs` is the PC's time,
 *  `nowMs` this phone's, `offsetMs` the PC's clock minus this phone's (the store's pcClockOffsetMs). */
export function timeWords(atMs, nowMs, offsetMs = 0) {
  const d = new Date(atMs - offsetMs), n = new Date(nowMs);
  const dayOf = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((dayOf(n) - dayOf(d)) / DAY);
  const when = days === 0 ? 'Today' : days === 1 ? 'Yesterday' : WEEKDAY.format(d);
  return `${when}, ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const PHASE = {
  SPEED_PHASE_DOWN: 'down', 2: 'down', SPEED_PHASE_UP: 'up', 3: 'up',
  SPEED_PHASE_DONE: 'done', 4: 'done', SPEED_PHASE_FAILED: 'failed', 5: 'failed',
};

/** Megabytes one test moves at these speeds: 8 s each way, so a Mbit/s is a MB, and the PC stops at 1000 down and 500 up. */
export function megabytesOf(down, up) {
  return Math.min(1000, down || 0) + Math.min(500, up || 0);
}

/** Megabytes in two figures: "440 MB", "1.2 GB". */
export function dataText(mb) {
  const two = Number(mb.toPrecision(2));
  return two >= 1000 ? `${two / 1000} GB` : `${two} MB`;
}

/** The warning above Start: `last` the newest result (or none), `metered` whether the connection counts its data. */
export function warningOf(last, metered) {
  if (metered) return { title: 'Your connection counts its data', text: `So this test stops at ${METERED_MB} MB. The result is less exact.` };
  if (!last) return { title: 'This test uses a lot of data', text: `Up to 1.5 GB on a fast line, less on a slow one.${HOTSPOT}` };
  const mb = megabytesOf(last.downMbit, last.upMbit), little = mb < 100;
  return { title: little ? 'This test uses data' : 'This test uses a lot of data', text: `About ${dataText(mb)} at your speed.${little ? '' : HOTSPOT}` };
}

const NEEDS = [
  { id: 'music', icon: 'music-notes', color: 'violet', name: 'Music', line: 'without gaps', down: 1 },
  { id: 'call', icon: 'video-camera', color: 'green', name: 'Video call', line: 'with a sharp picture', down: 5, up: 3 },
  { id: 'film', icon: 'play', color: 'coral', name: 'A film in 4K', line: 'without waiting', down: 25 },
  { id: 'family', icon: 'desktop-tower', color: 'cyan', name: 'The whole family', line: 'everybody at once', down: 100 },
  { id: 'game', icon: 'game-controller', color: 'amber', name: 'A game of 50 GB', line: 'to download', down: 0.001 },
];

function gameTime(down) {
  const min = (50 * 8000) / down / 60;
  if (min > 600) return 'over 10 hours';
  return min > 90 ? `about ${Math.round(min / 60)} hours` : `about ${Math.max(1, Math.round(min))} min`;
}

/** What a line with these rates is good for: rows of { id, icon, color, name, line, yes, time }. `up` null while the upload is
 *  not known. `final`: a result, so a row that is not reached says it in words. `time` is the game's alone. */
export function needsOf(down, up, final) {
  return NEEDS.map((n) => {
    const yes = down >= n.down && (!n.up || (up ?? 0) >= n.up);
    return { id: n.id, icon: n.icon, color: n.color, name: n.name, line: final && !yes ? 'Not at this speed' : n.line, yes, time: n.id === 'game' && down > 0 ? gameTime(down) : '' };
  });
}

/** The samples of the running phase with one more, [progress, rate]; at most one in a fortieth of the phase (5 a second). */
export function addSample(samples, progress, rate) {
  const last = samples.at(-1);
  if (!Number.isFinite(progress) || !Number.isFinite(rate) || (last && progress - last[0] < 0.02)) return samples;
  return [...samples, [progress, rate]];
}

/** The samples as SVG paths in a box 300 wide and 54 high, the highest at the top: { line, area }. */
export function linePath(samples) {
  if (!samples.length) return { line: '', area: '' };
  const top = Math.max(1, ...samples.map(([, rate]) => rate));
  const x = (p) => (p * 300).toFixed(1);
  const line = samples.map(([p, rate], i) => `${i ? 'L' : 'M'}${x(p)} ${(51 - (rate / top) * 42).toFixed(1)}`).join('');
  return { line, area: `${line}L${x(samples.at(-1)[0])} 54L${x(samples[0][0])} 54Z` };
}

/** "Last test, today 13:09" */
const lastWords = (atMs, nowMs, offsetMs) => `Last test, ${timeWords(atMs, nowMs, offsetMs).replace(/^(Today|Yesterday),/, (_, day) => day.toLowerCase())}`;

/** What the sheet shows now. `test` is the PC's SpeedTest (or null before any news), `canRun` whether this device has the right
 *  to start and stop a test, `startedHere` whether this device started the test that runs. Returns { phase, running, note,
 *  boxes, card, rows, warn, intro, words, more, said, start, startWord, stop }: `boxes` the three boxes Answer, Download and
 *  Upload of a running or finished test, `card` the large number { what, big, up, before } or null, `rows` the list, `warn` the
 *  warning { title, text } or null, `intro` whether the sentence about the server shows, `more` what another test costs,
 *  `said` the result in words for a screen reader. */
export function speedView({ test, canRun, nowMs, offsetMs = 0, startedHere = false }) {
  const phase = PHASE[test?.phase] ?? 'idle';
  const running = phase === 'down' || phase === 'up';
  const done = phase === 'done';
  const metered = Boolean(test?.metered);
  const past = Array.isArray(test?.last) ? test.last : [];
  const offers = canRun && !running;

  let boxes = [], card = null, rows = [];
  if (running || done) {
    const progress = Number.isFinite(test.progress) ? Math.min(1, Math.max(0, test.progress)) : 0;
    const left = metered ? `${Math.round(progress * 100)}%` : `${Math.ceil((1 - progress) * SECONDS)} s`;
    boxes = [
      { name: 'Answer', value: test.answerMs > 0 ? `${Math.round(test.answerMs)} ms` : '', now: false },
      { name: 'Download', value: phase === 'down' ? left : rateText(test.downMbit), now: phase === 'down' },
      { name: 'Upload', value: phase === 'up' ? left : done ? rateText(test.upMbit) : '', now: phase === 'up' },
    ];
    card = running
      ? { what: phase === 'down' ? 'Download' : 'Upload', big: rateText(phase === 'down' ? test.downMbit : test.upMbit), up: '', before: '' }
      : { what: 'Download', big: rateText(test.downMbit), up: rateText(test.upMbit), before: '' };
    rows = needsOf(test.downMbit, done ? test.upMbit : null, done);
  } else if (past.length) {
    const [newest, ...older] = past.slice(0, 3);
    const rates = older.map((r) => rateText(r.downMbit));
    card = { what: lastWords(newest.atMs, nowMs, offsetMs), big: rateText(newest.downMbit), up: rateText(newest.upMbit), before: rates.length ? `Before that: ${rates.join(' and ')} Mbit/s.` : '' };
    rows = needsOf(newest.downMbit, newest.upMbit, true);
  }

  const newest = past[0] ?? (done ? test : undefined);
  return {
    phase,
    running,
    note: !canRun ? NO_RIGHT : running && !startedHere ? OTHER_DEVICE : '',
    boxes,
    card,
    rows,
    warn: offers && !done ? warningOf(newest, metered) : null,
    intro: !running && !done,
    words: phase === 'failed' ? test.words || SPEED_FAILED : '',
    more: offers && done ? `Another test uses ${metered ? `up to ${METERED_MB} MB` : `about ${dataText(megabytesOf(newest.downMbit, newest.upMbit))}`}.` : '',
    said: done ? `Download ${rateText(test.downMbit)}, upload ${rateText(test.upMbit)} megabits per second.` : '',
    start: offers,
    startWord: done || phase === 'failed' ? 'Test again' : 'Start',
    stop: canRun && running,
  };
}
