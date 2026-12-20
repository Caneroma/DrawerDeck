import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WHEEL, clampPercent, dragDeltaPercent, dragTo, ridgeOffsetDp, projectionDp, projectionPercent,
  momentumStopPercent, momentumExcessDp, momentumPercentAt, momentumSettled, rubberBandTravelDp,
  stepsCrossed, tickFor, ridgeEmphasis, describeVolume, velocityFromSamples } from '../../public/js/pages/wheel-math.js';
import { WheelGesture, RateGate } from '../../public/js/pages/wheel-gesture.js';

const near = (actual, expected, eps = 0.0001) => assert.ok(Math.abs(actual - expected) <= eps, `expected ${expected}, got ${actual}`);

test('the wheel moves 0.30 points per px of drag, so a full range is about 333 px', () => {
  assert.equal(WHEEL.PERCENT_PER_DP, 0.30);
  near(dragDeltaPercent(100), 30);
  near(dragDeltaPercent(-50), -15);
  near(dragTo(22, 100), 52);
  near(dragTo(95, 100), 100);
  near(dragTo(5, -100), 0);
  near(dragDeltaPercent(100 / WHEEL.PERCENT_PER_DP), 100, 0.01);
});

test('values are clamped to 0 to 100, and NaN reads as 0', () => {
  near(clampPercent(140), 100);
  near(clampPercent(-3), 0);
  near(clampPercent(Number.NaN), 0);
});

test('the ridges move exactly with the value', () => {
  near(ridgeOffsetDp(0), 0);
  near(ridgeOffsetDp(30), 100);
});

test('momentum projects with the deceleration rate of 0.998 per millisecond', () => {
  near(projectionDp(1000), 499, 0.01);
  near(projectionPercent(1000), 499 * 0.30, 0.01);
  near(projectionDp(-1000), -499, 0.01);
  near(momentumStopPercent(10, 200), 10 + 0.2 * 499 * 0.30, 0.01);
  near(momentumStopPercent(50, 1000), 100);
  near(momentumStopPercent(50, -1000), 0);
});

test('momentum reports how far past an end it would carry the wheel', () => {
  near(momentumExcessDp(90, 1000), (90 + 499 * 0.30 - 100) / 0.30, 0.05);
  near(momentumExcessDp(10, 200), 0);
  assert.ok(momentumExcessDp(10, -1000) < 0);
});

test('momentum eases out over time and settles', () => {
  near(momentumPercentAt(20, 1000, 0), 20);
  const near1 = momentumPercentAt(0, 1000, 0.1);
  const far = momentumPercentAt(0, 1000, 1);
  assert.ok(near1 > 0 && near1 < far);
  near(momentumPercentAt(0, 1000, 30), 499 * 0.30, 0.01);
  assert.equal(momentumSettled(1000, 0.5), false);
  assert.equal(momentumSettled(1000, 6), true);
  assert.equal(momentumSettled(0, 0), true);
});

test('the rubber band gives in from the start, never passes 12 px, and keeps its sign', () => {
  near(rubberBandTravelDp(0), 0);
  let previous = 0;
  for (const excess of [1, 5, 20, 80, 400]) {
    const travel = rubberBandTravelDp(excess);
    assert.ok(travel > previous, `grows with excess at ${excess}`);
    assert.ok(travel <= WHEEL.RUBBER_BAND_MAX_DP, `at most 12 px at ${excess}`);
    previous = travel;
  }
  const small = rubberBandTravelDp(1);
  assert.ok(small > 0.4 && small < 0.6, `resistance at 1 px, was ${small}`);
  near(rubberBandTravelDp(-30), -rubberBandTravelDp(30));
  assert.ok(rubberBandTravelDp(-30) < 0);
});

test('steps crossed count every 2 points, up and down', () => {
  assert.equal(stepsCrossed(1.9, 2.1), 1);
  assert.equal(stepsCrossed(2.1, 2.9), 0);
  assert.equal(stepsCrossed(0.5, 6.5), 3);
  assert.equal(stepsCrossed(6.5, 0.5), -3);
});

test('a tick is firm at either end, light on a step, and none otherwise', () => {
  assert.equal(tickFor(50, 50.5), 'none');
  assert.equal(tickFor(1.5, 2.5), 'light');
  assert.equal(tickFor(2.5, 1.5), 'light');
  assert.equal(tickFor(10, 20), 'light');
  assert.equal(tickFor(0.5, 0), 'firm');
  assert.equal(tickFor(99.5, 100), 'firm');
  assert.equal(tickFor(3, 0), 'firm');
  assert.equal(tickFor(0, 0), 'none');
  assert.equal(tickFor(100, 100), 'none');
});

test('ridges are strongest in the middle and fade to 0.2 at the edges', () => {
  near(ridgeEmphasis(0, 100), 1);
  near(ridgeEmphasis(100, 100), 0.2);
  assert.ok(ridgeEmphasis(30, 100) > ridgeEmphasis(60, 100));
  near(ridgeEmphasis(5, 0), 1);
});

test('the spoken description rounds the percentage and clamps it', () => {
  assert.equal(describeVolume(49.4), 'Volume, 49 percent');
  assert.equal(describeVolume(120), 'Volume, 100 percent');
});

test('the release velocity comes from the samples in the last 100 ms, in px per second', () => {
  // 40 px in 100 ms is 400 px per second.
  const samples = [{ x: 0, t: 900 }, { x: 20, t: 950 }, { x: 40, t: 1000 }];
  near(velocityFromSamples(samples, 1000), 400, 0.5);
  assert.equal(velocityFromSamples([], 1000), 0);
  assert.equal(velocityFromSamples([{ x: 0, t: 0 }], 10), 0);
  assert.equal(velocityFromSamples([{ x: 0, t: 0 }, { x: 50, t: 40 }], 500), 0, 'old samples are ignored');
});

test('a gesture unmutes once, before its first move, and again only after it ends', () => {
  const gesture = new WheelGesture();
  assert.deepEqual(gesture.onMove(true), ['unmute']);
  assert.deepEqual(gesture.onMove(true), []);
  assert.deepEqual(gesture.onMove(false), []);
  assert.deepEqual(gesture.onMove(true), []);
  gesture.onEnd();
  assert.deepEqual(gesture.onMove(true), ['unmute']);
  const quiet = new WheelGesture();
  for (let i = 0; i < 20; i += 1) assert.deepEqual(quiet.onMove(false), []);
});

test('the rate gate lets one event through per interval', () => {
  const gate = new RateGate(1000 / 25);
  assert.equal(gate.tryPass(1000), true);
  assert.equal(gate.tryPass(1039), false);
  assert.equal(gate.tryPass(1040), true);
});
