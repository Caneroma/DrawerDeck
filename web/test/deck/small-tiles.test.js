import { test } from 'node:test';
import assert from 'node:assert/strict';
import { splitLines, fitRows, stateKind, smallSteps, packedAfter, anyLongWord, PICTURE_STEPS, NAME_STEPS, PACKED_PICTURE, PACKED_NAMES, PACKED_LAST_NAMES } from '../../public/js/deck/small.js';
import { wordsOf } from '../../public/js/look/core.js';

test('as many whole words as fit stand on the first line, the rest on the second', () => {
  // "Visual Studio Code" at 66 px: "Visual" fits, "Visual Studio" does not; "Studio Code" is the second line
  assert.deepEqual(splitLines([37, 42, 32], { space: 3.5, room: 66, lines: 2 }), [[0], [1, 2]]);
});

test('a name that fits one line has one line', () => {
  assert.deepEqual(splitLines([37, 42], { space: 3.5, room: 100, lines: 2 }), [[0, 1]]);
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

test('a name whose words all fit on its lines is whole, with no cut line', () => {
  assert.deepEqual(fitRows([44, 21], { space: 3, dots: 8, room: 66, lines: 2 }), { whole: true, rows: [{ ids: [0], cut: false }, { ids: [1], cut: false }] });
});

test('a line that gives up its last word ends in … and the name is not whole', () => {
  // three words on one line: the last one goes, "…" takes its place
  assert.deepEqual(fitRows([30, 30, 30], { space: 3, dots: 8, room: 50, lines: 1 }), { whole: false, rows: [{ ids: [0], cut: true }] });
});

test('a single word too long for its line stays on it, and the name is not whole', () => {
  assert.deepEqual(fitRows([150], { space: 3, dots: 8, room: 66, lines: 2 }), { whole: false, rows: [{ ids: [0], cut: false }] });
});

test('a name is split into words and the spaces between them', () => {
  assert.deepEqual(wordsOf('Visual Studio  Code'), ['Visual', ' ', 'Studio', '  ', 'Code']);
  assert.deepEqual(wordsOf('Mail'), ['Mail']);
  assert.deepEqual(wordsOf(''), []);
  assert.deepEqual(wordsOf(undefined), []);
});

test('the state of a key is none, a lamp (On or Off alone) or a word (anything else, the time included)', () => {
  assert.equal(stateKind({ word: '', time: '' }), 'none');
  assert.equal(stateKind({ word: 'On', time: '' }), 'lamp');
  assert.equal(stateKind({ word: 'Off', time: '' }), 'lamp');
  assert.equal(stateKind({ word: 'Failed', time: '' }), 'word');
  assert.equal(stateKind({ word: 'Running', time: '44:27' }), 'word');
  assert.equal(stateKind({ word: '', time: '44:27' }), 'word');
});

test('the picture steps down to 18 and then 16 px; a tablet name steps down to 16 and then 14 px', () => {
  assert.deepEqual(PICTURE_STEPS, [18, 16]);
  assert.deepEqual(NAME_STEPS, [16, 14]);
});

// widths at 13 px in the deck's font (Rubik 500, measured in Chromium at 12 px, times 13/12): [name, first word, second word]
const k = 13 / 12;
const TWO_WORDS = [['Discord mic', 44.2, 20.8], ['Discord sound', 44.2, 35.8], ['Print server', 28.6, 36.9], ['Lock PC', 27.4, 16.1], ['Dev server', 22, 36.9],
  ['Mail test', 22.9, 23.6], ['Old test', 18.9, 23.6], ['Game mode', 33, 32.2], ['Night light', 31.7, 26.4]];
// the room of a name on a tile of that width: the tile less the padding of its cap
const ROOMS = [[66, 49], [79, 62], [84, 66]];

test('two-word names on two lines at 13 px: every word whole on a phone tile of 66, 79 and 84 px', () => {
  for (const [tile, room] of ROOMS) {
    for (const [name, a, b] of TWO_WORDS) {
      const fit = fitRows([a * k, b * k], { space: 2.7 * k, dots: 8.1 * k, room, lines: 2 });
      assert.equal(fit.whole, true, `${name} at ${tile}`);
      assert.deepEqual(fit.rows.flatMap((row) => row.ids), [0, 1], `${name} at ${tile}`);
    }
  }
});

test('a word too long for the room is not whole, however many lines there are', () => {
  const fit = fitRows([27.3 * k, 56.1 * k], { space: 2.7 * k, dots: 8.1 * k, room: 49, lines: 2 });
  assert.equal(fit.whole, false);
});

test('a phone\'s 1x1 key tries its picture steps first, then the packed layout with 13, 12 and 11.5 px names', () => {
  // a tile of 84 to 100 px: the picture 22 px and its steps, the name 13 px
  assert.deepEqual(smallSteps({ pic0: 22, name0: 13, tablet: false }), [
    { pic: 22, name: 13, packed: false }, { pic: 18, name: 13, packed: false }, { pic: 16, name: 13, packed: false },
    { pic: 16, name: 13, packed: true }, { pic: 16, name: 12, packed: true }, { pic: 16, name: 11.5, packed: true },
  ]);
});

test('a phone\'s tile under 66 px starts packed at its 12 px name: 12 and then 11.5 px', () => {
  assert.deepEqual(smallSteps({ pic0: 16, name0: 12, tablet: false }), [
    { pic: 16, name: 12, packed: false }, { pic: 16, name: 12, packed: true }, { pic: 16, name: 11.5, packed: true },
  ]);
});

test('a tablet\'s 1x1 key steps its picture, then its name, and is never packed', () => {
  assert.deepEqual(smallSteps({ pic0: 40, name0: 19, tablet: true }), [
    { pic: 40, name: 19, packed: false }, { pic: 40, name: 16, packed: false }, { pic: 40, name: 14, packed: false },
  ]);
  assert.equal(smallSteps({ pic0: 22, name0: 13, tablet: true }).some((s) => s.packed), false);
});

test('the plain steps come first and the packed ones after them: the packed class goes again when the plain step fits', () => {
  const steps = smallSteps({ pic0: 20, name0: 13, tablet: false });
  const first = steps.findIndex((s) => s.packed);
  assert.ok(first > 0, 'a packed step comes after the plain ones');
  assert.equal(steps.slice(0, first).every((s) => !s.packed), true);
  assert.equal(steps.slice(first).every((s) => s.packed), true);
  assert.equal(steps.at(-1).pic, PACKED_PICTURE);
  assert.deepEqual(PACKED_NAMES, [13, 12, 11.5]);
});

test('the packed names end at 11.5 px; 11 and 10.5 px come after it only when a single word is too wide for its line', () => {
  assert.deepEqual(PACKED_LAST_NAMES, [11, 10.5]);
  const last = { pic: PACKED_PICTURE, name: 11.5, packed: true };
  assert.deepEqual(packedAfter(last, { whole: false, long: true }), [
    { pic: PACKED_PICTURE, name: 11, packed: true }, { pic: PACKED_PICTURE, name: 10.5, packed: true },
  ]);
  // lines or height that do not fit are no reason: a line is not saved at a smaller name
  assert.deepEqual(packedAfter(last, { whole: false, long: false }), []);
  // only at 11.5 px: a packed 12 or 13 px name that does not fit goes on to 11.5, not to 11
  assert.deepEqual(packedAfter({ pic: PACKED_PICTURE, name: 12, packed: true }, { whole: false, long: true }), []);
  assert.deepEqual(packedAfter({ pic: 16, name: 13, packed: false }, { whole: false, long: true }), []);
});

test('a word is too wide when it is wider than the room of its line', () => {
  assert.equal(anyLongWord([30, 40], 66), false);
  assert.equal(anyLongWord([30, 80], 66), true);
  assert.equal(anyLongWord([], 66), false);
});
