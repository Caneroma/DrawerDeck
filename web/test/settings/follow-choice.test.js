// Follow my PC: on at first, kept on the device, and told to its listeners when it changes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createFollowChoice, FOLLOW_KEY } from '../../public/js/settings/follow-choice.js';

const storageWith = (value) => {
  const data = new Map(value === undefined ? [] : [[FOLLOW_KEY, value]]);
  return { getItem: (k) => (data.has(k) ? data.get(k) : null), setItem: (k, v) => data.set(k, v), data };
};

test('on when nothing is kept, and an unreadable choice means on', () => {
  assert.equal(createFollowChoice({ storage: storageWith() }).on(), true);
  assert.equal(createFollowChoice({ storage: storageWith('not json') }).on(), true);
});

test('a switch off is kept on the device and read again', () => {
  const storage = storageWith();
  const choice = createFollowChoice({ storage });
  choice.set(false);
  assert.equal(choice.on(), false);
  assert.equal(storage.data.get(FOLLOW_KEY), 'false');
  assert.equal(createFollowChoice({ storage }).on(), false);
});

test('listeners hear each change and can let go', () => {
  const choice = createFollowChoice({ storage: storageWith() });
  const heard = [];
  const stop = choice.subscribe((on) => heard.push(on));
  choice.set(false);
  stop();
  choice.set(true);
  assert.deepEqual(heard, [false]);
});
