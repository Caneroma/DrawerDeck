import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseRoute, routeHash } from '../../public/js/ui/router.js';

const ENABLED = ['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad'];

test('an empty hash opens the first enabled page', () => {
  assert.deepEqual(parseRoute('', ENABLED), { kind: 'page', page: 'usage' });
});

test('a page hash opens that page', () => {
  assert.deepEqual(parseRoute('#/media', ENABLED), { kind: 'page', page: 'media' });
});

test('an unknown or disabled page falls back to the first enabled page', () => {
  assert.deepEqual(parseRoute('#/nope', ENABLED), { kind: 'page', page: 'usage' });
  assert.deepEqual(parseRoute('#/media', ['usage', 'system']), { kind: 'page', page: 'usage' });
});

test('the settings hash opens settings', () => {
  assert.deepEqual(parseRoute('#/settings', ENABLED), { kind: 'settings', page: null });
});

test('a pairing fragment is left alone for the core to read', () => {
  assert.deepEqual(parseRoute('#pair=abc.def', ENABLED), { kind: 'pair', page: null });
  assert.deepEqual(parseRoute('#pair=', ENABLED), { kind: 'pair', page: null });
});

test('extra path segments and a query are ignored', () => {
  assert.deepEqual(parseRoute('#/system/extra', ENABLED), { kind: 'page', page: 'system' });
});

test('routeHash builds the hash for a page', () => {
  assert.equal(routeHash('usage'), '#/usage');
  assert.equal(routeHash('settings'), '#/settings');
});

test('an empty enabled list yields no page', () => {
  assert.deepEqual(parseRoute('', []), { kind: 'none', page: null });
});
