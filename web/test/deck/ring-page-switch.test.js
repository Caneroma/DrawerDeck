// A ringing timer does not ring anew when the page changes or the connection comes back. The registry learns a timer only from a
// list that came (a stream that is off says nothing), and a page's watch on the timers begins before the page before it lets go,
// so the list is never dropped between two pages. Over the real store and a fake connection: a timer whose ringing is over, a
// timer stopped a second before the change, and a lost connection that comes back. The rounds: Deck, Music, Touchpad, PC, Deck.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createStore } from '../../public/js/core/store.js';
import { decode } from '../../public/js/core/proto.js';
import { memoryStorage, writeIdentity } from '../../public/js/core/persist.js';
import { FakeSocket, fakeClock, fakeKeys, serverFrame, serverHello } from '../core/fakes.js';
import { createRinging, learnRinging, RING_MS, RING_AGAIN_MS } from '../../public/js/deck/timer-model.js';
import { createTimerWatch, switchPage } from '../../public/js/ui/ring-head-model.js';

const SCOPES = ['SCOPE_USAGE_READ', 'SCOPE_SYSTEM_READ', 'SCOPE_MACROS_READ', 'SCOPE_MACROS_RUN', 'SCOPE_INPUT_CONTROL'];
const flush = () => new Promise((resolve) => setImmediate(resolve));
const UP = { macroId: 'tea', name: 'Tea', state: 'TIMER_STATE_UP', lengthMs: 300_000, leftMs: 0 };
const PIZZA = { macroId: 'pizza', name: 'Pizza', state: 'TIMER_STATE_UP', lengthMs: 600_000, leftMs: 0 };

const requestsOf = (socket) => socket.sent.map((bytes) => decode('Envelope', bytes)).filter((env) => env.request).map((env) => env.request);
const unwatchesSent = () => FakeSocket.instances.flatMap(requestsOf).filter((r) => r.unwatch?.stream === 'STREAM_TIMERS').length;
const latest = () => FakeSocket.instances.at(-1);

// the real store over a fake connection, ready (a stored identity, the PC says hello, the auth answers)
async function readyWorld() {
  FakeSocket.reset();
  const clock = fakeClock();
  const storage = memoryStorage();
  writeIdentity(storage, { deviceId: 'dev-1', hostId: 'host-1', hostName: 'Studio PC' });
  const store = createStore({
    storage, keys: fakeKeys(), clock, location: { hash: '', pathname: '/app', search: '' },
    history: { state: null, replaceState() {} }, eventTarget: { addEventListener() {} },
    socketFactory: (url) => new FakeSocket(url), url: () => 'wss://pc.test:47653/', deviceName: () => 'Browser', random: () => 1,
  });
  store.init();
  latest().serverOpen();
  latest().serverSend(serverHello());
  await flush();
  latest().serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: '', serverTimeMs: 1 } }));
  await flush();
  return { store, clock };
}

// the registry with a clock the test moves and a queue of its waits, which the test runs
function ringingWorld() {
  let t = 1000;
  const queue = [];
  const ringing = createRinging({
    now: () => t,
    later: (fn, ms) => { const item = { at: t + ms, fn }; queue.push(item); return item; },
    cancel: (item) => { if (item) item.fn = null; },
  });
  const run = (ms) => { t += ms; for (const item of queue) if (item.fn && item.at <= t) { const fn = item.fn; item.fn = null; fn(); } };
  return { ringing, run, now: () => t };
}

// what the shell does on a page change, with the Deck's own watch: the store's list is passed to the registry on each change
function pageChain({ store, ringing, now }) {
  const watch = createTimerWatch({ watch: (s) => store.watch(s), unwatch: (s) => store.unwatch(s) });
  const learn = () => {
    const state = store.getState();
    learnRinging(ringing, state.timers ? state.timers.timers : null, { receivedAt: state.timersAt ?? 0, nowAt: now() });
  };
  store.subscribe(learn);
  let page = 'deck';
  const change = (tab) => {
    switchPage({
      watch,
      wantNext: tab !== 'deck',
      hide: () => { if (page === 'deck' && tab !== 'deck') store.unwatch('timers'); },   // the Deck lets its own watch go
      show: () => { if (tab === 'deck') store.watch('timers'); },                         // and the Deck watches again on show
    });
    page = tab;
  };
  return { change, learn };
}

test('the registry learns from a list that came, and from nothing while the stream is off (timers null)', () => {
  const { ringing, now } = ringingWorld();
  learnRinging(ringing, [UP], { receivedAt: 1000, nowAt: now() });
  assert.notEqual(ringing.since('tea'), null, 'a list that says up starts the ringing');
  learnRinging(ringing, null, { receivedAt: 1000, nowAt: now() });
  assert.notEqual(ringing.since('tea'), null, 'no list (the stream is off) keeps what rings');
  learnRinging(ringing, [], { receivedAt: 1000, nowAt: now() });
  assert.equal(ringing.since('tea'), null, 'a list without the timer forgets it');
});

test('a page switch: the next page watches before the page before it lets go; the decrement comes after the show', () => {
  const order = [];
  const watch = createTimerWatch({ watch: () => order.push('watch'), unwatch: () => order.push('unwatch') });
  switchPage({ watch, wantNext: true, hide: () => order.push('hide'), show: () => order.push('show') });
  assert.deepEqual(order, ['watch', 'hide', 'show'], 'Deck to Music: the count never reaches zero');
  order.length = 0;
  switchPage({ watch, wantNext: false, hide: () => order.push('hide'), show: () => order.push('show') });
  assert.deepEqual(order, ['hide', 'show', 'unwatch'], 'Music to the Deck: the Deck watches first, then the shell lets go');
});

test('a timer whose ringing is over does not come back over Deck, Music, Touchpad, PC and Deck; no unwatch is sent in between', async () => {
  const { store } = await readyWorld();
  const { ringing, run, now } = ringingWorld();
  const chain = pageChain({ store, ringing, now });
  store.watch('timers');   // the Deck is on show
  latest().serverSend(serverFrame({ event: { timerList: { timers: [UP] } } }));
  await flush();
  chain.learn();
  assert.notEqual(ringing.since('tea'), null, 'it rings from the moment the list came');
  run(RING_MS + 1);
  for (const tab of ['music', 'touch', 'pc', 'deck']) chain.change(tab);
  assert.notEqual(store.getState().timers, null, 'the list is still there after the round');
  assert.equal(ringing.since('tea'), null, 'it does not ring again');
  assert.equal(ringing.leftMs('tea', now()), 0);
  assert.equal(unwatchesSent(), 0, 'no unwatch of the timers was sent in between');
});

test('a timer stopped a second before the change of page: its wait for the next ring is not lost', async () => {
  const { store } = await readyWorld();
  const { ringing, run, now } = ringingWorld();
  const chain = pageChain({ store, ringing, now });
  store.watch('timers');
  latest().serverSend(serverFrame({ event: { timerList: { timers: [PIZZA] } } }));
  await flush();
  chain.learn();
  ringing.stop('pizza');   // a tap a second before the change of page
  run(1000);
  chain.change('music');
  chain.change('deck');
  assert.equal(ringing.since('pizza'), null, 'stopped: it does not ring now');
  assert.equal(unwatchesSent(), 0);
  run(RING_AGAIN_MS);      // the PC still says up: it rings again after the wait, and the wait was not lost
  assert.notEqual(ringing.since('pizza'), null, 'it rings again');
});

test('a lost connection that comes back: the list is asked again and a timer that was over does not ring anew', async () => {
  const { store, clock } = await readyWorld();
  const { ringing, run, now } = ringingWorld();
  const chain = pageChain({ store, ringing, now });
  store.watch('timers');
  latest().serverSend(serverFrame({ event: { timerList: { timers: [UP] } } }));
  await flush();
  chain.learn();
  run(RING_MS + 1);
  chain.change('music');
  latest().serverClose(1006);
  clock.advance(1000);
  latest().serverOpen();
  latest().serverSend(serverHello());
  await flush();
  latest().serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: '', serverTimeMs: 1 } }));
  await flush();
  latest().serverSend(serverFrame({ event: { timerList: { timers: [UP] } } }));
  await flush();
  chain.learn();
  assert.equal(ringing.since('tea'), null, 'it was over before the connection went: it stays over');
  assert.equal(ringing.leftMs('tea', now()), 0);
});
