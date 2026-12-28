// What a tap on an app's info tile does: a button with rows opens its sheet before its action is looked at.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { tapKindOf } from '../../public/js/deck/info-tap-model.js';

test('tapKindOf: a button with rows opens its sheet, also when it has an action; dimmed or offline it does nothing', () => {
  const rows = { rows: true, acts: true, info: { rows: [] } };
  assert.equal(tapKindOf(rows, true), 'sheet');
  assert.equal(tapKindOf({ rows: true, info: { dimmed: true } }, true), 'none');
  assert.equal(tapKindOf(rows, false), 'none');
});

test('tapKindOf: an action button runs its action; a tile with neither, or no tile, does nothing', () => {
  assert.equal(tapKindOf({ acts: true, info: {} }, true), 'act');
  assert.equal(tapKindOf({ info: {} }, true), 'none');
  assert.equal(tapKindOf(undefined, true), 'none');
});
