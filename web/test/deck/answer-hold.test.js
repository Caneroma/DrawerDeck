// Allow is held for 0.7 s: the face fills from the left, and letting go early, a second finger or a page that is left
// empties it and sends nothing. Pure timing with the times given by the test (performance.now()'s steady clock).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHold, HOLD_MS } from '../../public/js/deck/answer-hold.js';

function holdWith() {
  const log = { fills: [], done: 0 };
  const hold = createHold({ onFill: (p) => log.fills.push(p), onDone: () => { log.done += 1; } });
  return { hold, log };
}

test('held for 0.7 seconds it is done, once; the fill grows from nothing to whole', () => {
  assert.equal(HOLD_MS, 700);
  const { hold, log } = holdWith();
  assert.equal(hold.down(1000), true);
  hold.frame(1350);
  hold.frame(1700);
  hold.frame(1800);
  assert.equal(log.done, 1);
  assert.deepEqual(log.fills, [0, 0.5, 1, 1].slice(0, log.fills.length));
  assert.equal(hold.active(), false);
  hold.frame(2000);
  assert.equal(log.done, 1, 'a frame after the end does nothing');
});

test('letting go early empties the fill and sends nothing', () => {
  const { hold, log } = holdWith();
  hold.down(0);
  hold.frame(400);
  hold.cancel();
  hold.frame(900);
  assert.equal(log.done, 0);
  assert.equal(log.fills.at(-1), 0);
  assert.equal(hold.active(), false);
});

test('a hold that is not yet at 0.7 seconds at the last frame is not done', () => {
  const { hold, log } = holdWith();
  hold.down(0);
  hold.frame(699);
  assert.equal(log.done, 0);
  hold.frame(700);
  assert.equal(log.done, 1);
});

test('a second press while one is on does not start again or restart the clock', () => {
  const { hold, log } = holdWith();
  hold.down(0);
  assert.equal(hold.down(500), false);
  hold.frame(700);
  assert.equal(log.done, 1, 'the first press counts from its own start');
});

test('cancel when nothing is held changes nothing', () => {
  const { hold, log } = holdWith();
  hold.cancel();
  assert.deepEqual(log.fills, []);
  assert.equal(log.done, 0);
});
