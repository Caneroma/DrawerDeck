import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createToastTimer, TOAST_DURATION_MS, TOAST_CAP_MS } from '../../public/js/ui/toast-timer.js';

test('information toasts last 3 s and error toasts 6 s', () => {
  assert.equal(TOAST_DURATION_MS.info, 3000);
  assert.equal(TOAST_DURATION_MS.error, 6000);
  const info = createToastTimer({ kind: 'info', now: 0 });
  assert.equal(info.isExpired(2999), false);
  assert.equal(info.isExpired(3000), true);
  const error = createToastTimer({ kind: 'error', now: 0 });
  assert.equal(error.isExpired(5999), false);
  assert.equal(error.isExpired(6000), true);
});

test('an unknown kind is treated as information', () => {
  const timer = createToastTimer({ kind: 'surprise', now: 100 });
  assert.equal(timer.isExpired(100 + 2999), false);
  assert.equal(timer.isExpired(100 + 3000), true);
});

test('remaining time counts down and never goes negative', () => {
  const timer = createToastTimer({ kind: 'info', now: 0 });
  assert.equal(timer.remainingMs(1000), 2000);
  assert.equal(timer.remainingMs(9000), 0);
});

test('hovering pauses the countdown', () => {
  const timer = createToastTimer({ kind: 'info', now: 0 });
  timer.pause(1000);
  assert.equal(timer.isExpired(1000), false);
  assert.equal(timer.remainingMs(5000), 2000, 'the visible time stays at 1 s while paused');
  timer.resume(6000);
  assert.equal(timer.remainingMs(6000), 2000);
  assert.equal(timer.isExpired(7999), false);
  assert.equal(timer.isExpired(8000), true);
});

test('a pause never keeps a toast past the 10 s cap', () => {
  const timer = createToastTimer({ kind: 'error', now: 0 });
  assert.equal(TOAST_CAP_MS, 10000);
  timer.pause(5000);
  assert.equal(timer.isExpired(9999), false);
  assert.equal(timer.isExpired(10000), true);
  assert.equal(timer.remainingMs(10000), 0);
});

test('a pause only stops the clock while it lasts', () => {
  const timer = createToastTimer({ kind: 'info', now: 0 });
  timer.pause(1000);
  timer.resume(2000);
  timer.pause(2500);
  timer.resume(4000);
  // Visible time: 1 s before the first pause, 0.5 s before the second, then 1.5 s more after
  // 4000 is reached, so 3 s of visible time is at 5500.
  assert.equal(timer.isExpired(4000), false);
  assert.equal(timer.isExpired(5499), false);
  assert.equal(timer.isExpired(5500), true);
});

test('pausing twice or resuming when running changes nothing', () => {
  const timer = createToastTimer({ kind: 'info', now: 0 });
  timer.resume(500);
  timer.pause(1000);
  timer.pause(1500);
  timer.resume(2000);
  assert.equal(timer.remainingMs(2000), 2000);
});
