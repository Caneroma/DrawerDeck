// Touchpad preferences: sensitivity and natural scroll, kept in this browser (localStorage).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { PREFS_KEY, createPrefs, readPrefs, sanitizePrefs, writePrefs } from '../../public/js/pages/touchpad-prefs.js';
import { memoryStorage } from '../../public/js/core/persist.js';

test('defaults are sensitivity 1.0 and natural scroll on, as in the app', () => {
  assert.deepEqual(sanitizePrefs({}), { sensitivity: 1, naturalScroll: true });
  assert.deepEqual(sanitizePrefs(null), { sensitivity: 1, naturalScroll: true });
});

test('sensitivity is clamped to 0.5 to 2.5 and snapped to tenths', () => {
  assert.equal(sanitizePrefs({ sensitivity: 9 }).sensitivity, 2.5);
  assert.equal(sanitizePrefs({ sensitivity: 0 }).sensitivity, 0.5);
  assert.equal(sanitizePrefs({ sensitivity: 1.26 }).sensitivity, 1.3);
  assert.equal(sanitizePrefs({ sensitivity: Number.NaN }).sensitivity, 1);
  assert.equal(sanitizePrefs({ sensitivity: '2' }).sensitivity, 1);
});

test('natural scroll must be a real boolean', () => {
  assert.equal(sanitizePrefs({ naturalScroll: false }).naturalScroll, false);
  assert.equal(sanitizePrefs({ naturalScroll: 'no' }).naturalScroll, true);
});

test('readPrefs ignores stored text that is not JSON', () => {
  const storage = memoryStorage();
  storage.setItem(PREFS_KEY, '{not json');
  assert.deepEqual(readPrefs(storage), { sensitivity: 1, naturalScroll: true });
});

test('writePrefs stores the sanitised values under the touchpad key, and readPrefs returns them', () => {
  const storage = memoryStorage();
  writePrefs(storage, { sensitivity: 7, naturalScroll: false });
  assert.deepEqual(readPrefs(storage), { sensitivity: 2.5, naturalScroll: false });
  assert.equal(PREFS_KEY, 'open-deck.touchpad');
});

test('a storage that throws is tolerated', () => {
  const broken = { getItem() { throw new Error('blocked'); }, setItem() { throw new Error('blocked'); } };
  assert.deepEqual(readPrefs(broken), { sensitivity: 1, naturalScroll: true });
  assert.doesNotThrow(() => writePrefs(broken, { sensitivity: 2, naturalScroll: true }));
});

test('createPrefs notifies subscribers after a change and stops on unsubscribe', () => {
  const prefs = createPrefs(memoryStorage());
  const seen = [];
  const stop = prefs.subscribe((value) => seen.push(value.sensitivity));
  prefs.set({ sensitivity: 1.5 });
  assert.deepEqual(seen, [1.5]);
  stop();
  prefs.set({ sensitivity: 2 });
  assert.deepEqual(seen, [1.5]);
  assert.deepEqual(prefs.get(), { sensitivity: 2, naturalScroll: true });
});
