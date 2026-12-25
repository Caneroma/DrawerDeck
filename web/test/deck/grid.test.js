import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fieldFor, arrangementOf } from '../../public/js/deck/grid.js';

const macro = (id, phonePlace, tabletPlace) => ({ id, phonePlace, tabletPlace });
const ids = (arrangement) => arrangement.macros.map((m) => m.id);

test('a phone takes the phone places, from 600 wide the tablet places, and a window with its own columns none', () => {
  assert.equal(fieldFor(390, 844), 'phonePlace');
  assert.equal(fieldFor(599, 900), 'phonePlace');
  assert.equal(fieldFor(600, 900), 'tabletPlace');
  assert.equal(fieldFor(1280, 800), 'tabletPlace');
  assert.equal(fieldFor(844, 390), null, 'a phone on its side');
  assert.equal(fieldFor(320, 700), null, 'two columns only');
});

test('a page that was not arranged keeps the order of the PC and no places', () => {
  const macros = [macro('b'), macro('a')];
  const shown = arrangementOf(macros, 'phonePlace');
  assert.deepEqual(ids(shown), ['b', 'a']);
  assert.equal(shown.columns, null);
  assert.equal(shown.places, null);
});

test('an arranged page stands at its places, in the order it is read, with the columns of its arrangement', () => {
  const macros = [macro('low', { row: 2, column: 1 }), macro('second', { row: 0, column: 2 }), macro('first', { row: 0, column: 0 })];
  const shown = arrangementOf(macros, 'phonePlace');
  assert.deepEqual(ids(shown), ['first', 'second', 'low']);
  assert.equal(shown.columns, 3);
  assert.deepEqual(shown.places.get('low'), { row: 2, column: 1 });
});

test('a tablet fills in order where only the phone was arranged', () => {
  const macros = [macro('b', { row: 1, column: 0 }), macro('a', { row: 0, column: 0 })];
  const shown = arrangementOf(macros, 'tabletPlace');
  assert.deepEqual(ids(shown), ['b', 'a']);
  assert.equal(shown.columns, null);
});

test('a phone on its side reads an arranged page row by row, without its gaps', () => {
  const macros = [macro('b', { row: 3, column: 0 }), macro('a', { row: 0, column: 2 })];
  const shown = arrangementOf(macros, null);
  assert.deepEqual(ids(shown), ['a', 'b']);
  assert.equal(shown.places, null);
});
