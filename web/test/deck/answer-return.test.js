// The sheet when the connection comes back while an answer was on its way (sending or lost). The sheet stays, "Looking for your PC.",
// until the first list after the return is there: that list decides (its result, the ask again, or "Too late"). No list within 5 s
// after the return: the sheet closes. An ask nobody answered closes as before. Over the real store and a fake connection.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createStore } from '../../public/js/core/store.js';
import { memoryStorage, writeIdentity } from '../../public/js/core/persist.js';
import { FakeSocket, fakeClock, fakeKeys, serverFrame, serverHello } from '../core/fakes.js';
import { createAnswerer, answerKeyOf, endedOutcomes, pendingAsks, answerWaitOf, awayLineOf, RETURN_WAIT_MS } from '../../public/js/deck/answer-model.js';

const SCOPES = ['SCOPE_USAGE_READ', 'SCOPE_SYSTEM_READ', 'SCOPE_MACROS_READ', 'SCOPE_MACROS_RUN', 'SCOPE_CHATS_READ', 'SCOPE_CHATS_ANSWER', 'SCOPE_INPUT_CONTROL'];
const flush = () => new Promise((resolve) => setImmediate(resolve));
const latest = () => FakeSocket.instances.at(-1);
const ask = (id) => ({ id, source: 'OpenCode', title: 'Refactor the parser', project: 'web-shop', sinceMs: 1000, leftMs: 0, command: { command: 'npm run build', says: 'Builds the shop.' } });
const endedAsk = (id, outcome) => ({ id, ended: { outcome } });
const askList = (asks) => ({ asks });

async function linkUp() {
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
// the answer on its way when the link drops, and the link back: `readySince` is the moment the link was ready again
async function returned({ answered = 'sending' } = {}) {
  const { store, clock } = world();
  store.init();
  await linkUp();
  latest().serverSend(serverFrame({ event: { chatAsks: askList([ask('a')]) } }));
  await flush();
  const answerer = createAnswerer({
    send: (id, body, opts) => store.answerChat(id, body, opts),
    after: (ms, fn) => { const t = clock.setTimeout(fn, ms); return () => clock.clearTimeout(t); },
    onChange() {}, now: () => performance.now(),
  });
  answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' });
  await flush();
  latest().serverClose(1006);
  await flush();
  clock.advance(1000);
  latest().serverOpen();
  latest().serverSend(serverHello());
  await flush();
  latest().serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: '', serverTimeMs: 1 } }));
  await flush();
  const readySince = performance.now();
  assert.equal(store.getState().connection, 'ready');
  assert.equal(store.getState().chatAsks, null, 'a new link starts without the old list');
  return { store, clock, answerer, readySince };
}
const waitNow = (r, extra = {}) => {
  const s = r.store.getState();
  return answerWaitOf({ phase: r.answerer.state('a')?.phase, lostAt: r.answerer.lostAt('a'), readySince: r.readySince, ready: s.connection === 'ready', list: s.chatAsks, listAt: s.chatAsksAt ?? 0, nowAt: r.readySince + 1000, ...extra });
};

test('the answer was sent and the link came back with no list yet: the sheet stays, "Looking for your PC."', async () => {
  const r = await returned();
  assert.equal(waitNow(r), 'wait', 'the sheet does not close without a word');
  assert.equal(awayLineOf(r.answerer.state('a')), 'Looking for your PC.');
});

test('the first list after the return holds the ended ask: its result decides ("Allowed. OpenCode goes on.")', async () => {
  const r = await returned();
  latest().serverSend(serverFrame({ event: { chatAsks: askList([endedAsk('a', 'ASK_ALLOWED')]) } }));
  await flush();
  const s = r.store.getState();
  assert.equal(waitNow(r), 'decide');
  r.answerer.reconcile(s.chatAsks, { readyNow: true, listAt: s.chatAsksAt });
  assert.equal(answerKeyOf({ ending: endedOutcomes(s.chatAsks).get('a'), state: r.answerer.state('a'), waiting: false, listFresh: true, sentKind: 'allowed' }), 'allowed');
});

test('the first list after the return still holds the ask: the buttons work again, and the ask may be answered', async () => {
  const r = await returned();
  latest().serverSend(serverFrame({ event: { chatAsks: askList([ask('a')]) } }));
  await flush();
  const s = r.store.getState();
  assert.equal(waitNow(r), 'decide');
  r.answerer.reconcile(s.chatAsks, { readyNow: true, listAt: s.chatAsksAt });
  assert.equal(r.answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' }), true);
});

test('the first list after the return has no such ask: "Too late" for it', async () => {
  const r = await returned();
  latest().serverSend(serverFrame({ event: { chatAsks: askList([]) } }));
  await flush();
  const s = r.store.getState();
  assert.equal(waitNow(r), 'decide');
  r.answerer.reconcile(s.chatAsks, { readyNow: true, listAt: s.chatAsksAt });
  assert.equal(answerKeyOf({ state: r.answerer.state('a'), waiting: pendingAsks(s.chatAsks).some((a) => a.id === 'a'), listFresh: s.chatAsksAt > r.answerer.lostAt('a') }), 'late');
});

test('no list within 5 s after the return: the sheet closes', async () => {
  const r = await returned();
  assert.equal(answerWaitOf({ phase: 'lost', lostAt: r.answerer.lostAt('a'), readySince: r.readySince, ready: true, list: null, listAt: 0, nowAt: r.readySince + RETURN_WAIT_MS }), 'close');
  assert.equal(answerWaitOf({ phase: 'lost', lostAt: r.answerer.lostAt('a'), readySince: r.readySince, ready: true, list: null, listAt: 0, nowAt: r.readySince + RETURN_WAIT_MS - 1 }), 'wait');
});

test('an ask nobody answered is not kept: the sheet closes as before', () => {
  assert.equal(answerWaitOf({ phase: undefined, lostAt: null, readySince: 0, ready: true, list: null, listAt: 0, nowAt: 1 }), 'none');
});
