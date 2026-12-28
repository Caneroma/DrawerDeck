// A deck that follows the program in front of the PC: the rules, without the screen (deck/follow.js).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { followStart, followStep, LINE_MS, HAND_MS, QUICK_MS } from '../../public/js/deck/follow.js';

const pages = ['Everyday', 'Stream', 'Media'];
const obs = { deck: 'Stream', program: 'OBS Studio' };
const spotify = { deck: 'Media', program: 'Spotify' };
const none = { deck: '', program: '' };
const T0 = 100_000;
const base = { on: true, linked: true, pages, current: 'Everyday', busy: false, handAt: -Infinity };

// Runs the steps one after another. Each step: { front, at (ms after the last step, default 1000), ...any input }.
// `front`, `current`, `pages` and `handAt` keep their last value unless a step gives one.
function run(steps, state = followStart()) {
  let now = T0, front = null, current = 'Everyday', pagesNow = pages, handAt = -Infinity;
  const acts = [];
  for (const s of steps) {
    now += s.at ?? 1000;
    front = s.front ?? front;
    current = s.current ?? current;
    pagesNow = s.pages ?? pagesNow;
    handAt = s.handAt ?? handAt;
    const r = followStep(state, { ...base, ...s, now, front, current, pages: pagesNow, handAt });
    state = r.state;
    acts.push(r.act);
  }
  return { state, acts, now };
}

test('the timing rules: the line stays 3 s, a hand holds 5 s, a quick change is inside 1.5 s', () => {
  assert.equal(LINE_MS, 3000);
  assert.equal(HAND_MS, 5_000);
  assert.equal(QUICK_MS, 1500);
});

test('off: nothing moves and the state is let go', () => {
  const off = followStep({ ...followStart(), seen: true, key: 'x' }, { ...base, on: false, front: obs, now: T0 });
  assert.equal(off.act, null);
  assert.deepEqual(off.state, followStart());
});

test('no news yet: nothing happens', () => {
  assert.equal(followStep(followStart(), { ...base, front: null, now: T0 }).act, null);
});

test('a fresh page with a followed program in front goes there at once, as a jump with its line', () => {
  const r = run([{ front: obs }]);
  assert.deepEqual(r.acts[0], { kind: 'move', deck: 'Stream', line: 'Follows OBS Studio', quick: true });
  assert.equal(r.state.back, 'Everyday');
});

test('a program comes to the front while the page is open: the deck slides in with its line', () => {
  const r = run([{ front: none }, { front: obs }]);
  assert.deepEqual(r.acts[1], { kind: 'move', deck: 'Stream', line: 'Follows OBS Studio', quick: false });
  assert.equal(r.state.owned, 'Stream');
  assert.equal(r.state.back, 'Everyday');
});

test('the program leaves the front: back to the deck it was on', () => {
  const r = run([{ front: none }, { front: obs }, { front: none, current: 'Stream' }]);
  assert.deepEqual(r.acts[2], { kind: 'move', deck: 'Everyday', line: null, quick: false });
  assert.equal(r.state.owned, '');
});

test('the person went to another deck by hand: the program leaving does not bring them back', () => {
  const r = run([{ front: none }, { front: obs }, { front: none, current: 'Media' }]);
  assert.equal(r.acts[2], null);
});

test('a finger, a sheet or a held key: the tab glows once, and the move comes when it is free', () => {
  const r = run([{ front: none }, { front: obs, busy: true }, { front: obs, busy: false }]);
  assert.deepEqual(r.acts[1], { kind: 'glow', deck: 'Stream' });
  assert.deepEqual(r.acts[2], { kind: 'move', deck: 'Stream', line: 'Follows OBS Studio', quick: false });
  assert.equal(r.state.owned, 'Stream');
});

test('the owner\'s case: a hand change, news 2 s later, the deck moves at 5 s', () => {
  const r = run([
    { front: none, handAt: T0 + 1000 },
    { front: obs, at: 2000, handAt: T0 + 1000 },            // 2 s after the hand: the tab glows, nothing moves
    { front: obs, at: 2000, handAt: T0 + 1000 },            // 4 s after the hand: still held
    { front: obs, at: 1000, handAt: T0 + 1000 },            // 5 s after the hand: it moves
  ]);
  assert.deepEqual(r.acts[1], { kind: 'glow', deck: 'Stream' });
  assert.equal(r.acts[2], null);
  assert.deepEqual(r.acts[3], { kind: 'move', deck: 'Stream', line: 'Follows OBS Studio', quick: false });
  assert.equal(r.state.wait, null);
});

test('within 5 s after the person changed the deck by hand: a glow, not a move', () => {
  const held = run([{ front: none }, { front: obs, handAt: T0 + 1000 - 1 }]);
  assert.deepEqual(held.acts[1], { kind: 'glow', deck: 'Stream' });
  const free = run([{ front: none }, { front: obs, handAt: T0 + 1000 - HAND_MS }]);
  assert.equal(free.acts[1].kind, 'move');
});

test('a program that left the front before the wait is over: no move, not even later', () => {
  const r = run([
    { front: none, handAt: T0 + 1000 },
    { front: obs, at: 1000, handAt: T0 + 1000 },
    { front: none, at: 1000, handAt: T0 + 1000 },
    { front: none, at: 5000, handAt: T0 + 1000 },
  ]);
  assert.deepEqual(r.acts.slice(1), [{ kind: 'glow', deck: 'Stream' }, null, null]);
  assert.equal(r.state.owned, '');
  assert.equal(r.state.wait, null);
});

test('only the newest news waits: the second program of another deck moves when the hand is 5 s old', () => {
  const r = run([
    { front: none, handAt: T0 + 1000 },
    { front: obs, at: 1000, handAt: T0 + 1000 },
    { front: spotify, at: 1000, handAt: T0 + 1000 },
    { front: spotify, at: 3000, handAt: T0 + 1000 },
  ]);
  assert.deepEqual(r.acts[2], { kind: 'glow', deck: 'Media' });
  assert.deepEqual(r.acts[3], { kind: 'move', deck: 'Media', line: 'Follows Spotify', quick: false });
});

test('a change by hand while the move waits drops it: nothing moves later', () => {
  const r = run([
    { front: none, handAt: T0 + 1000 },
    { front: obs, at: 1000, handAt: T0 + 1000 },
    { front: obs, at: 1000, handAt: T0 + 2000 },
    { front: obs, at: 5000, handAt: T0 + 2000 },
  ]);
  assert.deepEqual(r.acts[1], { kind: 'glow', deck: 'Stream' });
  assert.equal(r.acts[2], null);
  assert.equal(r.acts[3], null);
  assert.equal(r.state.owned, '');
  assert.equal(r.state.wait, null);
});

test('a change by hand after the move: the deck stays, no news, no move', () => {
  const r = run([
    { front: none },
    { front: obs },
    { front: obs, at: 1000, handAt: T0 + 3000 },
  ]);
  assert.equal(r.acts[1].kind, 'move');
  assert.equal(r.acts[2], null);
  assert.equal(r.state.owned, 'Stream');
});

test('the way back waits too: held after a hand change, done 5 s later', () => {
  const r = run([
    { front: none },
    { front: obs },                                                 // moved to Stream
    { front: obs, current: 'Everyday', handAt: T0 + 2500, at: 500 },
    { front: obs, current: 'Stream', handAt: T0 + 2600, at: 100 },  // back on Stream by hand
    { front: none, handAt: T0 + 2600, at: 1000 },                   // OBS left: held, the tab glows
    { front: none, handAt: T0 + 2600, at: 4000 },                   // 5 s after the hand: back to Everyday
  ]);
  assert.deepEqual(r.acts[4], { kind: 'glow', deck: 'Everyday' });
  assert.equal(r.acts[3], null);
  assert.deepEqual(r.acts[5], { kind: 'move', deck: 'Everyday', line: null, quick: false });
  assert.equal(r.state.owned, '');
});

test('the way back held, then a change by hand: the way back is dropped', () => {
  const r = run([
    { front: none },
    { front: obs },
    { front: obs, current: 'Stream', handAt: T0 + 2600, at: 100 },
    { front: none, handAt: T0 + 2600, at: 1000 },
    { front: none, handAt: T0 + 3600, current: 'Stream', at: 1000 },
    { front: none, handAt: T0 + 3600, current: 'Stream', at: 5000 },
  ]);
  assert.deepEqual(r.acts[3], { kind: 'glow', deck: 'Everyday' });
  assert.equal(r.acts[4], null);
  assert.equal(r.acts[5], null);
  assert.equal(r.state.owned, '');
});

test('another program of the deck that is in view: nothing moves, and the followed deck is kept', () => {
  const r = run([{ front: none }, { front: obs }, { front: { deck: 'Stream', program: 'Streamlabs' }, current: 'Stream' }]);
  assert.equal(r.acts[2], null);
  assert.equal(r.state.owned, 'Stream');
});

test('a deck that no longer exists is not followed; a followed one that goes is let go', () => {
  const gone = run([{ front: none }, { front: { deck: 'Music', program: 'Spotify' } }]);
  assert.equal(gone.acts[1], null);
  const removed = run([{ front: none }, { front: obs, current: 'Stream' }, { front: obs, pages: ['Everyday'] }]);
  assert.equal(removed.state.owned, '');
  assert.equal(removed.acts[2], null);
});

test('two quick changes: the second is a jump, not a slide', () => {
  const r = run([{ front: none }, { front: obs }, { front: spotify, at: 500 }]);
  assert.equal(r.acts[1].quick, false);
  assert.equal(r.acts[2].quick, true);
  assert.equal(r.acts[2].deck, 'Media');
});

test('the same news again changes nothing', () => {
  assert.equal(run([{ front: none }, { front: obs }, { front: obs }]).acts[2], null);
});

test('a second program of another deck: it moves there, and the way back stays the deck it was on', () => {
  const r = run([{ front: none }, { front: obs }, { front: spotify, at: 5000 }]);
  assert.deepEqual(r.acts[2], { kind: 'move', deck: 'Media', line: 'Follows Spotify', quick: false });
  assert.equal(r.state.back, 'Everyday');
});

test('a reconnect keeps the last key: the same key does nothing', () => {
  const r = run([{ front: none }, { front: obs }, { linked: false }, { front: obs }]);
  assert.equal(r.state.key, `${obs.deck}\n${obs.program}`);
  assert.equal(r.acts[3], null);
});

test('after a reconnect another key goes at once, as a jump with its line', () => {
  const r = run([{ front: none }, { front: obs }, { linked: false }, { front: spotify }]);
  assert.deepEqual(r.acts[3], { kind: 'move', deck: 'Media', line: 'Follows Spotify', quick: true });
});

test('after a reconnect with a followed program in front, the hand and busy rules still hold', () => {
  const busy = run([{ front: none }, { linked: false }, { front: obs, busy: true }]);
  assert.deepEqual(busy.acts[2], { kind: 'glow', deck: 'Stream' });
  const hand = run([{ front: none }, { linked: false }, { front: obs, handAt: T0 + 2000 }]);
  assert.deepEqual(hand.acts[2], { kind: 'glow', deck: 'Stream' });
});
