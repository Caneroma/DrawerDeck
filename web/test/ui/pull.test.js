import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pullDistance, shouldRefresh, PULL_THRESHOLD_PX, PULL_TIMEOUT_MS, pullPhase } from '../../public/js/ui/pull-math.js';

test('the pull follows the finger at half speed and is capped', () => {
  assert.equal(pullDistance(40), 20);
  assert.equal(pullDistance(-10), 0);
  assert.equal(pullDistance(10000), 120);
});

test('a refresh starts only past the threshold', () => {
  assert.equal(PULL_THRESHOLD_PX, 72);
  assert.equal(shouldRefresh(71), false);
  assert.equal(shouldRefresh(72), true);
});

test('the spinner gives up after 4 s', () => {
  assert.equal(PULL_TIMEOUT_MS, 4000);
  assert.equal(pullPhase({ refreshing: true, elapsedMs: 3999 }), 'refreshing');
  assert.equal(pullPhase({ refreshing: true, elapsedMs: 4000 }), 'done');
  assert.equal(pullPhase({ refreshing: false, elapsedMs: 0 }), 'idle');
});
