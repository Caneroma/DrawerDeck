import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  formatMediaTime, remainingLabel, mediaPositionMs, seekFraction, seekPositionFor,
  formatVolumePercent, nextRepeatMode, DragThrottle, MEDIA_SKIP_MS,
} from '../../public/js/pages/media-format.js';

test('time reads m:ss, or h:mm:ss from one hour up, and negative input reads as zero', () => {
  assert.equal(formatMediaTime(0), '0:00');
  assert.equal(formatMediaTime(-5000), '0:00');
  assert.equal(formatMediaTime(61_000), '1:01');
  assert.equal(formatMediaTime(3_599_000), '59:59');
  assert.equal(formatMediaTime(3_661_000), '1:01:01');
});

test('the remaining time counts down and says Live when the length is unknown', () => {
  assert.equal(remainingLabel(61_000, 215_000), '-2:34');
  assert.equal(remainingLabel(215_000, 215_000), '-0:00');
  assert.equal(remainingLabel(10_000, 0), 'Live');
});

test('a playing position moves on from the snapshot and is capped at the length', () => {
  assert.equal(mediaPositionMs({ positionMs: 1000, playing: true, durationMs: 0, receivedAtMs: 100, nowMs: 600 }), 1500);
  assert.equal(mediaPositionMs({ positionMs: 1000, playing: false, durationMs: 0, receivedAtMs: 100, nowMs: 600 }), 1000);
  assert.equal(mediaPositionMs({ positionMs: 9000, playing: true, durationMs: 10_000, receivedAtMs: 0, nowMs: 5000 }), 10_000);
  assert.equal(mediaPositionMs({ positionMs: -4, playing: false, durationMs: 0, receivedAtMs: 0, nowMs: 0 }), 0);
});

test('the seek fraction and the seek position convert both ways, and clamp', () => {
  assert.equal(seekFraction(50, 200), 0.25);
  assert.equal(seekFraction(50, 0), 0);
  assert.equal(seekFraction(300, 200), 1);
  assert.equal(seekPositionFor(0.25, 200), 50);
  assert.equal(seekPositionFor(2, 200), 200);
  assert.equal(seekPositionFor(Number.NaN, 200), 0);
  assert.equal(seekPositionFor(0.5, 0), 0);
});

test('the volume percentage rounds a 0 to 1 volume and clamps it', () => {
  assert.equal(formatVolumePercent(0.42), '42%');
  assert.equal(formatVolumePercent(1.4), '100%');
  assert.equal(formatVolumePercent(-1), '0%');
  assert.equal(formatVolumePercent(Number.NaN), '0%');
});

test('the repeat button cycles off, all, track, then off', () => {
  assert.equal(nextRepeatMode('REPEAT_MODE_OFF'), 'REPEAT_MODE_ALL');
  assert.equal(nextRepeatMode('REPEAT_MODE_ALL'), 'REPEAT_MODE_TRACK');
  assert.equal(nextRepeatMode('REPEAT_MODE_TRACK'), 'REPEAT_MODE_OFF');
  assert.equal(nextRepeatMode(undefined), 'REPEAT_MODE_ALL');
});

test('skips are 10 seconds', () => {
  assert.equal(MEDIA_SKIP_MS, 10_000);
});

test('drag sends pass at most once per interval, and the release always sends', () => {
  const throttle = new DragThrottle(1000 / 15);
  assert.equal(throttle.onDrag(0.2, 1000), 0.2);
  assert.equal(throttle.onDrag(0.3, 1030), null);
  assert.equal(throttle.onDrag(0.4, 1067), 0.4);
  assert.equal(throttle.onRelease(0.5), 0.5);
  assert.equal(throttle.onDrag(0.6, 1068), 0.6);
});
