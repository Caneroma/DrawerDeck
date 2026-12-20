import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pushSample, sparklinePoints, curveSegments, HISTORY_LENGTH } from '../../public/js/pages/system-chart.js';

test('history keeps the last 60 samples and clamps each one to 0 to 100', () => {
  let history = [];
  for (let i = 0; i < 70; i += 1) history = pushSample(history, i);
  assert.equal(history.length, HISTORY_LENGTH);
  assert.equal(history[0], 10);
  assert.equal(history[59], 69);
  assert.equal(pushSample([], 140)[0], 100);
  assert.equal(pushSample([], -4)[0], 0);
  assert.equal(pushSample([], Number.NaN)[0], 0);
});

test('an empty history has no points and one sample has a single dot at the right', () => {
  assert.deepEqual(sparklinePoints([], 300, 40), []);
  const one = sparklinePoints([50], 300, 40);
  assert.equal(one.length, 1);
  assert.equal(one[0].x, 297);
  assert.equal(one[0].y, 40 - 3 - 0.5 * 34);
});

test('points run from the left pad to the right pad and map 0 to the bottom and 100 to the top', () => {
  const points = sparklinePoints([0, 100], 300, 40);
  assert.equal(points[0].x, 3);
  assert.equal(points[1].x, 297);
  assert.equal(points[0].y, 37);
  assert.equal(points[1].y, 3);
});

test('curve segments pass through the midpoints and end on the last point', () => {
  const points = [{ x: 0, y: 0 }, { x: 10, y: 10 }, { x: 20, y: 0 }];
  const segments = curveSegments(points);
  assert.equal(segments.length, 2);
  assert.deepEqual(segments[0], { cx: 10, cy: 10, x: 15, y: 5 });
  assert.deepEqual(segments[1], { cx: null, cy: null, x: 20, y: 0 });
  assert.deepEqual(curveSegments([{ x: 0, y: 0 }]), []);
});
