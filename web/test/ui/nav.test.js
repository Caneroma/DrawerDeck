import { test } from 'node:test';
import assert from 'node:assert/strict';
import { navMode } from '../../public/js/ui/nav.js';

test('phones in portrait get the bottom bar', () => {
  assert.equal(navMode({ width: 390, height: 844 }), 'bottom');
  assert.equal(navMode({ width: 360, height: 640 }), 'bottom');
});

test('landscape gets the rail, even on a short phone', () => {
  assert.equal(navMode({ width: 844, height: 390 }), 'rail');
  assert.equal(navMode({ width: 568, height: 320 }), 'rail');
});

test('widths above 700 px get the rail in portrait too', () => {
  assert.equal(navMode({ width: 820, height: 1180 }), 'rail');
  assert.equal(navMode({ width: 700, height: 1000 }), 'bottom');
  assert.equal(navMode({ width: 701, height: 1000 }), 'rail');
});
