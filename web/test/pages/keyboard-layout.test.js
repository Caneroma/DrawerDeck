// Keyboard page sizing: split or stacked layout and the key grid columns (ported from InputLayout.kt).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { keyGridColumns, keyboardArrangement } from '../../public/js/pages/keyboard-layout.js';

test('a landscape window splits the entry from the keys', () => {
  assert.equal(keyboardArrangement(844, 390), 'split');
});

test('a portrait or square window stacks the entry above the keys', () => {
  assert.equal(keyboardArrangement(390, 844), 'stack');
  assert.equal(keyboardArrangement(600, 600), 'stack');
});

test('key grids have 3 columns below 480 px, 4 from 480 to 719 and 6 from 720', () => {
  assert.equal(keyGridColumns(0), 3);
  assert.equal(keyGridColumns(390), 3);
  assert.equal(keyGridColumns(479), 3);
  assert.equal(keyGridColumns(480), 4);
  assert.equal(keyGridColumns(719), 4);
  assert.equal(keyGridColumns(720), 6);
  assert.equal(keyGridColumns(1280), 6);
});
