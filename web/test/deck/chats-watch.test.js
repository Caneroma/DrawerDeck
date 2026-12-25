// What watches the AI chats: the stream is watched only while a page that shows them is on screen, a list that
// starts to ask or is done vibrates only while a page is seen, and the first list of a page or a connection never does.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createChats } from '../../public/js/deck/chats-watch.js';
import { createKept } from '../../public/js/deck/kept.js';

const PC = 1_800_000_000_000;
const MIN = 60_000;

// A store with what the controller uses: state, subscribe, watch and unwatch (counted like the real store).
function fakeStore(state = {}) {
  const s = { connection: 'ready', pcClockOffsetMs: 0, chatsRight: null, chats: null, ...state };
  const listeners = new Set();
  const calls = [];
  return {
    calls,
    getState: () => s,
    set(patch) { Object.assign(s, patch); for (const fn of listeners) fn(); },
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
    watch: async (stream) => { calls.push(['watch', stream]); },
    unwatch: async (stream) => { calls.push(['unwatch', stream]); },
  };
}

const list = (...chats) => ({ chats });
const chat = (id, state, more = {}) => ({ id, program: 'Claude Code', title: 'Fix', state: 'CHAT_STATE_' + state, sinceMs: PC - 2 * MIN, ...more });

// `clock.t` is this phone's clock. A page's first seconds are its baseline, so a test that expects news moves the clock on.
function setup(extra = {}) {
  const store = fakeStore();
  const kept = { chats: null };
  const buzzes = [];
  const clock = { t: PC };
  const chats = createChats({ store, kept, vibrate: (p) => buzzes.push(p), now: () => clock.t, ...extra });
  // the kept news is what the Deck reads; a stream that is not watched keeps its last list there
  const feed = (value) => { store.set({ chats: value }); kept.chats = value ?? kept.chats; };
  return { store, kept, chats, buzzes, feed, clock };
}
const PAST_BASELINE = 3 * 1000;   // more than the controller's first seconds

test('the stream is watched while a page that shows the chats is on screen, and stops when the last one leaves', () => {
  const { store, chats } = setup();
  chats.use('deck', true);
  chats.use('pc', true);
  chats.use('deck', false);
  assert.deepEqual(store.calls, [['watch', 'chats']], 'one watch for both pages');
  chats.use('pc', false);
  assert.deepEqual(store.calls, [['watch', 'chats'], ['unwatch', 'chats']]);
});

test('the first list after a page is opened never vibrates, even for a chat that is asking already', () => {
  const { chats, buzzes, feed } = setup();
  chats.use('deck', true);
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.deepEqual(buzzes, []);
});

test('a chat that starts to ask while the page is on screen vibrates once', () => {
  const { chats, buzzes, feed, clock } = setup();
  chats.use('deck', true);
  clock.t += PAST_BASELINE;
  feed(list(chat(1, 'WORKING')));
  feed(list(chat(1, 'NEEDS_YOU')));
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.deepEqual(buzzes, [200]);
});

test('a done chat vibrates 40 ms, and a list that comes while no page shows the chats vibrates for nothing', () => {
  const { chats, buzzes, feed, store, clock } = setup();
  chats.use('deck', true);
  clock.t += PAST_BASELINE;
  feed(list(chat(1, 'WORKING')));
  chats.use('deck', false);
  feed(list(chat(1, 'DONE')));
  assert.deepEqual(buzzes, [], 'no page on screen: not seen');
  chats.use('pc', true);
  clock.t += PAST_BASELINE;
  feed(list(chat(1, 'DONE')));
  assert.deepEqual(buzzes, [], 'the page is opened: what is done already is the baseline');
  feed(list(chat(1, 'WORKING')));
  feed(list(chat(1, 'DONE')));
  assert.deepEqual(buzzes, [40]);
  assert.equal(store.calls.at(-1)[0], 'watch');
});

test('a new connection starts again with a baseline: a chat that asks after the sign-in is not news, a later change is', () => {
  const { chats, buzzes, feed, store, clock } = setup();
  chats.use('deck', true);
  clock.t += PAST_BASELINE;
  feed(list(chat(1, 'WORKING')));
  store.set({ connection: 'reconnecting' });
  store.set({ connection: 'ready' });
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.deepEqual(buzzes, [], 'the first list after the connection is the baseline');
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.deepEqual(buzzes, []);
  clock.t += PAST_BASELINE;
  feed(list(chat(1, 'DONE')));
  assert.deepEqual(buzzes, [40]);
});

test('the views are the kept chats, dimmed while the PC is away', () => {
  const { chats, feed, kept, store } = setup();
  chats.use('deck', true);
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.equal(chats.views()[0].lamp, true);
  store.set({ connection: 'offline' });
  kept.chats = kept.chats ?? list(chat(1, 'NEEDS_YOU'));
  const [away] = chats.views();
  assert.equal(away.away, true);
  assert.equal(away.lamp, false);
});

test('the right the PC gave the chats is read from the store', () => {
  const { chats, store } = setup();
  assert.equal(chats.right(), null);
  store.set({ chatsRight: 'missing' });
  assert.equal(chats.right(), 'missing');
});

test('the views ask for nothing and hold nothing: the kept list is only read', () => {
  const { chats, kept, store } = setup();
  kept.chats = list(chat(1, 'WORKING'));
  chats.views();
  assert.deepEqual(store.calls, []);
});

test('the lists of the first seconds after a page opens are the baseline, even when the host sends an empty one first', () => {
  // The PC sends the list as it is when a watch starts: nothing at first, then the chats it has read. The chats of that
  // first read were there when the page opened, so they do not vibrate.
  const clock = { t: 0 };
  const { store, chats, buzzes, feed } = setup({ now: () => clock.t });
  chats.use('deck', true);
  feed(list());
  clock.t = 400;
  feed(list(chat(1, 'NEEDS_YOU'), chat(2, 'DONE')));
  assert.deepEqual(buzzes, [], 'what the first read shows is what was there');
  clock.t = 2600;
  feed(list(chat(1, 'WORKING'), chat(2, 'DONE')));
  feed(list(chat(1, 'NEEDS_YOU'), chat(2, 'DONE')));
  assert.deepEqual(buzzes, [200], 'after the first seconds a change is news');
  assert.ok(store);
});

test('a page that opens with the PC away counts its first seconds from the next connection', () => {
  const clock = { t: 0 };
  const { store, chats, buzzes, feed } = setup({ now: () => clock.t });
  store.set({ connection: 'offline' });
  chats.use('deck', true);
  clock.t = 10_000;
  store.set({ connection: 'ready' });
  feed(list(chat(1, 'NEEDS_YOU')));
  assert.deepEqual(buzzes, [], 'the first list after the connection is back is the baseline');
});

test('no chats are shown while the PC says the chats right is missing or older, even with known chats kept', () => {
  for (const right of ['missing', 'older']) {
    const { chats, kept, store } = setup();
    kept.chats = list(chat(1, 'WORKING'));
    store.set({ chatsRight: right });
    assert.deepEqual(chats.views(), [], right);
  }
});

test('the next change of a shown time is given to the screens, so that "Just now" turns into "1 min" by itself', () => {
  const { chats, kept, clock } = setup();
  kept.chats = list(chat(1, 'WORKING', { sinceMs: PC - 20_000 }));
  assert.equal(chats.nextChangeMs(), 40_000);
  clock.t += 40_000;
  assert.equal(chats.views()[0].time, '1 min');
});

// A held empty list (kept.js) counts when its time is over. The screens are woken for that moment by nextChangeMs, so
// that they draw the empty list at once, without any news from the PC.
test('nextChangeMs gives the time until a held empty list counts, so the screens draw it then', () => {
  const timers = [];
  let t = PC;
  const store = fakeStore({ connection: 'ready', chatsRight: 'given', chats: list(chat(1, 'WORKING', { sinceMs: PC - 30_000 })) });
  const kept = createKept(store, {
    now: () => t,
    setTimer: (fn, ms) => { timers.push({ at: t + ms, fn }); return timers.length; },
    clearTimer: (id) => { if (timers[id - 1]) timers[id - 1].fn = null; },
  });
  const chats = createChats({ store, kept, vibrate: () => {}, now: () => t });
  const advance = (ms) => { t += ms; for (const timer of timers) if (timer.fn && timer.at <= t) { const fn = timer.fn; timer.fn = null; fn(); } };
  store.set({ chats: null });
  store.set({ chats: list() });
  assert.equal(chats.nextChangeMs(), 1500, 'the hold ends before the next minute of the shown chat (30 s)');
  advance(1000);
  assert.equal(chats.nextChangeMs(), 500);
  advance(500);
  assert.deepEqual(chats.views(), [], 'the empty list counts, and nothing is shown');
  assert.equal(chats.nextChangeMs(), null, 'nothing shown: nothing to wait for');
});
