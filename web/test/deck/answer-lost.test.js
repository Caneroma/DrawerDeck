// An answer on its way when the link drops: the page says neither Allowed nor failed. Only a list that came after the loss, while
// the PC is ready again, may decide it. Over the real store and a fake connection (the list stays while the link is down; the
// new one comes on the new link). And the time an OpenCode answer has: 20 s for the request, Claude's 15 s stay.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createStore } from '../../public/js/core/store.js';
import { memoryStorage, writeIdentity } from '../../public/js/core/persist.js';
import { createRequestTracker } from '../../public/js/core/requests.js';
import { FakeSocket, fakeClock, fakeKeys, serverFrame, serverHello } from '../core/fakes.js';
import { createAnswerer, answerKeyOf, answerResult, awayLineOf } from '../../public/js/deck/answer-model.js';

const SCOPES = ['SCOPE_USAGE_READ', 'SCOPE_SYSTEM_READ', 'SCOPE_MACROS_READ', 'SCOPE_MACROS_RUN', 'SCOPE_CHATS_READ', 'SCOPE_CHATS_ANSWER', 'SCOPE_INPUT_CONTROL'];
const flush = () => new Promise((resolve) => setImmediate(resolve));
const latest = () => FakeSocket.instances.at(-1);
const ask = (id) => ({ id, source: 'OpenCode', title: 'Refactor the parser', project: 'web-shop', sinceMs: 1000, leftMs: 0, command: { command: 'npm run build', says: 'Builds the shop.' } });
const askList = (asks) => ({ asks });

async function linkUp(store) {
  latest().serverOpen();
  latest().serverSend(serverHello());
  await flush();
  latest().serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: '', serverTimeMs: 1 } }));
  await flush();
}
function world() {
  FakeSocket.reset();
  const clock = fakeClock();
  const storage = memoryStorage();
  writeIdentity(storage, { deviceId: 'dev-1', hostId: 'host-1', hostName: 'Studio PC' });
  const store = createStore({
    storage, keys: fakeKeys(), clock, location: { hash: '', pathname: '/app', search: '' },
    history: { state: null, replaceState() {} }, eventTarget: { addEventListener() {} },
    socketFactory: (url) => new FakeSocket(url), url: () => 'wss://pc.test:47653/', deviceName: () => 'Browser', random: () => 1,
  });
  return { store, clock };
}
function answererFor(store, clock) {
  return createAnswerer({
    send: (id, body, opts) => store.answerChat(id, body, opts),
    after: (ms, fn) => { const t = clock.setTimeout(fn, ms); return () => clock.clearTimeout(t); },
    onChange() {},
    now: () => performance.now(),
  });
}
// the link drops with the answer on its way, the page repaints while it is down, then the link is back with `next` as the list
async function dropAndBack({ withAsk }) {
  const { store, clock } = world();
  store.init();
  await linkUp(store);
  latest().serverSend(serverFrame({ event: { chatAsks: askList([ask('a')]) } }));
  await flush();
  const answerer = answererFor(store, clock);
  answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' });
  await flush();
  latest().serverClose(1006);   // the link ends: the answer on its way is lost
  await flush();
  assert.equal(answerer.state('a').phase, 'lost', 'neither allowed nor failed');
  // the page repaints while the link is down: the old list still holds the ask, and it may not decide
  const down = store.getState();
  answerer.reconcile(down.chatAsks, { readyNow: down.connection === 'ready', listAt: down.chatAsksAt ?? 0 });
  assert.equal(answerer.state('a').phase, 'lost', 'the list from before the loss does not decide');
  assert.equal(awayLineOf(answerer.state('a')), 'Looking for your PC.', 'and nothing is said about nothing being sent');
  // the link is back: the new list comes after the loss
  clock.advance(1000);
  latest().serverOpen();
  latest().serverSend(serverHello());
  await flush();
  latest().serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: '', serverTimeMs: 1 } }));
  await flush();
  assert.equal(store.getState().chatAsks, null, 'a new link starts without the old list');
  latest().serverSend(serverFrame({ event: { chatAsks: askList(withAsk ? [ask('a')] : []) } }));
  await flush();
  const now = store.getState();
  answerer.reconcile(now.chatAsks, { readyNow: now.connection === 'ready', listAt: now.chatAsksAt });
  return { answerer, store };
}

test('the list that came before the loss does not decide; the list after it, with the ask waiting, lets the ask be answered again', async () => {
  const { answerer } = await dropAndBack({ withAsk: true });
  assert.equal(answerer.state('a'), undefined, 'the ask still waits on the PC: it may be answered again');
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' }), true);
});

test('the list after the loss without the ask: the ask is over, and the page says "Too late" for it', async () => {
  const { answerer, store } = await dropAndBack({ withAsk: false });
  assert.equal(answerer.state('a').phase, 'lost', 'nothing is sent again');
  const state = store.getState();
  assert.equal(answerKeyOf({ state: answerer.state('a'), waiting: false, listFresh: state.chatAsksAt > answerer.lostAt('a') }), 'late');
  assert.equal(answerResult(answerer.state('a')), null);
});

test('a request keeps its own time limit: 20 s for an OpenCode answer, the connection\'s 15 s otherwise', async () => {
  const sent = [];
  const clock = fakeClock();
  const tracker = createRequestTracker({ clock, timeoutMs: 15_000, encode: (id, body) => ({ id, body }), send: (bytes) => { sent.push(bytes); return true; } });
  let settled = null;
  tracker.request({ answerChat: {} }, { timeoutMs: 20_000 }).then((r) => { settled = r; });
  clock.advance(16_000);
  await flush();
  assert.equal(settled, null, 'at 16 s an OpenCode answer is still waited for');
  clock.advance(4_000);
  await flush();
  assert.equal(settled?.code, 'TIMEOUT', 'at 20 s it times out');
  let claude = null;
  tracker.request({ answerChat: {} }).then((r) => { claude = r; });
  clock.advance(15_000);
  await flush();
  assert.equal(claude?.code, 'TIMEOUT', 'Claude\'s keeps the connection\'s 15 s');
});

// Both ways a link can go while an answer is on its way, in the real store: the socket closes (reported at once), or it goes
// silent and the keep-alive notices it (a ping with no answer within 9 s of the last word; the time limit is never reached first).
// Neither may say "nothing was sent", nor offer the same ask again before a list that came after the loss.
async function onItsWay() {
  const { store, clock } = world();
  store.init();
  await linkUp(store);
  latest().serverSend(serverFrame({ event: { chatAsks: askList([ask('a')]) } }));
  await flush();
  const answerer = answererFor(store, clock);
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' }), true);
  await flush();
  return { store, clock, answerer };
}
function assertLostNotResent(answerer, store) {
  assert.equal(answerer.state('a').phase, 'lost');
  assert.equal(awayLineOf(answerer.state('a')), 'Looking for your PC.', 'not "Nothing was sent."');
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' }), false, 'the same ask is not offered again');
  const s = store.getState();
  answerer.reconcile(s.chatAsks, { readyNow: s.connection === 'ready', listAt: s.chatAsksAt ?? 0 });
  assert.equal(answerer.state('a').phase, 'lost', 'the old list, or no list, decides nothing');
}

test('the socket closes while the answer is on its way: the connection is reported lost at once, and nothing is offered again', async () => {
  const { store, answerer } = await onItsWay();
  latest().serverClose(1006);
  await flush();
  assert.notEqual(store.getState().connection, 'ready', 'reported lost at once');
  assertLostNotResent(answerer, store);
});

test('the link goes silent while the answer is on its way: the keep-alive notices it within 9 s, before the 20 s time limit', async () => {
  const { store, clock, answerer } = await onItsWay();
  const pings = () => latest().sent.length;
  const before = pings();
  clock.advance(5000);   // quiet for 5 s: the page asks with a ping
  await flush();
  assert.ok(pings() > before, 'a ping goes out');
  assert.equal(store.getState().connection, 'ready', 'not yet noticed: the PC has 4 s to answer');
  assert.equal(answerer.state('a').phase, 'sending');
  clock.advance(4000);   // no answer to the ping: the link is lost
  await flush();
  assert.notEqual(store.getState().connection, 'ready', 'noticed by the keep-alive');
  assertLostNotResent(answerer, store);
});
