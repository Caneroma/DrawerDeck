// Keyboard page rules: key tables, chord and text events, backspace and the send limit.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  MEDIA_KEYS,
  SHORTCUTS,
  SPECIAL_KEYS,
  backspaceAction,
  keyChordEvent,
  sendTextAction,
  textInputEvent,
  textLimitState,
} from '../../public/js/pages/keyboard-model.js';

const ALLOWED = new Set([
  ...'abcdefghijklmnopqrstuvwxyz0123456789'.split(''),
  'enter', 'escape', 'tab', 'backspace', 'delete', 'insert', 'home', 'end', 'page_up', 'page_down',
  'up', 'down', 'left', 'right', 'space',
  ...Array.from({ length: 12 }, (_, i) => `f${i + 1}`),
  'volume_up', 'volume_down', 'mute', 'play_pause', 'next_track', 'prev_track', 'stop_media', 'print_screen',
]);

test('media keys keep the labels and wire names of the app, in order', () => {
  assert.deepEqual(MEDIA_KEYS, [
    { label: 'Previous', key: 'prev_track' },
    { label: 'Play/Pause', key: 'play_pause' },
    { label: 'Next', key: 'next_track' },
    { label: 'Vol down', key: 'volume_down' },
    { label: 'Vol up', key: 'volume_up' },
    { label: 'Mute', key: 'mute' },
  ]);
});

test('special keys map to the wire names the host accepts', () => {
  assert.deepEqual(SPECIAL_KEYS.map(([label]) => label), ['Esc', 'Tab', 'Enter', 'Backspace', 'Delete', 'Home', 'End', 'PgUp', 'PgDn', 'Up', 'Down', 'Left', 'Right']);
  assert.deepEqual(SPECIAL_KEYS.map(([, key]) => key), ['escape', 'tab', 'enter', 'backspace', 'delete', 'home', 'end', 'page_up', 'page_down', 'up', 'down', 'left', 'right']);
});

test('shortcuts are the app set, in order, with Control or Alt and allowed keys', () => {
  assert.deepEqual(SHORTCUTS.map((s) => [s.label, s.modifiers, s.key]), [
    ['Copy', ['MODIFIER_CTRL'], 'c'],
    ['Paste', ['MODIFIER_CTRL'], 'v'],
    ['Cut', ['MODIFIER_CTRL'], 'x'],
    ['Undo', ['MODIFIER_CTRL'], 'z'],
    ['Redo', ['MODIFIER_CTRL'], 'y'],
    ['Select All', ['MODIFIER_CTRL'], 'a'],
    ['Save', ['MODIFIER_CTRL'], 's'],
    ['Find', ['MODIFIER_CTRL'], 'f'],
    ['Alt+Tab', ['MODIFIER_ALT'], 'tab'],
  ]);
  for (const shortcut of SHORTCUTS) assert.ok(ALLOWED.has(shortcut.key), shortcut.key);
});

test('every key the page can send is one the host accepts', () => {
  for (const [, key] of SPECIAL_KEYS) assert.ok(ALLOWED.has(key), key);
  for (const media of MEDIA_KEYS) assert.ok(ALLOWED.has(media.key), media.key);
});

test('keyChordEvent builds a KeyChord input with its modifiers', () => {
  assert.deepEqual(keyChordEvent(['MODIFIER_CTRL'], 'c'), { keyChord: { modifiers: ['MODIFIER_CTRL'], key: 'c' } });
  assert.deepEqual(keyChordEvent([], 'escape'), { keyChord: { modifiers: [], key: 'escape' } });
});

test('textInputEvent builds a TextInput input with the exact text', () => {
  assert.deepEqual(textInputEvent('  hi\nthere '), { textInput: { text: '  hi\nthere ' } });
});

test('backspace removes the last code point from the buffer', () => {
  assert.deepEqual(backspaceAction('abc'), { kind: 'edit', text: 'ab' });
  assert.deepEqual(backspaceAction('a😀'), { kind: 'edit', text: 'a' });
  assert.deepEqual(backspaceAction('😀'), { kind: 'edit', text: '' });
  assert.deepEqual(backspaceAction('line1\nline2'), { kind: 'edit', text: 'line1\nline' });
});

test('backspace with an empty buffer sends a Backspace key to the PC', () => {
  assert.deepEqual(backspaceAction(''), { kind: 'host' });
});

test('sendTextAction returns the exact text, or null when it is empty', () => {
  assert.equal(sendTextAction(''), null);
  assert.equal(sendTextAction('   '), '   ');
  assert.equal(sendTextAction('  hello\nworld  '), '  hello\nworld  ');
});

test('text up to 4096 UTF-8 bytes can be sent in one go, longer text cannot', () => {
  assert.equal(textLimitState('a'.repeat(4096)), 'ok');
  assert.equal(textLimitState('a'.repeat(4097)), 'too-long');
  // Each emoji is four bytes, so 1024 of them is exactly the limit.
  assert.equal(textLimitState('😀'.repeat(1024)), 'ok');
  assert.equal(textLimitState('😀'.repeat(1025)), 'too-long');
  assert.equal(textLimitState(''), 'ok');
});
