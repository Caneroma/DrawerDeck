// The Gestures list of Settings: one table for the phone and the tablet, which must say the same gestures as the PC window's
// table (crates/desktop/src/shortcuts.rs, read here as text), and which drops what the device may not use (Touchpad off).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { GESTURE_GROUPS, gesturesShown } from '../../public/js/settings/gestures-list.js';

const RUST = new URL('../../../crates/desktop/src/shortcuts.rs', import.meta.url);

// the gestures of the PC window's table: its groups in order, each with the words of its gestures and its column (the
// left array first, then the right one)
function pcGestures() {
  const text = readFileSync(RUST, 'utf8');
  const start = text.indexOf('/// The gestures of the phone and the tablet');
  const end = text.indexOf('/// The words of a key, as its cap shows them.');
  assert.ok(start > 0 && end > start, 'the gestures table is in shortcuts.rs');
  const table = text.slice(start, end);
  const split = table.indexOf('pub const GESTURES_RIGHT');
  assert.ok(split > 0, 'the right column is in shortcuts.rs');
  const groupsIn = (text, column) => text.split('GestureGroup {').slice(1).filter((p) => /name: "/.test(p))
    .map((part) => ({ name: part.match(/name: "([^"]+)"/)[1], column, words: [...part.matchAll(/words: "([^"]+)"/g)].map((m) => m[1]) }));
  return [...groupsIn(table.slice(0, split), 'left'), ...groupsIn(table.slice(split), 'right')];
}

test('the phone and the tablet name the same gestures as the PC window, group by group', () => {
  const pc = pcGestures();
  assert.equal(pc.reduce((n, g) => n + g.words.length, 0), 15, 'the table of the PC window: 15 gestures');
  const ours = GESTURE_GROUPS.map((g) => ({ name: g.name, words: g.gestures.map((x) => x.words) }));
  for (const group of pc) {
    const same = ours.find((g) => g.name === group.name);
    assert.ok(same, `the group ${group.name} is on the phone too`);
    assert.deepEqual(same.words, group.words, `the gestures of ${group.name}`);
  }
  assert.equal(ours.length, pc.length, 'no group more than the PC window has');
});

test('a gesture is named once, and the list has the three-finger gesture with its change', () => {
  const words = GESTURE_GROUPS.flatMap((g) => g.gestures.map((x) => x.words));
  assert.equal(new Set(words).size, words.length);
  const three = GESTURE_GROUPS.flatMap((g) => g.gestures).find((x) => x.words.startsWith('Three fingers'));
  assert.equal(three.change, 'three', 'Change leads to the Three fingers sheet');
});

test('with the Touchpad switched off the list has no Touchpad, Numpad or Keyboard, and keeps the Deck and the calm clock', () => {
  const names = (ids) => gesturesShown(ids).map((g) => g.name);
  assert.deepEqual(names(['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad']), ['Deck', 'Touchpad', 'Keyboard', 'Numpad', 'Calm clock']);
  assert.deepEqual(names(['usage', 'system', 'macros', 'media']), ['Deck', 'Calm clock']);
  assert.deepEqual(names(['keyboard']), ['Deck', 'Keyboard', 'Numpad', 'Calm clock'], 'the keyboard page alone keeps its numpad and keyboard');
  assert.deepEqual(names(['touchpad']), ['Deck', 'Touchpad', 'Numpad', 'Calm clock']);
});

test('the tablet lays the list in two columns as the paper draws it: Deck, Numpad and Calm clock at the left, Touchpad and Keyboard at the right', () => {
  const column = (side) => GESTURE_GROUPS.filter((g) => g.column === side).map((g) => g.name);
  assert.deepEqual(column('left'), ['Deck', 'Numpad', 'Calm clock']);
  assert.deepEqual(column('right'), ['Touchpad', 'Keyboard']);
});

test('the PC window has the same two columns: its left array holds Deck, Numpad and Calm clock, its right one Touchpad and Keyboard', () => {
  const column = (side) => pcGestures().filter((g) => g.column === side).map((g) => g.name);
  assert.deepEqual(column('left'), ['Deck', 'Numpad', 'Calm clock']);
  assert.deepEqual(column('right'), ['Touchpad', 'Keyboard']);
});

test('Deck has the two talk gestures after the wheel: Hold to talk, and Slide up while you hold', () => {
  const deck = GESTURE_GROUPS.find((g) => g.name === 'Deck').gestures.map((g) => g.words);
  const at = deck.indexOf('Slide on a wheel or a slider: change it');
  assert.deepEqual(deck.slice(at + 1, at + 3), ['Hold to talk: the mic is open while you hold', 'Slide up while you hold: it stays open']);
});
