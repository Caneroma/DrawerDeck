import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sensitivityAt, faderAt } from '../../public/js/settings/settings.js';

test('pointer speed: the fader runs from 0.5 to 2.5 in tenths, and the middle is 1.5', () => {
  assert.equal(sensitivityAt(0), 0.5);
  assert.equal(sensitivityAt(0.5), 1.5);
  assert.equal(sensitivityAt(1), 2.5);
  assert.equal(sensitivityAt(0.37), 1.2);
  assert.equal(sensitivityAt(-1), 0.5, 'a value past the end is clamped');
  assert.equal(sensitivityAt(3), 2.5);
});

test('pointer speed: the fader shows the saved speed, and what it shows gives the same speed back', () => {
  assert.equal(faderAt(0.5), 0);
  assert.equal(faderAt(2.5), 1);
  for (let tenth = 5; tenth <= 25; tenth += 1) {
    const speed = tenth / 10;
    assert.equal(sensitivityAt(faderAt(speed)), speed, String(speed));
  }
});
