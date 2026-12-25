import { test } from 'node:test';
import assert from 'node:assert/strict';
import { FLICK_PX_S, TAP_PX, settleOpen, isTap, dragTo, startsOpen, saveOpen, lipWords, STORE_KEY } from '../../public/js/deck/drawer.js';

const memory = (value) => {
  const values = new Map(value === undefined ? [] : [[STORE_KEY, value]]);
  return { getItem: (key) => (values.has(key) ? values.get(key) : null), setItem: (key, v) => { values.set(key, String(v)); } };
};

test('a flick up opens, a flick down shuts, whatever the place it starts from', () => {
  assert.equal(settleOpen({ pos: 0.9, speed: -400 }), true);
  assert.equal(settleOpen({ pos: 0.1, speed: 400 }), false);
});

test('a flick must be faster than 0.35 px per ms; a slower move goes to the nearer end', () => {
  assert.equal(FLICK_PX_S, 350);
  assert.equal(settleOpen({ pos: 0.6, speed: -350 }), false);
  assert.equal(settleOpen({ pos: 0.6, speed: -351 }), true);
  assert.equal(settleOpen({ pos: 0.4, speed: 100 }), true);
  assert.equal(settleOpen({ pos: 0.6, speed: -100 }), false);
});

test('a finger that moved less than 5 px in either direction is a tap', () => {
  assert.equal(TAP_PX, 5);
  assert.equal(isTap(4), true);
  assert.equal(isTap(-4), true);
  assert.equal(isTap(5), false);
  assert.equal(isTap(-5), false);
});

test('the bar follows the finger 1 to 1 and never goes past either end', () => {
  assert.equal(dragTo(0, 50, 100), 50);
  assert.equal(dragTo(100, -30, 100), 70);
  assert.equal(dragTo(20, -50, 100), 0);
  assert.equal(dragTo(90, 40, 100), 100);
});

test('a device with nothing stored starts with the bar open, as it always was', () => {
  assert.equal(startsOpen(memory()), true);
  assert.equal(startsOpen(memory('open')), true);
  assert.equal(startsOpen(memory('shut')), false);
});

test('a storage that cannot be read starts open', () => {
  const broken = { getItem: () => { throw new Error('blocked'); }, setItem: () => { throw new Error('blocked'); } };
  assert.equal(startsOpen(broken), true);
  assert.doesNotThrow(() => saveOpen(broken, false));
});

test('whether the bar is open is remembered as it is left', () => {
  const store = memory();
  saveOpen(store, false);
  assert.equal(startsOpen(store), false);
  saveOpen(store, true);
  assert.equal(startsOpen(store), true);
});

test('the tab says Music, and Music, playing while something plays', () => {
  assert.equal(lipWords({ playing: true }), 'Music, playing');
  assert.equal(lipWords({ playing: false }), 'Music');
});
