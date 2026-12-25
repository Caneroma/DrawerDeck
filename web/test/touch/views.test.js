// Which views of the Touchpad and Keyboard page are on show. Both allowed: the tablet shows the pad and the keyboard
// side by side, and the phone shows the one chosen. Only one allowed: that one, and nothing to choose.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { viewsOf } from '../../public/js/touch/views.js';

const BOTH = { touchpad: true, keyboard: true };
const PAD = { touchpad: true, keyboard: false };
const KEYS = { touchpad: false, keyboard: true };

test('both allowed: both views are marked, and the phone shows the pad first', () => {
  assert.deepEqual(viewsOf(BOTH, 0), { both: true, keys: false });
});

test('both allowed: the keyboard is the one the phone shows when it was chosen', () => {
  assert.deepEqual(viewsOf(BOTH, 1), { both: true, keys: true });
});

test('only the pad allowed: the pad, even when the keyboard was chosen before', () => {
  assert.deepEqual(viewsOf(PAD, 1), { both: false, keys: false });
});

test('only the keyboard allowed: the keyboard alone', () => {
  assert.deepEqual(viewsOf(KEYS, 0), { both: false, keys: true });
});

test('nothing allowed: no view', () => {
  assert.deepEqual(viewsOf({ touchpad: false, keyboard: false }, 1), { both: false, keys: false });
});
