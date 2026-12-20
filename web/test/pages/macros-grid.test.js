import { test } from 'node:test';
import assert from 'node:assert/strict';
import { macroColumns, macroGridSpec, MACRO_GRID } from '../../public/js/pages/macros-grid.js';

const usedWidth = (spec) => spec.columns * spec.keySizePx + spec.gapPx * (spec.columns - 1);

test('portrait phones get three columns at every width the app is built for', () => {
  for (const width of [320, 360, 411]) assert.equal(macroColumns(width, width * 2), 3, `width ${width}`);
});

test('landscape phones get five columns, and six from 800 px wide', () => {
  assert.equal(macroColumns(568, 320), 5);
  assert.equal(macroColumns(648, 360), 5);
  assert.equal(macroColumns(740, 411), 5);
  assert.equal(macroColumns(800, 411), 6);
});

test('tablets (shorter side 600 px or more) get four to six columns by width', () => {
  assert.equal(macroColumns(600, 1080), 5);
  assert.equal(macroColumns(840, 1512), 6);
  assert.equal(macroColumns(1024, 1843), 6);
  assert.equal(macroColumns(1080, 600), 6);
});

test('keys never go below 64 px at the listed sizes, and fit inside the gutters', () => {
  const cases = [[320, 640], [360, 780], [411, 823], [600, 1080], [840, 1512], [568, 320], [648, 360], [1080, 600]];
  for (const [width, height] of cases) {
    const spec = macroGridSpec({ widthPx: width, heightPx: height });
    assert.ok(spec.keySizePx >= 64, `${width}x${height} key ${spec.keySizePx}`);
    assert.ok(usedWidth(spec) <= width - 2 * MACRO_GRID.GUTTER_PX, `${width}x${height}`);
  }
});

test('keys stop growing at 120 px on large screens', () => {
  const spec = macroGridSpec({ widthPx: 2000, heightPx: 1200, gutterPx: 20 });
  assert.equal(spec.keySizePx, 120);
  assert.equal(spec.columns, 6);
});

test('degenerate sizes still give three columns and a positive key', () => {
  const spec = macroGridSpec({ widthPx: 0, heightPx: 0 });
  assert.equal(spec.columns, 3);
  assert.ok(spec.keySizePx >= 1);
});

test('the grid fits inside the gutters for every width', () => {
  for (let width = 200; width <= 1200; width += 7) {
    const spec = macroGridSpec({ widthPx: width, heightPx: width * 2, gutterPx: 20 });
    assert.ok(usedWidth(spec) <= width - 40, `width ${width}`);
  }
});
