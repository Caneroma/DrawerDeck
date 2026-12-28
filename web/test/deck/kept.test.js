import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createKept } from '../../public/js/deck/kept.js';

// A store with the calls kept.js uses: state, and subscribe() that calls back on every change.
function fakeStore(state) {
  const s = { ...state };
  const listeners = new Set();
  return {
    getState: () => s,
    set(patch) { Object.assign(s, patch); for (const fn of listeners) fn(); },
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
  };
}

test('keeps the last media, system and usage the PC sent, also after the stream stops', () => {
  const store = fakeStore({ deviceId: 'pc-1', media: { title: 'Night Drive' }, mediaReceivedAtMs: 500, system: null, usage: null });
  const kept = createKept(store);
  assert.deepEqual(kept.media, { title: 'Night Drive' });
  assert.equal(kept.mediaAt, 500);
  store.set({ media: null, mediaReceivedAtMs: null });          // the store forgets a stream nobody watches
  assert.deepEqual(kept.media, { title: 'Night Drive' });
  assert.equal(kept.mediaAt, 500);
  store.set({ system: { cpu: 12 } });
  assert.deepEqual(kept.system, { cpu: 12 });
});

test('a new snapshot replaces the kept one, with its arrival time', () => {
  const store = fakeStore({ deviceId: 'pc-1', media: { title: 'A' }, mediaReceivedAtMs: 1 });
  const kept = createKept(store);
  store.set({ media: { title: 'B' }, mediaReceivedAtMs: 2 });
  assert.deepEqual(kept.media, { title: 'B' });
  assert.equal(kept.mediaAt, 2);
});

test('another PC, or the same one after Forget, forgets everything kept', () => {
  const store = fakeStore({ deviceId: 'pc-1', media: { title: 'A' }, mediaReceivedAtMs: 1, usage: { x: 1 } });
  const kept = createKept(store);
  store.set({ deviceId: 'pc-2', media: null, mediaReceivedAtMs: null, usage: null });   // the store starts again too
  assert.equal(kept.media, null);
  assert.equal(kept.mediaAt, null);
  assert.equal(kept.usage, null);
});

test('the object keeps its identity, so a page holding it sees the change', () => {
  const store = fakeStore({ deviceId: 'pc-1', media: null });
  const kept = createKept(store);
  const same = kept;
  store.set({ media: { title: 'C' }, mediaReceivedAtMs: 3 });
  assert.equal(same, kept);
  assert.equal(same.media.title, 'C');
});

test('mediaEnd: null while the store has its own media and is connected, else the moment that stopped', () => {
  let t = 100;
  const store = fakeStore({ deviceId: 'pc-1', connection: 'ready', media: { title: 'A' }, mediaReceivedAtMs: 1 });
  const kept = createKept(store, { now: () => t });
  assert.equal(kept.mediaEnd, null);
  t = 200; store.set({ media: null, mediaReceivedAtMs: null });   // the stream stops
  assert.equal(kept.mediaEnd, 200);
  t = 900; store.set({ system: { cpu: 1 } });
  assert.equal(kept.mediaEnd, 200);
  store.set({ media: { title: 'A' }, mediaReceivedAtMs: 900 });
  assert.equal(kept.mediaEnd, null);
});

test('mediaEnd: a lost connection stops the time until the PC sends news again', () => {
  let t = 100;
  const store = fakeStore({ deviceId: 'pc-1', connection: 'ready', media: { title: 'A' }, mediaReceivedAtMs: 1 });
  const kept = createKept(store, { now: () => t });
  t = 200; store.set({ connection: 'reconnecting' });
  t = 500; store.set({ connection: 'connecting' });
  assert.equal(kept.mediaEnd, 200);
  store.set({ connection: 'ready' });             // connected, but what the store holds is still the old news
  assert.equal(kept.mediaEnd, 200);
  store.set({ media: { title: 'A' }, mediaReceivedAtMs: 600 });
  assert.equal(kept.mediaEnd, null);
});

test('the graph keeps the last 60 CPU and GPU loads, one per new system news', () => {
  const store = fakeStore({ deviceId: 'pc-1', system: { cpuUsagePercent: 10, gpuUsagePercent: 20 } });
  const kept = createKept(store);
  assert.deepEqual(kept.graph.cpu, [10]);
  assert.deepEqual(kept.graph.gpu, [20]);
  store.set({ system: { cpuUsagePercent: 11, gpuUsagePercent: undefined } });
  assert.deepEqual(kept.graph.cpu, [10, 11]);
  assert.deepEqual(kept.graph.gpu, [20, null]);   // no load news: a gap, the value does not repeat
  store.set({ system: { cpuUsagePercent: 11, gpuUsagePercent: 22 } });
  store.set({ connection: 'offline' });   // the same news again is not a new point
  assert.equal(kept.graph.cpu.length, 3);
  for (let i = 0; i < 70; i++) store.set({ system: { cpuUsagePercent: i, gpuUsagePercent: i } });
  assert.equal(kept.graph.cpu.length, 60);
  assert.equal(kept.graph.cpu[59], 69);
});

test('another PC starts the graph again', () => {
  const store = fakeStore({ deviceId: 'pc-1', system: { cpuUsagePercent: 5, gpuUsagePercent: 5 } });
  const kept = createKept(store);
  store.set({ deviceId: 'pc-2', system: null });
  assert.deepEqual(kept.graph, { cpu: [], gpu: [], down: [], up: [] });
});


test('keeps the last AI chats the PC sent, also after the stream stops, and forgets them for another PC', () => {
  const list = { chats: [{ id: 1, state: 'CHAT_STATE_WORKING' }] };
  const store = fakeStore({ deviceId: 'pc-1', chats: list });
  const kept = createKept(store);
  assert.deepEqual(kept.chats, list);
  store.set({ chats: null });   // the store forgets a stream nobody watches
  assert.deepEqual(kept.chats, list);
  store.set({ deviceId: 'pc-2', chats: null });
  assert.equal(kept.chats, null);
});

// ---- AI chats: what the screens keep when the PC's chats right is gone, and when an empty list counts

const CHATS = { chats: [{ id: 1, state: 'CHAT_STATE_WORKING' }] };
const NOTHING = { chats: [] };

function timedStore(state) {
  const s = { ...state };
  const listeners = new Set();
  return {
    getState: () => s,
    set(patch) { Object.assign(s, patch); for (const fn of listeners) fn(); },
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
  };
}

// A clock for the hold: setTimer(fn, ms) runs fn once `advance` has moved past ms.
function holdClock() {
  let now = 0;
  const timers = new Map();
  let next = 1;
  return {
    now: () => now,
    setTimer(fn, ms) { const id = next++; timers.set(id, { at: now + ms, fn }); return id; },
    clearTimer(id) { timers.delete(id); },
    advance(ms) {
      now += ms;
      for (const [id, t] of [...timers]) if (t.at <= now) { timers.delete(id); t.fn(); }
    },
  };
}

test('a PC that no longer gives the chats right: the kept chats are dropped at once', () => {
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store);
  assert.deepEqual(kept.chats, CHATS);
  store.set({ chatsRight: 'missing', chats: null });
  assert.equal(kept.chats, null);
  store.set({ chatsRight: 'missing', chats: CHATS });   // a list the PC sends after the refusal is not kept either
  assert.equal(kept.chats, null);
});

test('a PC without the chats stream (older) drops the kept chats too', () => {
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store);
  store.set({ chatsRight: 'older' });
  assert.equal(kept.chats, null);
});

test('an empty list at a fresh watch that replaces known chats is held 1.5 s, the known chats stand meanwhile', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  store.set({ chats: null });          // the page left: the store forgets the chats
  store.set({ chats: NOTHING });       // the page is back: the PC answers with nothing first
  assert.deepEqual(kept.chats, CHATS, 'the known chats stand while the empty list is held');
  clock.advance(1400);
  assert.deepEqual(kept.chats, CHATS, 'not yet 1.5 s');
  clock.advance(200);
  assert.deepEqual(kept.chats, NOTHING, 'still the last one after 1.5 s: it counts');
});

test('a held empty list is dropped when the chats come before 1.5 s are over', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  store.set({ chats: null });
  store.set({ chats: NOTHING });
  clock.advance(400);
  store.set({ chats: CHATS });
  assert.deepEqual(kept.chats, CHATS);
  clock.advance(3000);
  assert.deepEqual(kept.chats, CHATS, 'the held empty list never counts once a newer list came');
});

test('a fresh empty list after the connection is back is held the same way', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  store.set({ connection: 'reconnecting' });
  store.set({ connection: 'ready', chats: NOTHING });
  assert.deepEqual(kept.chats, CHATS);
  clock.advance(1500);
  assert.deepEqual(kept.chats, NOTHING);
});

test('an empty list during a watch counts at once: the last chat went away', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  store.set({ chats: NOTHING });
  assert.deepEqual(kept.chats, NOTHING);
});

test('an empty list at a fresh watch counts at once when there were no known chats', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: null, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  store.set({ chats: NOTHING });
  assert.deepEqual(kept.chats, NOTHING);
});

test('the hold tells how long an empty list still waits, and nothing once it has counted or been dropped', () => {
  const clock = holdClock();
  const store = timedStore({ deviceId: 'pc-1', connection: 'ready', chats: CHATS, chatsRight: 'given' });
  const kept = createKept(store, { now: clock.now, setTimer: clock.setTimer, clearTimer: clock.clearTimer });
  assert.equal(kept.holdLeftMs(), null, 'no hold while the list is the last one');
  store.set({ chats: null });
  store.set({ chats: NOTHING });
  assert.equal(kept.holdLeftMs(), 1500);
  clock.advance(400);
  assert.equal(kept.holdLeftMs(), 1100);
  clock.advance(1100);
  assert.equal(kept.holdLeftMs(), null, 'it has counted');
  assert.deepEqual(kept.chats, NOTHING);
  store.set({ chats: null });
  store.set({ chats: NOTHING });
  store.set({ chats: CHATS });
  assert.equal(kept.holdLeftMs(), null, 'a newer list drops the hold');
});

test('the network graph keeps the last 60 down and up rates in Mbit/s, one per new system news', () => {
  const MBIT = 125_000;
  const store = fakeStore({ deviceId: 'pc-1', system: { netRxBytesPerSec: 40 * MBIT, netTxBytesPerSec: 4 * MBIT } });
  const kept = createKept(store);
  assert.deepEqual(kept.graph.down, [40]);
  assert.deepEqual(kept.graph.up, [4]);
  store.set({ system: { netRxBytesPerSec: undefined, netTxBytesPerSec: 8 * MBIT } });
  assert.deepEqual(kept.graph.down, [40, null], 'no reading: a gap');
  assert.deepEqual(kept.graph.up, [4, 8]);
  for (let i = 0; i < 70; i++) store.set({ system: { netRxBytesPerSec: i * MBIT, netTxBytesPerSec: 0 } });
  assert.equal(kept.graph.down.length, 60);
  assert.equal(kept.graph.down[59], 69);
  store.set({ deviceId: 'pc-2', system: null });
  assert.deepEqual(kept.graph.down, [], 'another PC starts the graph again');
});
