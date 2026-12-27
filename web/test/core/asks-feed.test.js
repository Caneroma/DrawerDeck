// The AI chats' asks are watched only while a device with the right can answer and the page is seen: hidden, covered by
// the calm clock or without the two rights, nothing is watched. Fake store and page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createAskFeed } from '../../public/js/core/asks.js';

const BOTH = ['SCOPE_CHATS_READ', 'SCOPE_CHATS_ANSWER'];

function fakes({ visibility = 'visible', scopes = BOTH } = {}) {
  const calls = [];
  const listeners = new Map();
  const subscribers = new Set();
  const doc = {
    visibilityState: visibility,
    addEventListener: (type, fn) => listeners.set(type, fn),
    removeEventListener: (type) => listeners.delete(type),
  };
  const state = { scopes };
  const store = {
    getState: () => state,
    subscribe: (fn) => { subscribers.add(fn); return () => subscribers.delete(fn); },
    watch: (stream) => calls.push(['watch', stream]),
    unwatch: (stream) => calls.push(['unwatch', stream]),
  };
  return {
    calls, doc, store,
    change(visible) { doc.visibilityState = visible; listeners.get('visibilitychange')?.(); },
    grant(next) { state.scopes = next; subscribers.forEach((fn) => fn()); },
  };
}

test('the asks are watched while the page is seen and a device has both rights, and let go when it is hidden', () => {
  const f = fakes();
  const feed = createAskFeed({ store: f.store, doc: f.doc });
  feed.start();
  assert.deepEqual(f.calls, [['watch', 'chatAsks']]);
  f.change('hidden');
  assert.deepEqual(f.calls.at(-1), ['unwatch', 'chatAsks']);
  f.change('visible');
  assert.deepEqual(f.calls.at(-1), ['watch', 'chatAsks']);
});

test('a page that starts hidden watches nothing until it is seen', () => {
  const f = fakes({ visibility: 'hidden' });
  createAskFeed({ store: f.store, doc: f.doc }).start();
  assert.deepEqual(f.calls, []);
});

test('without the answer right nothing is watched, and the right that comes later starts the watch', () => {
  const f = fakes({ scopes: ['SCOPE_CHATS_READ'] });
  createAskFeed({ store: f.store, doc: f.doc }).start();
  assert.deepEqual(f.calls, []);
  f.grant([...BOTH]);
  assert.deepEqual(f.calls, [['watch', 'chatAsks']]);
});

test('the read right alone is not enough: the answer right is needed too', () => {
  const f = fakes({ scopes: ['SCOPE_CHATS_ANSWER'] });
  createAskFeed({ store: f.store, doc: f.doc }).start();
  assert.deepEqual(f.calls, []);
});

test('a right taken away while watched lets the watch go', () => {
  const f = fakes();
  createAskFeed({ store: f.store, doc: f.doc }).start();
  f.grant(['SCOPE_CHATS_READ']);
  assert.deepEqual(f.calls.at(-1), ['unwatch', 'chatAsks']);
});

test('the calm clock covering the page lets the asks go at once, and waking watches them again', () => {
  const f = fakes();
  const feed = createAskFeed({ store: f.store, doc: f.doc });
  feed.start();
  feed.setCovered(true);
  assert.deepEqual(f.calls.at(-1), ['unwatch', 'chatAsks']);
  feed.setCovered(true);
  assert.equal(f.calls.length, 2, 'the same state is not sent twice');
  feed.setCovered(false);
  assert.deepEqual(f.calls.at(-1), ['watch', 'chatAsks']);
});

test('stop lets the stream go once and ignores later changes of the page or the rights', () => {
  const f = fakes();
  const feed = createAskFeed({ store: f.store, doc: f.doc });
  feed.start();
  feed.stop();
  f.change('hidden');
  f.change('visible');
  f.grant([]);
  assert.deepEqual(f.calls, [['watch', 'chatAsks'], ['unwatch', 'chatAsks']]);
});
