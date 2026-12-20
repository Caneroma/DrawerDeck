// Port of android InputHelpersTest (PointerAccumulator): remainders, clamps and guards.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createAccumulator } from '../../public/js/pages/gestures-accumulator.js';

test('addMove truncates toward zero and keeps remainders', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addMove(0.4, -0.4), [0, 0]);
  assert.deepEqual(acc.addMove(0.8, -0.8), [1, -1]);
  assert.deepEqual(acc.addMove(0.1, -0.1), [0, 0]);
  assert.deepEqual(acc.addMove(0.8, -0.8), [1, -1]);
});

test('addMove clamps to 1000 and drops the excess', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addMove(5000, -5000), [1000, -1000]);
  assert.deepEqual(acc.addMove(0, 0), [0, 0]);
  const neg = createAccumulator();
  assert.deepEqual(neg.addMove(-5000, 5000), [-1000, 1000]);
  assert.deepEqual(neg.addMove(0, 0), [0, 0]);
});

test('addMove ignores non-finite input', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addMove(Number.NaN, Infinity), [0, 0]);
  assert.deepEqual(acc.addMove(-Infinity, Number.NaN), [0, 0]);
  assert.deepEqual(acc.addMove(3, 4), [3, 4]);
});

test('addScroll accumulates whole notches with direction', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addScroll(0, 25, 40), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 20, 40), [0, -1]);
  assert.deepEqual(acc.addScroll(0, 35, 40), [0, -1]);
  assert.deepEqual(acc.addScroll(0, 0, 40), [0, 0]);
});

test('addScroll handles negative and horizontal directions', () => {
  assert.deepEqual(createAccumulator().addScroll(0, -45, 40), [0, 1]);
  assert.deepEqual(createAccumulator().addScroll(-45, 0, 40), [1, 0]);
  assert.deepEqual(createAccumulator().addScroll(45, 0, 40), [-1, 0]);
});

test('addScroll clamps to 20 notches', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addScroll(-5000, 5000, 40), [20, -20]);
  assert.deepEqual(acc.addScroll(0, 0, 40), [0, 0]);
});

test('addScroll guards bad notch sizes and non-finite deltas without accumulating', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addScroll(0, 100, 0), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 100, -40), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 100, Number.NaN), [0, 0]);
  assert.deepEqual(acc.addScroll(Number.NaN, 100, 40), [0, 0]);
  assert.deepEqual(acc.addScroll(100, -Infinity, 40), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 39, 40), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 1, 40), [0, -1]);
});

test('scroll and move remainders do not leak into each other', () => {
  const acc = createAccumulator();
  assert.deepEqual(acc.addScroll(0, 35, 40), [0, 0]);
  assert.deepEqual(acc.addMove(0, 1), [0, 1]);
  assert.deepEqual(acc.addMove(0, 0), [0, 0]);
  const neg = createAccumulator();
  assert.deepEqual(neg.addScroll(0, -35, 40), [0, 0]);
  assert.deepEqual(neg.addMove(2, 0), [2, 0]);
});

test('reset clears both accumulators', () => {
  const acc = createAccumulator();
  acc.addMove(0.5, -0.5);
  acc.addScroll(0, 30, 40);
  acc.reset();
  assert.deepEqual(acc.addMove(0, 0), [0, 0]);
  assert.deepEqual(acc.addScroll(0, 39, 40), [0, 0]);
  assert.deepEqual(acc.addMove(0.4, -0.4), [0, 0]);
});
