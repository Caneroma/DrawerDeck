import { test } from 'node:test';
import assert from 'node:assert/strict';
import { planCardRows, rowGridStyle } from '../../public/js/ui/grid.js';

test('cards fill rows left to right and wrap', () => {
  const rows = planCardRows(['a', 'b', 'c', 'd', 'e'].map((id) => ({ id })), 2);
  assert.deepEqual(rows.map((row) => row.map((c) => c.id)), [['a', 'b'], ['c', 'd'], ['e']]);
});

test('a wide card takes a whole row and starts a new one', () => {
  const rows = planCardRows([{ id: 'a' }, { id: 'wide', span: 2 }, { id: 'b' }], 2);
  assert.deepEqual(rows.map((row) => row.map((c) => c.id)), [['a'], ['wide'], ['b']]);
});

test('a span wider than the grid is clamped to the grid', () => {
  const rows = planCardRows([{ id: 'a', span: 9 }, { id: 'b' }], 2);
  assert.deepEqual(rows.map((row) => row.map((c) => c.id)), [['a'], ['b']]);
});

test('the row style gives equal height cards in each row', () => {
  assert.deepEqual(rowGridStyle(2), {
    gridTemplateColumns: 'repeat(2, minmax(0, 1fr))',
    gridAutoRows: '1fr',
    alignItems: 'stretch',
  });
});

test('the column count never drops below one', () => {
  assert.equal(rowGridStyle(0).gridTemplateColumns, 'repeat(1, minmax(0, 1fr))');
  assert.equal(planCardRows([{ id: 'a' }, { id: 'b' }], 0).length, 2);
});
