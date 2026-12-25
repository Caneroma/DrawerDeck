// Drag: the PC's left button is held from press until exactly one release. Every way of letting go is tested,
// and a lost connection never sends a release because the PC lets go by itself.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createDrag } from '../../public/js/touch/drag.js';

function setup() {
  const log = [];
  const drag = createDrag({ press: () => log.push('press'), release: () => log.push('release') });
  return { drag, log };
}

test('starts off and sends nothing', () => {
  const { drag, log } = setup();
  assert.equal(drag.on(), false);
  assert.deepEqual(log, []);
});

test('toggle presses, then toggle again releases', () => {
  const { drag, log } = setup();
  drag.toggle();
  assert.equal(drag.on(), true);
  drag.toggle();
  assert.equal(drag.on(), false);
  assert.deepEqual(log, ['press', 'release']);
});

test('letGo releases once, and does nothing when Drag is off', () => {
  const { drag, log } = setup();
  drag.letGo();
  drag.toggle();
  drag.letGo();
  drag.letGo();
  assert.deepEqual(log, ['press', 'release']);
  assert.equal(drag.on(), false);
});

test('lost drops the state without a release, the PC lets go by itself', () => {
  const { drag, log } = setup();
  drag.toggle();
  drag.lost();
  assert.equal(drag.on(), false);
  assert.deepEqual(log, ['press']);
  drag.letGo();
  assert.deepEqual(log, ['press']);
});

test('after a lost connection a new press is sent again', () => {
  const { drag, log } = setup();
  drag.toggle();
  drag.lost();
  drag.toggle();
  drag.toggle();
  assert.deepEqual(log, ['press', 'press', 'release']);
});

test('every press is matched by exactly one release or one lost, in any order of ways of letting go', () => {
  const { drag, log } = setup();
  const ways = [
    () => drag.toggle(), () => drag.letGo(), () => drag.lost(), () => drag.letGo(), () => drag.toggle(),
    () => drag.lost(), () => drag.toggle(), () => drag.toggle(), () => drag.letGo(),
  ];
  for (const way of ways) way();
  // presses: 3 (steps 1, 5, 7); releases: 2 (steps 2 and 8); lost: 2 (steps 3 and 6)
  const presses = log.filter((x) => x === 'press').length;
  const releases = log.filter((x) => x === 'release').length;
  assert.equal(presses, 3);
  assert.equal(releases, 2);
  assert.equal(drag.on(), false);
});

test('every change of state is reported once, with the new state already set, and nothing else is', () => {
  const seen = [];
  const drag = createDrag({ press() {}, release() {}, changed: () => seen.push(drag.on()) });
  drag.letGo();
  drag.lost();
  drag.toggle();
  drag.toggle();
  drag.toggle();
  drag.letGo();
  drag.letGo();
  drag.toggle();
  drag.lost();
  drag.lost();
  assert.deepEqual(seen, [true, false, true, false, true, false]);
});
