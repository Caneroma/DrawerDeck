// The touchpad gesture recogniser, driven by synthetic pointer sequences (no DOM).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createGestureRecogniser } from '../../public/js/pages/gestures-recogniser.js';

// Helpers build the same shape the page passes in from Pointer Events.
const down = (id, x, y, t, extra = {}) => ({ type: 'down', id, x, y, t, ...extra });
const move = (id, x, y, t) => ({ type: 'move', id, x, y, t });
const up = (id, x, y, t) => ({ type: 'up', id, x, y, t });
const cancel = (id, x, y, t) => ({ type: 'cancel', id, x, y, t });

function run(recogniser, events) {
  return events.flatMap((event) => recogniser.handle(event));
}

const taps = (actions) => actions.filter((a) => a.kind === 'tap');
const moves = (actions) => actions.filter((a) => a.kind === 'move');
const scrolls = (actions) => actions.filter((a) => a.kind === 'scroll');

test('a one-finger drag moves the pointer by the finger delta', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 100, 100, 0), move(1, 110, 100, 16), move(1, 110, 120, 32), up(1, 110, 120, 40)]);
  assert.deepEqual(moves(actions), [{ kind: 'move', dx: 10, dy: 0 }, { kind: 'move', dx: 0, dy: 20 }]);
  assert.deepEqual(taps(actions), [], 'a drag is not a tap');
});

test('sensitivity scales the move and is clamped to 0.5 to 2.5', () => {
  const fast = createGestureRecogniser({ sensitivity: 2 });
  assert.deepEqual(moves(run(fast, [down(1, 0, 0, 0), move(1, 3, 0, 8), up(1, 3, 0, 20)])), [{ kind: 'move', dx: 6, dy: 0 }]);
  const slow = createGestureRecogniser({ sensitivity: 0.5 });
  assert.deepEqual(moves(run(slow, [down(1, 0, 0, 0), move(1, 10, 0, 8), up(1, 10, 0, 20)])), [{ kind: 'move', dx: 5, dy: 0 }]);
  const huge = createGestureRecogniser({ sensitivity: 99 });
  assert.deepEqual(moves(run(huge, [down(1, 0, 0, 0), move(1, 1, 0, 8), up(1, 1, 0, 20)])), [{ kind: 'move', dx: 2, dy: 0 }]);
});

test('fractional movement carries over between events', () => {
  const r = createGestureRecogniser({ sensitivity: 0.5 });
  const actions = run(r, [down(1, 0, 0, 0), move(1, 1, 0, 8), move(1, 2, 0, 16), move(1, 3, 0, 24), up(1, 3, 0, 40)]);
  assert.deepEqual(moves(actions), [{ kind: 'move', dx: 1, dy: 0 }]);
});

test('a quick touch without movement is a one-finger tap', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(taps(run(r, [down(1, 50, 50, 0), up(1, 50, 50, 120)])), [{ kind: 'tap', fingers: 1 }]);
});

test('a touch held longer than 350 ms is not a tap', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(taps(run(r, [down(1, 50, 50, 0), up(1, 50, 50, 351)])), []);
  assert.deepEqual(taps(run(r, [down(1, 50, 50, 1000), up(1, 50, 50, 1350)])), [{ kind: 'tap', fingers: 1 }]);
});

test('movement beyond the 8 px slop is not a tap', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(taps(run(r, [down(1, 0, 0, 0), move(1, 9, 0, 40), up(1, 9, 0, 60)])), []);
  assert.deepEqual(taps(run(r, [down(1, 0, 0, 100), move(1, 8, 0, 120), up(1, 8, 0, 140)])), [{ kind: 'tap', fingers: 1 }]);
});

test('a two-finger tap is a right click (tap with two fingers)', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 100, 100, 0), down(2, 200, 100, 30), up(1, 100, 100, 90), up(2, 200, 100, 100)]);
  assert.deepEqual(taps(actions), [{ kind: 'tap', fingers: 2 }]);
  assert.deepEqual(moves(actions), [], 'placing the second finger does not jump the pointer');
});

test('three fingers that tap do not click', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 0, 0, 0), down(2, 100, 0, 10), down(3, 200, 0, 20), up(1, 0, 0, 60), up(2, 100, 0, 70), up(3, 200, 0, 80)]);
  assert.deepEqual(taps(actions), []);
});

test('two-finger movement scrolls with natural scroll: content follows the fingers', () => {
  const r = createGestureRecogniser({ naturalScroll: true });
  const actions = run(r, [down(1, 0, 0, 0), down(2, 100, 0, 5), move(1, 0, 40, 20), move(2, 100, 40, 30), up(1, 0, 40, 60), up(2, 100, 40, 70)]);
  assert.deepEqual(scrolls(actions), [{ kind: 'scroll', dx: 0, dy: -1 }]);
  assert.deepEqual(moves(actions), []);
  assert.deepEqual(taps(actions), [], 'two fingers that moved are not a tap');
});

test('turning natural scroll off flips the scroll direction', () => {
  const r = createGestureRecogniser({ naturalScroll: false });
  const actions = run(r, [down(1, 0, 0, 0), down(2, 100, 0, 5), move(1, 0, 40, 20), move(2, 100, 40, 30), up(1, 0, 40, 60), up(2, 100, 40, 70)]);
  assert.deepEqual(scrolls(actions), [{ kind: 'scroll', dx: 0, dy: 1 }]);
});

test('a horizontal two-finger swipe scrolls sideways', () => {
  const r = createGestureRecogniser({ naturalScroll: true });
  const actions = run(r, [down(1, 0, 0, 0), down(2, 0, 50, 5), move(1, 40, 0, 20), move(2, 40, 50, 30), up(1, 40, 0, 60), up(2, 40, 50, 70)]);
  assert.deepEqual(scrolls(actions), [{ kind: 'scroll', dx: -1, dy: 0 }]);
});

test('scroll remainders below one notch wait for the next movement', () => {
  const r = createGestureRecogniser({ naturalScroll: true });
  const actions = run(r, [down(1, 0, 0, 0), down(2, 100, 0, 5), move(1, 0, 25, 20), move(2, 100, 25, 30), move(1, 0, 40, 40), move(2, 100, 40, 50), up(1, 0, 40, 60), up(2, 100, 40, 70)]);
  assert.deepEqual(scrolls(actions), [{ kind: 'scroll', dx: 0, dy: -1 }]);
});

test('a drag that comes back to where it started is not a tap', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 0, 0, 0), move(1, 0, 30, 100), move(1, 0, 0, 200), up(1, 0, 0, 220)]);
  assert.deepEqual(taps(actions), []);
});

test('a tap after a drag on the same pointer id is still measured from its own down', () => {
  const r = createGestureRecogniser();
  run(r, [down(1, 0, 0, 0), move(1, 50, 0, 50), up(1, 50, 0, 60)]);
  assert.deepEqual(taps(run(r, [down(1, 50, 0, 1000), up(1, 50, 0, 1100)])), [{ kind: 'tap', fingers: 1 }]);
});

test('multi-touch cancel: a cancelled pointer ends the gesture with no tap and no motion', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 0, 0, 0), down(2, 100, 0, 10), cancel(2, 100, 0, 20), move(1, 30, 0, 30), up(1, 30, 0, 40)]);
  assert.deepEqual(taps(actions), []);
  assert.deepEqual(moves(actions), []);
  assert.deepEqual(scrolls(actions), []);
});

test('after a cancel, a fresh tap works once every finger has lifted', () => {
  const r = createGestureRecogniser();
  run(r, [down(1, 0, 0, 0), down(2, 100, 0, 10), cancel(2, 100, 0, 20), up(1, 0, 0, 30)]);
  assert.deepEqual(taps(run(r, [down(3, 10, 10, 500), up(3, 10, 10, 600)])), [{ kind: 'tap', fingers: 1 }]);
});

test('a cancelled single finger produces nothing', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(run(r, [down(1, 0, 0, 0), cancel(1, 0, 0, 20)]), []);
  assert.deepEqual(taps(run(r, [down(2, 0, 0, 100), up(2, 0, 0, 150)])), [{ kind: 'tap', fingers: 1 }]);
});

test('a finger-sized contact is a normal tap, not a palm', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(taps(run(r, [down(1, 0, 0, 0, { width: 40, height: 40 }), up(1, 0, 0, 80)])), [{ kind: 'tap', fingers: 1 }]);
});

test('a large contact still moves the pointer like any other', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [down(1, 0, 0, 0, { width: 60, height: 40 }), move(1, 30, 0, 20), up(1, 30, 0, 40)]);
  assert.deepEqual(moves(actions), [{ kind: 'move', dx: 30, dy: 0 }]);
});

test('two fingers still tap as a right click', () => {
  const r = createGestureRecogniser();
  const actions = run(r, [
    down(1, 100, 100, 0),
    down(2, 300, 300, 10, { width: 50, height: 50 }),
    up(2, 300, 300, 30),
    up(1, 100, 100, 80),
  ]);
  assert.deepEqual(taps(actions), [{ kind: 'tap', fingers: 2 }]);
});

test('setOptions changes sensitivity and natural scroll for the next movement', () => {
  const r = createGestureRecogniser({ sensitivity: 1 });
  r.setOptions({ sensitivity: 2, naturalScroll: false });
  assert.deepEqual(moves(run(r, [down(1, 0, 0, 0), move(1, 4, 0, 8), up(1, 4, 0, 20)])), [{ kind: 'move', dx: 8, dy: 0 }]);
});

test('reset forgets an unfinished gesture', () => {
  const r = createGestureRecogniser();
  run(r, [down(1, 0, 0, 0)]);
  r.reset();
  assert.deepEqual(run(r, [up(1, 0, 0, 40)]), []);
  assert.deepEqual(taps(run(r, [down(2, 0, 0, 100), up(2, 0, 0, 150)])), [{ kind: 'tap', fingers: 1 }]);
});

test('events for unknown pointers are ignored', () => {
  const r = createGestureRecogniser();
  assert.deepEqual(run(r, [move(9, 10, 10, 0), up(9, 10, 10, 10)]), []);
});
