// The speed test sheet of the PC page as data: what each phase shows, the buttons a person may press, the last three tests and
// the notes. The sentence of a result and the words of a failure come from the PC (`words`); the numbers are the PC's too, shown
// as whole Mbit/s from 10 on. Pure, no DOM. Tested in web/test/pc/speed-model.test.js.
import { rateText } from './network-model.js';

export const SPEED_TITLE = 'Test the internet speed';
export const SPEED_INTRO = 'This downloads and sends about 100 MB of test data with a server of Cloudflare. It sees your internet address, like any website you visit.';
export const SPEED_FAILED = 'The test did not finish. Try again.';
const NO_RIGHT = 'Not allowed on this device';
const OTHER_DEVICE = 'Another device started this test.';
const METERED = 'This connection counts its data.';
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

/** What the sheet shows now. `test` is the PC's SpeedTest (or null before any news), `canRun` whether this device has the right
 *  to start and stop a test, `startedHere` whether this device started the test that runs. Returns { phase, running, label, big,
 *  down, up, meter, answer, words, last, note, start, startWord, stop }: `big` the one growing number of a running test, `down`
 *  and `up` the two numbers of a finished one, `last` the last three { when, numbers } (not while a test runs). */
export function speedView({ test, canRun, nowMs, offsetMs = 0, startedHere = false }) {
  const phase = PHASE[test?.phase] ?? 'idle';
  const running = phase === 'down' || phase === 'up';
  const finished = phase === 'done' || phase === 'failed';
  const last = !running && Array.isArray(test?.last)
    ? test.last.slice(0, 3).map((r) => ({ when: timeWords(r.atMs, nowMs, offsetMs), numbers: `${rateText(r.downMbit)} / ${rateText(r.upMbit)} Mbit/s` }))
    : [];
  let note = '';
  if (!canRun) note = NO_RIGHT;
  else if (running && !startedHere) note = OTHER_DEVICE;
  else if (!running && test?.metered) note = METERED;
  const offers = canRun && !running;
  return {
    phase,
    running,
    label: phase === 'down' ? 'Download' : phase === 'up' ? 'Upload' : '',
    big: running ? rateText(phase === 'down' ? test.downMbit : test.upMbit) : '',
    down: phase === 'done' ? rateText(test.downMbit) : '',
    up: phase === 'done' ? rateText(test.upMbit) : '',
    meter: running ? (Number.isFinite(test.progress) ? Math.min(1, Math.max(0, test.progress)) : 0) : null,
    answer: phase === 'done' && test.answerMs > 0 ? `It answers in ${Math.round(test.answerMs)} ms.` : '',
    words: finished ? (test?.words || (phase === 'failed' ? SPEED_FAILED : '')) : '',
    last,
    note,
    start: offers && !running,
    startWord: finished ? 'Test again' : 'Start',
    stop: canRun && running,
  };
}
