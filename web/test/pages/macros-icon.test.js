import { test } from 'node:test';
import assert from 'node:assert/strict';
import { macroIconText, macroIconSizePx, macroIconHasImage, loadMacroIcon } from '../../public/js/pages/macros-icon.js';

test('the host symbol is shown as written', () => {
  assert.equal(macroIconText('💻', 'Terminal', 'terminal'), '💻');
  assert.equal(macroIconText(' GIT ', 'Git', 'git'), 'GIT');
});

test('a blank symbol falls back to the first letter of the label, then of the id, then a question mark', () => {
  assert.equal(macroIconText('', 'backup', 'b1'), 'B');
  assert.equal(macroIconText('   ', ' backup ', 'b1'), 'B');
  assert.equal(macroIconText('', '', 'lock_screen'), 'L');
  assert.equal(macroIconText('', '', ''), '?');
  assert.equal(macroIconText('', '🚀 launch', 'x'), '🚀');
});

test('the symbol size steps down for longer text and never drops below 10 px', () => {
  assert.equal(macroIconSizePx('A', 84), 35);
  assert.equal(macroIconSizePx('A', 100), 42);
  assert.equal(macroIconSizePx('A', 120), 50);
  const one = macroIconSizePx('A', 100);
  const two = macroIconSizePx('AB', 100);
  const three = macroIconSizePx('ABC', 100);
  const four = macroIconSizePx('ABCD', 100);
  assert.ok(one > two && two > three && three > four);
  assert.ok(four >= 20);
  assert.equal(macroIconSizePx('ABCD', 1), 10);
});

test('a symbol of up to four characters fits inside 80 percent of the key', () => {
  for (let key = 84; key <= 120; key += 1) {
    for (let length = 1; length <= 4; length += 1) {
      const width = macroIconSizePx('W'.repeat(length), key) * 0.6 * length;
      assert.ok(width <= key * 0.8, `length ${length} at key ${key}`);
    }
  }
});

test('the size counts code points, not UTF-16 units', () => {
  assert.equal(macroIconSizePx('💻', 100), macroIconSizePx('A', 100));
});

test('an image is only requested when the PC sends an icon hash', () => {
  assert.equal(macroIconHasImage({ id: 'a' }), false);
  assert.equal(macroIconHasImage({ id: 'a', iconHash: '' }), false);
  assert.equal(macroIconHasImage({ id: 'a', iconHash: 'abc123' }), true);
});

test('loadMacroIcon asks the store only when there is a hash, and returns null when the store has none', async () => {
  const calls = [];
  const fake = {
    async getMacroIcon(id) {
      calls.push(id);
      return id === 'with' ? { mime: 'image/png', data: new Uint8Array([1, 2]) } : null;
    },
  };
  assert.equal(await loadMacroIcon(fake, { id: 'none' }), null);
  assert.deepEqual(calls, []);
  assert.equal(await loadMacroIcon(fake, { id: 'missing', iconHash: 'h1' }), null);
  assert.deepEqual(calls, ['missing']);
  const icon = await loadMacroIcon(fake, { id: 'with', iconHash: 'h2' });
  assert.equal(icon.mime, 'image/png');
  assert.deepEqual(calls, ['missing', 'with']);
});

test('a store that fails leaves the symbol in place', async () => {
  const broken = { async getMacroIcon() { throw new Error('no connection'); } };
  assert.equal(await loadMacroIcon(broken, { id: 'x', iconHash: 'h' }), null);
});

test('loadMacroIcon passes the icon hash, so a changed icon is looked up again', async () => {
  const seen = [];
  const fake = {
    async getMacroIcon(id, hash) {
      seen.push([id, hash]);
      return null;
    },
  };
  await loadMacroIcon(fake, { id: 'git', iconHash: 'aaaaaaaaaaaaaaaa' });
  await loadMacroIcon(fake, { id: 'git', iconHash: 'bbbbbbbbbbbbbbbb' });
  assert.deepEqual(seen, [
    ['git', 'aaaaaaaaaaaaaaaa'],
    ['git', 'bbbbbbbbbbbbbbbb'],
  ]);
});
