// Touchpad page sizing: buttons beside the pad in landscape, below it otherwise (InputLayout.kt).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { touchpadArrangement, touchpadHeight } from '../../public/js/pages/touchpad-layout.js';

test('a landscape window puts the buttons in a column beside the pad', () => {
  assert.equal(touchpadArrangement(844, 390), 'side');
});

test('a portrait or square window puts the buttons below the pad', () => {
  assert.equal(touchpadArrangement(390, 844), 'below');
  assert.equal(touchpadArrangement(600, 600), 'below');
});

test('the pad takes the visible height less the page padding, and never less than 200 px', () => {
  assert.equal(touchpadHeight(800, 16, 24), 760);
  assert.equal(touchpadHeight(390, 16, 24), 350);
  assert.equal(touchpadHeight(200, 16, 24), 200);
  assert.equal(touchpadHeight(0, 0, 0), 200);
});
