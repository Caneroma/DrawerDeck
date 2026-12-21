import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseRoute, routeHash } from '../../public/js/ui/router.js';

const ENABLED = ['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad'];

test('an empty hash and the home hash open home', () => {
  assert.deepEqual(parseRoute('', ENABLED), { kind: 'home', page: null });
  assert.deepEqual(parseRoute('#/', ENABLED), { kind: 'home', page: null });
  assert.deepEqual(parseRoute('#/?x=1', ENABLED), { kind: 'home', page: null });
});

test('a page hash opens that page', () => {
  assert.deepEqual(parseRoute('#/media', ENABLED), { kind: 'page', page: 'media' });
});

test('an unknown or disabled page falls back to home', () => {
  assert.deepEqual(parseRoute('#/nope', ENABLED), { kind: 'home', page: null });
  assert.deepEqual(parseRoute('#/media', ['usage', 'system']), { kind: 'home', page: null });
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

test('routeHash builds the hash for home, pages and settings', () => {
  assert.equal(routeHash(''), '#/');
  assert.equal(routeHash('usage'), '#/usage');
  assert.equal(routeHash('settings'), '#/settings');
});

test('home still opens with no enabled pages so its empty state can show', () => {
  assert.deepEqual(parseRoute('', []), { kind: 'home', page: null });
  assert.deepEqual(parseRoute('#/', []), { kind: 'home', page: null });
  assert.deepEqual(parseRoute('#/media', []), { kind: 'home', page: null });
});
