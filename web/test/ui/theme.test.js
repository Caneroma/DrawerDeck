import { test } from 'node:test';
import assert from 'node:assert/strict';
import { resolveThemeId, THEME_STORAGE_KEY } from '../../public/js/ui/theme.js';

test('a stored id that exists is used', () => {
  assert.equal(resolveThemeId('dracula'), 'dracula');
});

test('a missing or unknown id falls back to the default theme', () => {
  assert.equal(resolveThemeId(null), 'deck');
  assert.equal(resolveThemeId(''), 'deck');
  assert.equal(resolveThemeId('neon-pink'), 'deck');
});

test('the storage key is stable', () => {
  assert.equal(THEME_STORAGE_KEY, 'open-deck-web.theme');
});
