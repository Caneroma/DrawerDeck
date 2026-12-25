import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHolding } from '../../public/js/deck/holding.js';

// a pretended PC and clock
function rig({ answers = () => ({ ok: true }) } = {}) {
  const sent = [], lost = [], failed = [], timers = new Map();
  let n = 0;
  const holding = createHolding({
    hold: (id, again) => { sent.push(`${again ? 'keep' : 'hold'} ${id}`); return Promise.resolve(answers(id, again)); },
    release: (id) => { sent.push(`release ${id}`); return Promise.resolve({ ok: true }); },
    every: (fn, ms) => { assert.equal(ms, 1000); timers.set(++n, fn); return n; },
    stop: (timer) => timers.delete(timer),
    lost: (id) => lost.push(id),
    failed: (id) => failed.push(id),
  });
  const tick = async () => { for (const fn of [...timers.values()]) fn(); await null; await null; };
  return { holding, sent, lost, failed, timers, tick };
}

test('keys are held while the finger is down, said again each second, and let go once', async () => {
  const r = rig();
  const lift = r.holding.down('talk');
  await r.tick();
  await r.tick();
  lift();
  lift();
  await r.tick();
  assert.deepEqual(r.sent, ['hold talk', 'keep talk', 'keep talk', 'release talk']);
  assert.equal(r.timers.size, 0);
});

test('leaving the page lets go of everything', () => {
  const r = rig();
  const a = r.holding.down('a');
  r.holding.down('b');
  r.holding.upAll();
  a();
  assert.deepEqual(r.sent, ['hold a', 'hold b', 'release a', 'release b']);
  assert.deepEqual(r.holding.ids(), []);
  assert.equal(r.timers.size, 0);
});

test('a lost connection sends nothing more: the PC lets go by itself', async () => {
  const r = rig();
  const lift = r.holding.down('a');
  r.holding.lost();
  lift();
  await r.tick();
  assert.deepEqual(r.sent, ['hold a']);
  assert.equal(r.timers.size, 0);
});

test('when the PC has let go, the button comes up and nothing presses again', async () => {
  const r = rig({ answers: (id, again) => (again ? { ok: false, code: 'NOT_HELD' } : { ok: true }) });
  r.holding.down('a');
  await r.tick();
  await r.tick();
  assert.deepEqual(r.sent, ['hold a', 'keep a']);
  assert.deepEqual(r.lost, ['a']);
  assert.deepEqual(r.failed, []);
});

test('keys the PC cannot press are told, and nothing is kept', async () => {
  const r = rig({ answers: () => ({ ok: false, code: 'INTERNAL' }) });
  r.holding.down('a');
  await r.tick();
  assert.deepEqual(r.failed, ['a']);
  assert.deepEqual(r.lost, ['a']);
  assert.equal(r.timers.size, 0);
});

test('a late answer for a press that is over does not touch the next one', async () => {
  let answer;
  const r = rig({ answers: () => new Promise((resolve) => { answer ??= resolve; }) });
  const lift = r.holding.down('a');
  lift();
  r.holding.down('a');
  answer({ ok: false, code: 'INTERNAL' });
  await null; await null; await null;
  assert.deepEqual(r.failed, []);
  assert.deepEqual(r.holding.ids(), ['a']);
});

test('a PC that did not answer is told to let go; a lost connection is no failure to press', async () => {
  const slow = rig({ answers: () => ({ ok: false, code: 'TIMEOUT' }) });
  slow.holding.down('a');
  await null; await null;
  assert.deepEqual(slow.sent, ['hold a', 'release a']);
  for (const code of ['LOST', 'NOT_CONNECTED']) {
    const gone = rig({ answers: () => ({ ok: false, code }) });
    gone.holding.down('a');
    await null; await null;
    assert.deepEqual(gone.sent, ['hold a']);
    assert.deepEqual(gone.failed, []);
    assert.deepEqual(gone.lost, ['a']);
  }
});
