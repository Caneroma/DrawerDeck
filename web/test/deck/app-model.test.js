// The rules of the buttons of other programs: the counted time, the question before a tap, and what a row can do.
// Pure: tested without a page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { startedText, askOf, rowCanOf, splitRows, START_ALL, STOP_ALL, isAppKey, appKeyView, askKeyOf, noBreak } from '../../public/js/deck/app-model.js';

const PC = 1_800_000_000_000;

test('a running state counts from the PC clock: h:mm:ss as a value, m:ss as a word under an hour', () => {
  assert.equal(startedText(PC - 761_000, PC), '0:12:41');
  assert.equal(startedText(PC - 5_048_000, PC), '1:24:08');
  assert.equal(startedText(PC - 74_000, PC, { full: false }), '1:14');
  assert.equal(startedText(PC - 3_723_000, PC, { full: false }), '1:02:03');
});

test('a state that has not started, or a clock that is not known, counts nothing', () => {
  assert.equal(startedText(0, PC), '');
  assert.equal(startedText(PC, 0), '');
  assert.equal(startedText(PC + 5000, PC), '0:00:00');
});

test('the question is the PC\'s words, or empty when the tap runs at once', () => {
  assert.equal(askOf({ ask: 'Go live now?' }), 'Go live now?');
  assert.equal(askOf({ ask: '' }), '');
  assert.equal(askOf(undefined), '');
});

test('a row can start, stop or do nothing; the enum name or its number', () => {
  assert.equal(rowCanOf({ can: 'ROW_CAN_START' }), 'start');
  assert.equal(rowCanOf({ can: 2 }), 'stop');
  assert.equal(rowCanOf({ can: 'ROW_CAN_NONE' }), 'none');
  assert.equal(rowCanOf({}), 'none');
});

test('the rows for all of them are the two keys, the others are switches', () => {
  const rows = [{ id: 'a' }, { id: START_ALL }, { id: 'b' }, { id: STOP_ALL }];
  const { switches, all } = splitRows(rows);
  assert.deepEqual(switches.map((r) => r.id), ['a', 'b']);
  assert.deepEqual(all.map((r) => r.id), [START_ALL, STOP_ALL]);
});

test('an app key is an info button with no reading of its own: a game (with its picture) is not one', () => {
  assert.equal(isAppKey({ control: 'CONTROL_INFO', infoOf: '', iconHash: '' }), true);
  assert.equal(isAppKey({ control: 'CONTROL_INFO', infoOf: '', iconHash: 'h-moss' }), false);
  assert.equal(isAppKey({ control: 'CONTROL_INFO', infoOf: 'pulls' }), false);
  assert.equal(isAppKey({ control: 'CONTROL_BUTTON' }), false);
});

test('a lit app key is lit with its lamp and counts its time; the PC label replaces the name', () => {
  const v = appKeyView({ macro: { id: 'live', label: 'Live' }, info: { label: 'Go live', lit: true, startedMs: PC - 5_048_000, line: '' }, pcNow: PC });
  assert.deepEqual([v.state, v.lamp, v.time, v.name], ['on', true, '1:24:08', 'Go live']);
});

test('a running app key is the running key, a stopped-by-itself one the amber one, a dimmed one lies flat with only its words', () => {
  assert.equal(appKeyView({ macro: { id: 'p' }, info: { tone: 'INFO_TONE_RUNNING', line: 'Starting' }, pcNow: PC }).state, 'running');
  const amber = appKeyView({ macro: { id: 'm' }, info: { tone: 'INFO_TONE_WAITS', line: 'Stopped by itself' }, pcNow: PC });
  assert.deepEqual([amber.state, amber.word], ['auto', 'Stopped by itself']);
  const dim = appKeyView({ macro: { id: 'o', label: 'Print' }, info: { dimmed: true }, pcNow: PC });
  assert.deepEqual([dim.away, dim.word, dim.name], [true, '', 'Print']);
});

test('the question key says the PC word, else "Yes" as the protocol says', () => {
  assert.equal(askKeyOf({ askKey: 'Go live' }), 'Go live');
  assert.equal(askKeyOf({}), 'Yes');
});

test('a starting key has the moving lamp, a stopped-by-itself key the round amber lamp', () => {
  const starting = appKeyView({ macro: { id: 'p' }, info: { tone: 'INFO_TONE_RUNNING' }, pcNow: PC });
  const amber = appKeyView({ macro: { id: 'm' }, info: { tone: 'INFO_TONE_WAITS' }, pcNow: PC });
  assert.deepEqual([starting.state, starting.lamp], ['running', true]);
  assert.deepEqual([amber.state, amber.lamp], ['auto', true]);
});

test('a number and its unit stay on one line: a no-break space between them, in a state line', () => {
  assert.equal(noBreak('Running, 3 h'), 'Running, 3\u00a0h');
  assert.equal(noBreak('Stopped by itself'), 'Stopped by itself');
  assert.equal(appKeyView({ macro: { id: 'b' }, info: { tone: 'INFO_TONE_RUNNING', line: 'Running, 3 h' }, pcNow: PC }).word, 'Running, 3\u00a0h');
});

test('a key that acts and says FAILED rests dark red with the ring lamp; one that does not act stays the failed key', () => {
  const info = { tone: 'INFO_TONE_FAILED', line: 'Muted' };
  const rest = appKeyView({ macro: { id: 'mic', acts: true }, info, pcNow: PC });
  assert.deepEqual([rest.state, rest.color, rest.lamp, rest.warn, rest.word], ['ready', 'coral', true, true, 'Muted']);
  const failed = appKeyView({ macro: { id: 'ci' }, info, pcNow: PC });
  assert.deepEqual([failed.state, failed.color, failed.warn], ['failed', undefined, false]);
});

test('a key that rests coral shows its picture crossed out: its own crossed picture, or the picture with a line across', () => {
  const info = { tone: 'INFO_TONE_FAILED', line: 'Muted' };
  const mic = appKeyView({ macro: { id: 'mic', acts: true }, info, pcNow: PC, icon: 'microphone' });
  assert.deepEqual([mic.icon, mic.slash], ['microphone-slash', undefined]);
  const deaf = appKeyView({ macro: { id: 'deaf', acts: true }, info, pcNow: PC, icon: 'headphones' });
  assert.deepEqual([deaf.icon, deaf.slash], ['headphones', true]);
  const lit = appKeyView({ macro: { id: 'mic', acts: true }, info: { lit: true }, pcNow: PC, icon: 'microphone' });
  assert.equal(lit.icon, undefined);
});
