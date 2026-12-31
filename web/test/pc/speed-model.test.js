// The speed test sheet as data (pc/speed-model.js): what each phase shows, which buttons a person may press, how much data the
// warning names, the last tests with their day and time, the list of what a line is good for and the line behind the number.
// The words of a failure come from the PC. No DOM.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { speedView, timeWords, megabytesOf, dataText, warningOf, needsOf, addSample, linePath, SPEED_INTRO, SPEED_FAILED } from '../../public/js/pc/speed-model.js';

const NOW = new Date(2026, 11, 28, 10, 0).getTime();   // Monday 28 December, 10:00 on this phone
const at = (y, m, d, h, min) => new Date(y, m, d, h, min).getTime();
const test0 = (over = {}) => ({
  phase: 'SPEED_PHASE_IDLE', downMbit: 0, upMbit: 0, answerMs: 0, progress: 0, words: '', last: [], metered: false, ...over,
});
const LAST = [
  { atMs: at(2026, 11, 28, 9, 40), downMbit: 405, upMbit: 37, answerMs: 12 },
  { atMs: at(2026, 11, 27, 20, 12), downMbit: 398, upMbit: 35, answerMs: 14 },
  { atMs: at(2026, 11, 24, 8, 3), downMbit: 407, upMbit: 38, answerMs: 11 },
];
const view = (over, more = {}) => speedView({ test: test0(over), canRun: true, nowMs: NOW, ...more });

test('the sentence about the test and the server', () => {
  assert.equal(SPEED_INTRO, 'About 20 seconds, with a server of Cloudflare. It sees your internet address, like any website.');
});

test('the megabytes of a test: a Mbit/s is a MB, with both limits', () => {
  assert.equal(megabytesOf(0, 0), 0);
  assert.equal(megabytesOf(20, 5), 25);
  assert.equal(megabytesOf(405, 37), 442);
  assert.equal(megabytesOf(3000, 900), 1500);
  assert.equal(dataText(442), '440 MB');
  assert.equal(dataText(1234), '1.2 GB');
  assert.equal(dataText(997), '1 GB');
  assert.equal(dataText(25), '25 MB');
});

test('the warning: at this speed, a little, no test yet, and a connection that counts its data', () => {
  assert.deepEqual(warningOf(LAST[0], false), { title: 'This test uses a lot of data', text: 'About 440 MB at your speed. On a mobile hotspot that can cost you money.' });
  assert.deepEqual(warningOf({ downMbit: 40, upMbit: 10 }, false), { title: 'This test uses data', text: 'About 50 MB at your speed.' });
  assert.deepEqual(warningOf({ downMbit: 90, upMbit: 10 }, false).title, 'This test uses a lot of data');
  assert.equal(warningOf({ downMbit: 2000, upMbit: 900 }, false).text, 'About 1.5 GB at your speed. On a mobile hotspot that can cost you money.');
  assert.deepEqual(warningOf(undefined, false), { title: 'This test uses a lot of data', text: 'Up to 1.5 GB on a fast line, less on a slow one. On a mobile hotspot that can cost you money.' });
  assert.deepEqual(warningOf(LAST[0], true), { title: 'Your connection counts its data', text: 'So this test stops at 100 MB. The result is less exact.' });
});

test('before any test: the warning, the sentence and Start; no card and no list', () => {
  for (const t of [test0(), null]) {
    const v = speedView({ test: t, canRun: true, nowMs: NOW });
    assert.equal(v.phase, 'idle');
    assert.equal(v.card, null);
    assert.deepEqual(v.rows, []);
    assert.deepEqual(v.boxes, []);
    assert.equal(v.warn.title, 'This test uses a lot of data');
    assert.equal(v.intro, true);
    assert.equal(v.start, true);
    assert.equal(v.startWord, 'Start');
    assert.equal(v.stop, false);
    assert.equal(v.more, '');
  }
});

test('before the start the last test: its day, both numbers, the older ones in one line', () => {
  const one = view({ last: LAST.slice(0, 1) });
  assert.deepEqual(one.card, { what: 'Last test, today 09:40', big: '405', up: '37', before: '' });
  assert.equal(one.rows.length, 5);
  assert.equal(view({ last: LAST.slice(0, 2) }).card.before, 'Before that: 398 Mbit/s.');
  assert.equal(view({ last: LAST }).card.before, 'Before that: 398 and 407 Mbit/s.');
  assert.equal(view({ last: LAST.slice(1) }).card.what, 'Last test, yesterday 20:12');
  assert.equal(view({ last: LAST.slice(2) }).card.what, 'Last test, Thu 24 Dec, 08:03');
});

test('the list at each border', () => {
  const lit = (down, up) => needsOf(down, up, true).filter((r) => r.yes).map((r) => r.id);
  assert.deepEqual(lit(0.9, 3), ['game']);
  assert.deepEqual(lit(1, 0), ['music', 'game']);
  assert.deepEqual(lit(4.9, 3), ['music', 'game']);
  assert.deepEqual(lit(5, 2.9), ['music', 'game']);
  assert.deepEqual(lit(5, 3), ['music', 'call', 'game']);
  assert.deepEqual(lit(24.9, 3), ['music', 'call', 'game']);
  assert.deepEqual(lit(25, 3), ['music', 'call', 'film', 'game']);
  assert.deepEqual(lit(99, 3), ['music', 'call', 'film', 'game']);
  assert.deepEqual(lit(100, 3), ['music', 'call', 'film', 'family', 'game']);
  assert.deepEqual(lit(100, null), ['music', 'film', 'family', 'game']);   // the upload is not known yet
  assert.equal(needsOf(2, 1, true).find((r) => r.id === 'film').line, 'Not at this speed');
  assert.equal(needsOf(2, 1, false).find((r) => r.id === 'film').line, 'without waiting');
  assert.equal(needsOf(100, 3, true).find((r) => r.id === 'film').line, 'without waiting');
});

test('the time a game of 50 GB takes', () => {
  const time = (down) => needsOf(down, 3, true).at(-1).time;
  assert.equal(time(405), 'about 16 min');
  assert.equal(time(100000), 'about 1 min');
  assert.equal(time(40), 'about 3 hours');
  assert.equal(time(11), 'over 10 hours');
  assert.equal(time(0), '');
});

test('a running download: the box counts the seconds left, the number grows, Stop', () => {
  const v = view({ phase: 'SPEED_PHASE_DOWN', downMbit: 212.4, answerMs: 12, progress: 0.625, last: LAST }, { startedHere: true });
  assert.deepEqual(v.boxes, [{ name: 'Answer', value: '12 ms', now: false }, { name: 'Download', value: '3 s', now: true }, { name: 'Upload', value: '', now: false }]);
  assert.deepEqual(v.card, { what: 'Download', big: '212', up: '', before: '' });
  assert.equal(v.rows.find((r) => r.id === 'call').yes, false);
  assert.equal(v.rows.find((r) => r.id === 'family').yes, true);
  assert.equal(v.warn, null);
  assert.equal(v.intro, false);
  assert.equal(v.start, false);
  assert.equal(v.stop, true);
  assert.equal(v.said, '');
});

test('the seconds of a phase, and per cent on a connection that counts its data', () => {
  const box = (progress, metered) => view({ phase: 'SPEED_PHASE_DOWN', progress, metered }).boxes[1].value;
  assert.equal(box(0, false), '8 s');
  assert.equal(box(0.01, false), '8 s');
  assert.equal(box(0.5, false), '4 s');
  assert.equal(box(0.99, false), '1 s');
  assert.equal(box(1, false), '0 s');
  assert.equal(box(0.42, true), '42%');
});

test('a running upload: the download stands in its box, the upload number is the large one', () => {
  const v = view({ phase: 'SPEED_PHASE_UP', downMbit: 405, upMbit: 19, progress: 0.5 }, { startedHere: true });
  assert.equal(v.boxes[1].value, '405');
  assert.deepEqual(v.boxes[2], { name: 'Upload', value: '4 s', now: true });
  assert.equal(v.card.what, 'Upload');
  assert.equal(v.card.big, '19');
  assert.equal(v.rows.find((r) => r.id === 'call').yes, false);
});

test('a test another device started is shown, not started twice', () => {
  const v = view({ phase: 'SPEED_PHASE_DOWN', downMbit: 40, progress: 0.2 });
  assert.equal(v.start, false);
  assert.equal(v.stop, true);
  assert.equal(v.note, 'Another device started this test.');
});

test('a result: three boxes, both numbers, what another test costs, Test again, said once in words', () => {
  const v = view({ phase: 'SPEED_PHASE_DONE', downMbit: 405, upMbit: 37, answerMs: 12, progress: 1, words: 'x', last: LAST });
  assert.deepEqual(v.boxes.map((b) => b.value), ['12 ms', '405', '37']);
  assert.deepEqual(v.card, { what: 'Download', big: '405', up: '37', before: '' });
  assert.equal(v.rows.find((r) => r.id === 'call').yes, true);
  assert.equal(v.warn, null);
  assert.equal(v.intro, false);
  assert.equal(v.words, '');
  assert.equal(v.more, 'Another test uses about 440 MB.');
  assert.equal(v.said, 'Download 405, upload 37 megabits per second.');
  assert.equal(v.startWord, 'Test again');
  assert.equal(view({ phase: 'SPEED_PHASE_DONE', downMbit: 40, upMbit: 4, metered: true }).more, 'Another test uses up to 100 MB.');
});

test('a failed test says the words of the PC, keeps the warning, and Test again is the way on', () => {
  const v = view({ phase: 'SPEED_PHASE_FAILED', words: SPEED_FAILED, last: LAST });
  assert.equal(v.phase, 'failed');
  assert.equal(v.words, 'The test did not finish. Try again.');
  assert.deepEqual(v.boxes, []);
  assert.equal(v.card.big, '405');
  assert.equal(v.warn.title, 'This test uses a lot of data');
  assert.equal(v.startWord, 'Test again');
});

test('a device with no right to run: no warning, no Start and no Stop, and it says so', () => {
  const idle = view({ last: LAST }, { canRun: false });
  assert.equal(idle.start, false);
  assert.equal(idle.warn, null);
  assert.equal(idle.card.big, '405');
  assert.equal(idle.note, 'Not allowed on this device');
  const done = view({ phase: 'SPEED_PHASE_DONE', downMbit: 405, upMbit: 37 }, { canRun: false });
  assert.equal(done.more, '');
  const running = view({ phase: 'SPEED_PHASE_UP', upMbit: 3 }, { canRun: false });
  assert.equal(running.stop, false);
  assert.equal(running.note, 'Not allowed on this device');
});

test('the line keeps this page\'s own samples, at most 5 a second, the highest at the top', () => {
  let samples = addSample([], 0.5, 100);                       // opened in the middle: it starts there
  samples = addSample(samples, 0.505, 110);                    // too soon
  samples = addSample(samples, 0.53, 200);
  assert.deepEqual(samples, [[0.5, 100], [0.53, 200]]);
  assert.deepEqual(addSample(samples, NaN, 1), samples);
  assert.deepEqual(linePath(samples), { line: 'M150.0 30.0L159.0 9.0', area: 'M150.0 30.0L159.0 9.0L159.0 54L150.0 54Z' });
  assert.deepEqual(linePath([]), { line: '', area: '' });
});

test('the phone counts the day of a result from its own clock, minus the PC clock difference', () => {
  const offset = 3_600_000;   // the PC is an hour ahead
  assert.equal(timeWords(at(2026, 11, 28, 9, 40) + offset, NOW, offset), 'Today, 09:40');
  assert.equal(timeWords(at(2026, 11, 27, 23, 59), NOW), 'Yesterday, 23:59');
  assert.equal(timeWords(at(2026, 10, 30, 7, 5), NOW), 'Mon 30 Nov, 07:05');
});
