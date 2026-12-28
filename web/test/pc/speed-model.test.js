// The speed test sheet as data (pc/speed-model.js): what each phase shows, which buttons a person may press, the last three
// tests with their day and time, and the notes (no right here, a test another device started, a metered connection). The
// words of a result come from the PC; nothing here decides a sentence. No DOM.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { speedView, timeWords, SPEED_INTRO, SPEED_FAILED } from '../../public/js/pc/speed-model.js';

const NOW = new Date(2026, 11, 28, 10, 0).getTime();   // Monday 28 December, 10:00 on this phone
const at = (y, m, d, h, min) => new Date(y, m, d, h, min).getTime();
const test0 = (over = {}) => ({
  phase: 'SPEED_PHASE_IDLE', downMbit: 0, upMbit: 0, answerMs: 0, progress: 0, words: '', last: [], metered: false, ...over,
});

test('the sheet says what the test does, and before any test it shows only Start', () => {
  const v = speedView({ test: test0(), canRun: true, nowMs: NOW });
  assert.equal(v.phase, 'idle');
  assert.equal(v.running, false);
  assert.equal(v.start, true);
  assert.equal(v.startWord, 'Start');
  assert.equal(v.stop, false);
  assert.equal(v.big, '');
  assert.equal(v.note, '');
  assert.equal(SPEED_INTRO, 'This downloads and sends about 100 MB of test data with a server of Cloudflare. It sees your internet address, like any website you visit.');
});

test('no news yet is the same as before any test', () => {
  const v = speedView({ test: null, canRun: true, nowMs: NOW });
  assert.equal(v.phase, 'idle');
  assert.equal(v.start, true);
});

test('a running download shows one large number that grows, its name, and Stop; no Start', () => {
  const v = speedView({ test: test0({ phase: 'SPEED_PHASE_DOWN', downMbit: 212.4, progress: 0.5 }), canRun: true, nowMs: NOW, startedHere: true });
  assert.equal(v.running, true);
  assert.equal(v.label, 'Download');
  assert.equal(v.big, '212');
  assert.equal(v.meter, 0.5);
  assert.equal(v.start, false);
  assert.equal(v.stop, true);
});

test('a running upload shows the upload number and its name', () => {
  const v = speedView({ test: test0({ phase: 'SPEED_PHASE_UP', downMbit: 412, upMbit: 19, progress: 0.5 }), canRun: true, nowMs: NOW, startedHere: true });
  assert.equal(v.label, 'Upload');
  assert.equal(v.big, '19');
});

test('a test another device started is shown, not started twice: it says so, and Start stays away', () => {
  const v = speedView({ test: test0({ phase: 'SPEED_PHASE_DOWN', downMbit: 40, progress: 0.2 }), canRun: true, nowMs: NOW, startedHere: false });
  assert.equal(v.running, true);
  assert.equal(v.start, false);
  assert.equal(v.stop, true);
  assert.equal(v.note, 'Another device started this test.');
});

test('a finished test shows both numbers, the answer, the sentence of the PC, and Test again', () => {
  const v = speedView({
    test: test0({
      phase: 'SPEED_PHASE_DONE', downMbit: 412, upMbit: 38, answerMs: 12, progress: 1, words: 'Fast enough for everything at once.',
      last: [{ atMs: at(2026, 11, 28, 9, 40), downMbit: 405, upMbit: 37, answerMs: 12 }],
    }),
    canRun: true,
    nowMs: NOW,
  });
  assert.equal(v.down, '412');
  assert.equal(v.up, '38');
  assert.equal(v.answer, 'It answers in 12 ms.');
  assert.equal(v.words, 'Fast enough for everything at once.');
  assert.equal(v.start, true);
  assert.equal(v.startWord, 'Test again');
  assert.equal(v.big, '');
});

test('the last three tests: the day and the time, and the two numbers', () => {
  const v = speedView({
    test: test0({
      phase: 'SPEED_PHASE_DONE', downMbit: 412, upMbit: 38, answerMs: 12, words: 'x',
      last: [
        { atMs: at(2026, 11, 28, 9, 40), downMbit: 405, upMbit: 37, answerMs: 12 },
        { atMs: at(2026, 11, 27, 20, 12), downMbit: 388, upMbit: 35, answerMs: 14 },
        { atMs: at(2026, 11, 24, 8, 3), downMbit: 412, upMbit: 38, answerMs: 11 },
      ],
    }),
    canRun: true,
    nowMs: NOW,
  });
  assert.deepEqual(v.last, [
    { when: 'Today, 09:40', numbers: '405 / 37 Mbit/s' },
    { when: 'Yesterday, 20:12', numbers: '388 / 35 Mbit/s' },
    { when: 'Thu 24 Dec, 08:03', numbers: '412 / 38 Mbit/s' },
  ]);
});

test('a failed test says that it did not finish, and Test again is the way on', () => {
  const v = speedView({ test: test0({ phase: 'SPEED_PHASE_FAILED', words: SPEED_FAILED, last: [] }), canRun: true, nowMs: NOW });
  assert.equal(v.phase, 'failed');
  assert.equal(v.words, 'The test did not finish. Try again.');
  assert.equal(v.start, true);
  assert.equal(v.startWord, 'Test again');
});

test('a device with no right to run: no Start and no Stop, and it says so', () => {
  const idle = speedView({ test: test0(), canRun: false, nowMs: NOW });
  assert.equal(idle.start, false);
  assert.equal(idle.note, 'Not allowed on this device');
  const running = speedView({ test: test0({ phase: 'SPEED_PHASE_UP', upMbit: 3 }), canRun: false, nowMs: NOW });
  assert.equal(running.stop, false);
  assert.equal(running.note, 'Not allowed on this device');
});

test('a metered connection says so before Start, and not while a test runs', () => {
  const before = speedView({ test: test0({ metered: true }), canRun: true, nowMs: NOW });
  assert.equal(before.note, 'This connection counts its data.');
  assert.equal(before.start, true);
  const running = speedView({ test: test0({ phase: 'SPEED_PHASE_DOWN', metered: true }), canRun: true, nowMs: NOW, startedHere: true });
  assert.equal(running.note, '');
});

test('the phone counts the day of a result from its own clock, minus the PC clock difference', () => {
  const offset = 3_600_000;   // the PC is an hour ahead
  assert.equal(timeWords(at(2026, 11, 28, 9, 40) + offset, NOW, offset), 'Today, 09:40');
  assert.equal(timeWords(at(2026, 11, 27, 23, 59), NOW), 'Yesterday, 23:59');
  assert.equal(timeWords(at(2026, 10, 30, 7, 5), NOW), 'Mon 30 Nov, 07:05');
});
