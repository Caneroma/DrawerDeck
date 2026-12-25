// The tablet column: the AI limits box is shown whole or not at all. It is shown only when its heading and at least two
// of its lines (or all of them, when there are fewer) fit in the room the column has left after the chats.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { limitsFit } from '../../public/js/deck/side-fit.js';

test('the limits box fits when its padding, heading and two lines with their gaps are in the room', () => {
  // padding 28, heading 30, gaps 10, lines 60 each: 28 + 30 + (10 + 60) + (10 + 60) = 198
  assert.equal(limitsFit({ room: 198, pad: 28, head: 30, rows: [60, 60, 60], gap: 10 }), true);
  assert.equal(limitsFit({ room: 197, pad: 28, head: 30, rows: [60, 60, 60], gap: 10 }), false, 'one pixel short: not at all');
});

test('a box with one line needs only that line, and a box with no lines needs only its heading', () => {
  assert.equal(limitsFit({ room: 128, pad: 28, head: 30, rows: [60], gap: 10 }), true);
  assert.equal(limitsFit({ room: 127, pad: 28, head: 30, rows: [60], gap: 10 }), false);
  assert.equal(limitsFit({ room: 58, pad: 28, head: 30, rows: [], gap: 10 }), true);
});

test('lines past the second do not count: a box of six lines needs two of them', () => {
  const six = [60, 60, 60, 60, 60, 60];
  assert.equal(limitsFit({ room: 198, pad: 28, head: 30, rows: six, gap: 10 }), true);
});

test('no room at all: nothing fits', () => {
  assert.equal(limitsFit({ room: 0, pad: 28, head: 30, rows: [60], gap: 10 }), false);
  assert.equal(limitsFit({ room: -40, pad: 28, head: 30, rows: [], gap: 10 }), false);
});
