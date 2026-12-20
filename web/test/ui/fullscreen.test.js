import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fullscreenCapability, fullscreenLabel, showHomeScreenHint } from '../../public/js/ui/fullscreen.js';

test('standard Fullscreen API is detected first', () => {
  assert.deepEqual(fullscreenCapability({ fullscreenEnabled: true }), { supported: true, api: 'standard' });
});

test('the webkit prefix is detected when the standard flag is missing', () => {
  assert.deepEqual(fullscreenCapability({ webkitFullscreenEnabled: true }), { supported: true, api: 'webkit' });
});

test('no API means not supported', () => {
  assert.deepEqual(fullscreenCapability({ fullscreenEnabled: false, webkitFullscreenEnabled: false }),
    { supported: false, api: null });
  assert.deepEqual(fullscreenCapability({}), { supported: false, api: null });
  assert.deepEqual(fullscreenCapability(undefined), { supported: false, api: null });
});

test('the label follows the state', () => {
  assert.equal(fullscreenLabel({ supported: true, active: false }), 'Full screen');
  assert.equal(fullscreenLabel({ supported: true, active: true }), 'Exit full screen');
  assert.equal(fullscreenLabel({ supported: false, active: false }), null);
});

test('the Home Screen hint shows only where full screen is missing and the app is not installed', () => {
  assert.equal(showHomeScreenHint({ supported: false, standalone: false }), true);
  assert.equal(showHomeScreenHint({ supported: false, standalone: true }), false);
  assert.equal(showHomeScreenHint({ supported: true, standalone: false }), false);
});
