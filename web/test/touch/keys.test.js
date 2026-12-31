// The Keyboard page's key table: the order, the names the host accepts, and the shortcuts.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { KEYS, SHORTCUTS } from '../../public/js/touch/keys.js';
import { SPECIAL_KEYS } from '../../public/js/pages/keyboard-model.js';

const HOST_KEYS = new Set(SPECIAL_KEYS.map(([, key]) => key));

test('the key table has the twelve keys in their order', () => {
  assert.deepEqual(KEYS.map((k) => k.label ?? k.title), [
    'Esc', 'Tab', 'Enter', 'Backspace',
    'Home', 'Up arrow', 'End', 'Page up',
    'Left arrow', 'Down arrow', 'Right arrow', 'Page down',
  ]);
});

test('each key sends a name the host accepts', () => {
  for (const k of KEYS) assert.ok(HOST_KEYS.has(k.key), `unknown key name ${k.key}`);
});

test('Backspace is sent as backspace and Page up as page_up', () => {
  assert.equal(KEYS.find((k) => k.title === 'Backspace').key, 'backspace');
  assert.equal(KEYS.find((k) => k.label === 'Page up').key, 'page_up');
});

test('Delete is not on this page; the shortcuts do not send Backspace', () => {
  const names = KEYS.map((k) => k.key);
  assert.ok(names.includes('backspace'));
  assert.ok(!names.includes('delete'));
  for (const k of SHORTCUTS) assert.notEqual(k.key, 'backspace');
});

test('the shortcuts are in order and use Ctrl; Redo is Ctrl+Y', () => {
  assert.deepEqual(SHORTCUTS.map((s) => s.label), ['Copy', 'Paste', 'Cut', 'Undo', 'Redo', 'Select all']);
  for (const s of SHORTCUTS) assert.deepEqual(s.modifiers, ['MODIFIER_CTRL']);
  assert.equal(SHORTCUTS.find((s) => s.label === 'Redo').key, 'y');
  assert.equal(SHORTCUTS.find((s) => s.label === 'Select all').key, 'a');
});
