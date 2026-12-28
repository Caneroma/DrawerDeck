import { test } from 'node:test';
import assert from 'node:assert/strict';
import { splitLines, linesFor, nameLayout, stateKind, fitRows } from '../../public/js/deck/small.js';
import { wordsOf } from '../../public/js/look/core.js';

test('as many whole words as fit stand on the first line, the rest on the second', () => {
  // "Visual Studio Code" at 66 px: "Visual" fits, "Visual Studio" does not; "Studio Code" is the second line
  assert.deepEqual(splitLines([37, 42, 32], { space: 3.5, room: 66, lines: 2 }), [[0], [1, 2]]);
});

test('a name that fits one line has one line', () => {
  assert.deepEqual(splitLines([37, 42], { space: 3.5, room: 100, lines: 2 }), [[0, 1]]);
});

test('a single word too long for the tile stays on one line: it is cut, not wrapped', () => {
  assert.deepEqual(splitLines([150], { space: 3.5, room: 66, lines: 2 }), [[0]]);
});

test('the second line takes all the rest, however many words there are', () => {
  assert.deepEqual(splitLines([30, 30, 30, 30], { space: 4, room: 66, lines: 2 }), [[0, 1], [2, 3]]);
});

test('one line only: every word on it, the end is cut', () => {
  assert.deepEqual(splitLines([37, 42, 32], { space: 3.5, room: 66, lines: 1 }), [[0, 1, 2]]);
});

test('no words, no lines', () => {
  assert.deepEqual(splitLines([], { space: 3.5, room: 66, lines: 2 }), []);
});

test('a tile of 66 px and more has two lines of name; under 66 one', () => {
  assert.equal(linesFor(84), 2);
  assert.equal(linesFor(66), 2);
  assert.equal(linesFor(65.9), 1);
});

test('a name is split into words and the spaces between them', () => {
  assert.deepEqual(wordsOf('Visual Studio  Code'), ['Visual', ' ', 'Studio', '  ', 'Code']);
  assert.deepEqual(wordsOf('Mail'), ['Mail']);
  assert.deepEqual(wordsOf(''), []);
  assert.deepEqual(wordsOf(undefined), []);
});

test('a two-line name that fails: one line of name, and the word Failed under it', () => {
  assert.deepEqual(nameLayout({ tile: 84, state: 'word', fits: true }), { lines: 1, state: true });
});

test('a two-line name that runs: one line of name, and the time under it', () => {
  assert.deepEqual(nameLayout({ tile: 76, state: 'word', fits: true }), { lines: 1, state: true });
});

test('a two-line name that is On: two lines of name, and the lamp says it, so the state line is left out', () => {
  assert.deepEqual(nameLayout({ tile: 84, state: 'lamp', fits: true }), { lines: 2, state: false });
});

test('back to nothing: two lines of name and no state line', () => {
  assert.deepEqual(nameLayout({ tile: 84, state: 'none', fits: true }), { lines: 2, state: false });
  assert.deepEqual(nameLayout({ tile: 60, state: 'none', fits: true }), { lines: 1, state: false });
});

test('under 66 px one line of name, with its state under it', () => {
  assert.deepEqual(nameLayout({ tile: 60, state: 'lamp', fits: true }), { lines: 1, state: true });
});

test('a tablet tile of 100 px and more: two lines and the state when they fit, else one line of name with the state', () => {
  assert.deepEqual(nameLayout({ tile: 150, state: 'word', fits: true }), { lines: 2, state: true });
  assert.deepEqual(nameLayout({ tile: 150, state: 'word', fits: false }), { lines: 1, state: true });
  assert.deepEqual(nameLayout({ tile: 150, state: 'lamp', fits: false }), { lines: 1, state: true });
  assert.deepEqual(nameLayout({ tile: 150, state: 'none', fits: false }), { lines: 1, state: false });
});

test('the state of a key is none, a lamp (On or Off alone) or a word (anything else, the time included)', () => {
  assert.equal(stateKind({ word: '', time: '' }), 'none');
  assert.equal(stateKind({ word: 'On', time: '' }), 'lamp');
  assert.equal(stateKind({ word: 'Off', time: '' }), 'lamp');
  assert.equal(stateKind({ word: 'Failed', time: '' }), 'word');
  assert.equal(stateKind({ word: 'Running', time: '44:27' }), 'word');
  assert.equal(stateKind({ word: '', time: '44:27' }), 'word');
});

// widths at 12 px in the deck's font (Rubik 500, measured in Chromium): [name, first word, second word]
const TWO_WORDS = [['Discord mic', 44.2, 20.8], ['Discord sound', 44.2, 35.8], ['Print server', 28.6, 36.9], ['Lock PC', 27.4, 16.1], ['Dev server', 22, 36.9],
  ['Mail test', 22.9, 23.6], ['Old test', 18.9, 23.6], ['Game mode', 33, 32.2], ['Night light', 31.7, 26.4], ['Stop recording', 27.3, 56.1]];
// the room of a name on a tile of that width: the tile less the padding of its cap
const ROOMS = [[61, 49], [71, 59], [78, 64], [84, 66]];

test('two-word names on two lines: no word is cut at 61, 71, 78 and 84 px, a long word takes a smaller step', () => {
  for (const [tile, room] of ROOMS) {
    for (const [name, a, b] of TWO_WORDS) {
      const fit = fitRows([a, b], { space: 2.7, dots: 8.1, room, lines: 2, size: 12 });
      assert.deepEqual(fit.rows.flatMap((row) => row.ids), [0, 1], `${name} at ${tile}`);
      assert.ok(fit.rows.every((row) => !row.cut), `${name} at ${tile}`);
      for (const { ids } of fit.rows) assert.ok(ids.reduce((sum, i) => sum + [a, b][i], (ids.length - 1) * 2.7) * fit.size / 12 <= room, `${name} at ${tile}`);
      assert.equal(fit.size, name === 'Stop recording' && tile === 61 ? 10 : 12, `${name} at ${tile}`);
    }
  }
});

test('one line: a smaller step first; where even the smallest is too wide, whole words are left off', () => {
  const at = (room) => fitRows([44.2, 20.8], { space: 2.7, dots: 8.1, room, lines: 1, size: 12 });
  assert.deepEqual(at(59), { size: 10, rows: [{ ids: [0, 1], cut: false }] });
  assert.deepEqual(at(49), { size: 10, rows: [{ ids: [0], cut: true }] });
});
