// How many names of a row are mostly hidden: a name counts when less than half of it can be seen.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { unseen } from '../../public/js/look/core.js';

// six names 100 px wide, one after the other
const six = Array.from({ length: 6 }, (_, i) => [i * 100, 100]);

test('three names at the start: the last one is hidden', () => {
  assert.equal(unseen([[0, 100], [100, 100], [200, 100]], 0, 150), 1);
});

test('six names at the start, middle and end of a 250 px window', () => {
  assert.equal(unseen(six, 0, 250), 3);     // 3, 4, 5 hidden; 2 is half seen, so it is not counted
  assert.equal(unseen(six, 175, 250), 4);   // 0 and 5 hidden; 1 and 4 show a quarter each
  assert.equal(unseen(six, 350, 250), 3);   // 0, 1 and 2 hidden at the end
});

test('nothing hidden when all names fit', () => {
  assert.equal(unseen([[0, 100], [100, 100], [200, 100]], 0, 400), 0);
});

test('at least one while a name is cut, even if it is half seen or more', () => {
  assert.equal(unseen([[0, 100]], 0, 60), 1);
});
