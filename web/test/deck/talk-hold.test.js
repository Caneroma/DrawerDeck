// The hold of a talk tile: the mic is open while a finger is on it. Every way out of a hold sends the release (a kept
// one too), a kept hold is said again each second until the next tap, and a lost connection sends nothing because the PC
// closes the mic by itself. Tested with a pretended PC and clock; the tile's pointers are checked in WebKit.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createTalkHold, AGAIN_MS } from '../../public/js/deck/talk-hold.js';

// a pretended PC: `answers(again)` gives the answer to a hold (or to a keep-alive when `again`), `keepAnswer` to a release
function rig({ answers = () => ({ ok: true }) } = {}) {
  const sent = [], timers = new Map(), states = [], failures = [];
  let n = 0;
  const talk = createTalkHold({
    hold: (again) => { sent.push(again ? 'again' : 'hold'); return Promise.resolve(answers(again)); },
    release: (keep) => { sent.push(keep ? 'release-keep' : 'release'); return Promise.resolve({ ok: true }); },
    every: (fn, ms) => { assert.equal(ms, AGAIN_MS); timers.set(++n, fn); return n; },
    stop: (timer) => timers.delete(timer),
    state: (s) => states.push(s),
    failed: (result) => failures.push(result.message),
  });
  const settle = async () => { for (let i = 0; i < 4; i++) await null; };
  const tick = async () => { for (const fn of [...timers.values()]) fn(); await settle(); };
  return { talk, sent, timers, states, failures, tick, settle };
}

test('a finger on the tile opens the mic, is said again each second, and the lift closes it once', async () => {
  assert.equal(AGAIN_MS, 1000);
  const r = rig();
  assert.equal(r.talk.down(), true);
  await r.settle();
  await r.tick();
  await r.tick();
  r.talk.up();
  r.talk.up();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'again', 'again', 'release']);
  assert.equal(r.timers.size, 0);
  assert.equal(r.talk.state(), 'rest');
});

test('a second press while one is on starts nothing', async () => {
  const r = rig();
  assert.equal(r.talk.down(), true);
  assert.equal(r.talk.down(), false);
  await r.settle();
  r.talk.up();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'release']);
});

test('sliding up past the lock and lifting keeps the mic open: release with keep, and said again until the next tap', async () => {
  const r = rig();
  r.talk.down();
  r.talk.above(true);
  await r.settle();
  r.talk.up();
  await r.settle();
  assert.equal(r.talk.state(), 'kept');
  assert.deepEqual(r.sent, ['hold', 'release-keep']);
  assert.equal(r.timers.size, 1, 'a kept mic is said again, or the PC closes it after 5 seconds');
  await r.tick();
  await r.tick();
  assert.deepEqual(r.sent, ['hold', 'release-keep', 'again', 'again']);
  r.talk.close();
  await r.settle();
  assert.equal(r.talk.state(), 'rest');
  assert.deepEqual(r.sent.slice(-1), ['release']);
  assert.equal(r.timers.size, 0);
});

test('a lift back below the lock is not kept', async () => {
  const r = rig();
  r.talk.down();
  r.talk.above(true);
  r.talk.above(false);
  r.talk.up();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'release']);
  assert.equal(r.talk.state(), 'rest');
});

test('a finger that slides off the tile sideways lets the mic go at once', async () => {
  const r = rig();
  r.talk.down();
  await r.settle();
  r.talk.end();
  r.talk.up();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'release']);
  assert.equal(r.timers.size, 0);
});

test('a second finger, a cancelled pointer, a hidden page, a blur or a removed tile each let the mic go, once', async () => {
  for (const way of ['second finger', 'pointer cancelled', 'page hidden', 'blur', 'tile gone']) {
    const r = rig();
    r.talk.down();
    await r.settle();
    r.talk.end();
    r.talk.end();
    await r.settle();
    assert.deepEqual(r.sent, ['hold', 'release'], way);
  }
});

test('the tap that closes a kept mic is the only release; a press on a kept mic starts no hold', async () => {
  const r = rig();
  r.talk.down();
  r.talk.above(true);
  r.talk.up();
  await r.settle();
  assert.equal(r.talk.down(), false, 'a press on a kept mic closes it (close), it does not open it');
  r.talk.close();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'release-keep', 'release']);
});

test('a tap that is not on a kept mic sends nothing: a press there opens the mic instead', async () => {
  const r = rig();
  r.talk.close();
  await r.settle();
  assert.deepEqual(r.sent, []);
  assert.equal(r.talk.state(), 'rest');
  assert.equal(r.timers.size, 0);
});

test('a lost connection sends nothing: the PC closes the mic itself, and the tile is at rest', async () => {
  const r = rig();
  r.talk.down();
  await r.settle();
  r.talk.lost();
  r.talk.up();
  r.talk.end();
  await r.tick();
  assert.deepEqual(r.sent, ['hold']);
  assert.equal(r.timers.size, 0);
  assert.equal(r.talk.state(), 'rest');
});

test('a hold the PC refuses is told once and the mic is let go (the press may have half worked)', async () => {
  const r = rig({ answers: () => ({ ok: false, code: 'INTERNAL', message: 'Couldn’t press the keys on this PC' }) });
  r.talk.down();
  await r.settle();
  assert.deepEqual(r.sent, ['hold', 'release']);
  assert.deepEqual(r.failures, ['Couldn’t press the keys on this PC']);
  assert.equal(r.timers.size, 0);
  assert.equal(r.talk.state(), 'rest');
});

test('a hold that the connection refused for being gone sends no release', async () => {
  const r = rig({ answers: () => ({ ok: false, code: 'NOT_CONNECTED' }) });
  r.talk.down();
  await r.settle();
  assert.deepEqual(r.sent, ['hold']);
  assert.equal(r.talk.state(), 'rest');
});

test('the PC has let go on its own (NOT_HELD on a keep-alive): the tile is at rest and nothing is sent', async () => {
  const r = rig({ answers: (again) => (again ? { ok: false, code: 'NOT_HELD' } : { ok: true }) });
  r.talk.down();
  await r.settle();
  await r.tick();
  await r.tick();
  assert.deepEqual(r.sent, ['hold', 'again']);
  assert.equal(r.timers.size, 0);
  assert.equal(r.talk.state(), 'rest');
});

test('a late answer to a hold that is over does not touch the next one', async () => {
  let answer;
  const r = rig({ answers: () => new Promise((resolve) => { answer ??= resolve; }) });
  r.talk.down();
  r.talk.up();
  r.talk.down();
  answer({ ok: false, code: 'INTERNAL', message: 'late' });
  await r.settle();
  assert.equal(r.talk.state(), 'held', 'the second press is still held');
  assert.deepEqual(r.failures, []);
});

// Whatever the finger, the page and the connection do, a hold that is over has been let go, and no hold is left
// running: thousands of made-up sequences from a fixed pseudo-random sequence (no new crate).
test('no sequence of touches, slides, losses and page changes leaves the mic open', async () => {
  let seed = 20261226;
  const next = (k) => { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed % k; };
  const steps = ['down', 'above-on', 'above-off', 'up', 'close', 'end', 'lost', 'tick'];
  for (let run = 0; run < 2000; run++) {
    const r = rig({ answers: () => (next(10) === 0 ? { ok: false, code: 'INTERNAL', message: 'no' } : { ok: true }) });
    let holds = 0, releases = 0, lostSince = false;
    const count = () => {
      holds = r.sent.filter((s) => s === 'hold').length;
      releases = r.sent.filter((s) => s.startsWith('release')).length;
    };
    for (let i = 0; i < 12; i++) {
      const step = steps[next(steps.length)];
      if (step === 'down') r.talk.down();
      else if (step === 'above-on') r.talk.above(true);
      else if (step === 'above-off') r.talk.above(false);
      else if (step === 'up') r.talk.up();
      else if (step === 'close') r.talk.close();
      else if (step === 'end') r.talk.end();
      else if (step === 'lost') { r.talk.lost(); lostSince = true; }
      else await r.tick();
      await r.settle();
    }
    // the end of everything: the page is left
    r.talk.end();
    await r.settle();
    count();
    assert.equal(r.timers.size, 0, `run ${run}: no timer is left`);
    assert.equal(r.talk.state(), 'rest', `run ${run}: at rest`);
    if (!lostSince) assert.ok(releases >= holds, `run ${run}: every hold that was sent is let go (${r.sent.join(' ')})`);
  }
});

// The connection is gone while the finger holds or keeps the mic: the tile is told, once, which way it was (`lost`),
// whether the page noticed first (a LOST answer to the keep-alive) or the deck did (`lost()`).
function rigLost(answers) {
  const told = [];
  const lost = [];
  const talk = createTalkHold({
    hold: (again) => Promise.resolve(answers(again)),
    release: () => Promise.resolve({ ok: true }),
    every: (fn) => { told.push(fn); return told.length; },
    stop: () => {},
    lost: (was) => lost.push(was),
  });
  return { talk, lost, tick: async () => { for (const fn of told) fn(); for (let i = 0; i < 4; i++) await null; } };
}

test('a held mic that loses the connection tells the tile it was held', async () => {
  const r = rigLost(() => ({ ok: true }));
  r.talk.down();
  for (let i = 0; i < 4; i++) await null;
  r.talk.lost();
  assert.deepEqual(r.lost, ['held']);
  assert.equal(r.talk.state(), 'rest');
});

test('a kept mic that loses the connection tells the tile it was kept', async () => {
  const r = rigLost(() => ({ ok: true }));
  r.talk.down();
  r.talk.above(true);
  r.talk.up();
  for (let i = 0; i < 4; i++) await null;
  r.talk.lost();
  assert.deepEqual(r.lost, ['kept']);
});

test('a resting mic tells nothing when the connection goes', () => {
  const r = rigLost(() => ({ ok: true }));
  r.talk.lost();
  assert.deepEqual(r.lost, []);
});

test('a keep-alive answered LOST while held: the page noticed first, and the tile is told it was held', async () => {
  const r = rigLost((again) => (again ? { ok: false, code: 'LOST' } : { ok: true }));
  r.talk.down();
  for (let i = 0; i < 4; i++) await null;
  await r.tick();
  for (let i = 0; i < 4; i++) await null;
  assert.deepEqual(r.lost, ['held']);
  assert.equal(r.talk.state(), 'rest');
});
