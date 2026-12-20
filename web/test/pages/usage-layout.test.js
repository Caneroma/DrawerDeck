import { test } from 'node:test';
import assert from 'node:assert/strict';
import { usageColumns, contentWidth, fillRows } from '../../public/js/pages/usage-layout.js';
import { planCardRows } from '../../public/js/ui/grid.js';

test('a phone in portrait gets one column', () => {
  assert.equal(usageColumns(contentWidth(390)), 1);
  assert.equal(usageColumns(contentWidth(390), { landscape: false }), 1);
});

test('a tablet in portrait gets two columns and a wide desktop gets three', () => {
  assert.equal(usageColumns(contentWidth(820)), 2);
  assert.equal(usageColumns(contentWidth(1280)), 3);
  assert.equal(usageColumns(contentWidth(1280), { landscape: true }), 3);
});

test('landscape keeps two columns even when the width is narrow', () => {
  assert.equal(usageColumns(contentWidth(844) - 88, { landscape: true }), 2);
  assert.equal(usageColumns(300, { landscape: true }), 2);
});

test('the column count never goes below one or above three', () => {
  assert.equal(usageColumns(0), 1);
  assert.equal(usageColumns(-50), 1);
  assert.equal(usageColumns(5000), 3);
  assert.equal(usageColumns(Number.NaN), 1);
});

test('the content width is the page less both gutters', () => {
  assert.equal(contentWidth(390), 350);
  assert.equal(contentWidth(10), 0);
});

function spans(items, columns) {
  return fillRows(items, columns).map((item) => item.span);
}

test('a lone last card spans the full row', () => {
  const items = [{ id: 'a' }, { id: 'b' }, { id: 'c' }];
  assert.deepEqual(spans(items, 2), [1, 1, 2]);
});

test('an incomplete last row with two cards in three columns fills the row', () => {
  const items = [{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }, { id: 'e' }];
  assert.deepEqual(spans(items, 3), [1, 1, 1, 1, 2]);
});

test('rows that already fill the width keep their cards as they are', () => {
  assert.deepEqual(spans([{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }], 2), [1, 1, 1, 1]);
  assert.deepEqual(spans([{ id: 'a' }], 1), [1]);
});

test('a full width card takes its own row and the row before it is filled', () => {
  const items = [{ id: 'a' }, { id: 'b' }, { id: 'wide', span: 3 }];
  assert.deepEqual(spans(items, 3), [1, 2, 3]);
});

test('filled rows pack into the same rows the grid helper plans', () => {
  const items = [{ id: 'a' }, { id: 'b' }, { id: 'c' }, { id: 'd' }, { id: 'e' }];
  const rows = planCardRows(fillRows(items, 3), 3).map((row) => row.map((item) => item.id));
  assert.deepEqual(rows, [['a', 'b', 'c'], ['d', 'e']]);
});

test('the input items are not changed', () => {
  const items = [{ id: 'a' }];
  fillRows(items, 2);
  assert.equal(items[0].span, undefined);
});
