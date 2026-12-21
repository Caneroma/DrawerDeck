import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildPairing } from '../../public/js/ui/pairing.js';
import { copy } from '../../public/js/ui/copy.js';
import { memoryStorage } from '../../public/js/core/persist.js';

function classList(node) {
  return String(node.className || '').split(/\s+/).filter(Boolean);
}

function fakeNode(tag) {
  const listeners = new Map();
  const node = {
    tagName: String(tag).toUpperCase(),
    className: '',
    children: [],
    attributes: {},
    style: { setProperty() {} },
    hidden: false,
    disabled: false,
    textContent: '',
    value: '',
    classList: {
      add() {},
      remove() {},
      toggle() {},
      contains(name) {
        return classList(node).includes(name);
      },
    },
    setAttribute(name, value) {
      node.attributes[name] = String(value);
      if (name === 'hidden') node.hidden = true;
    },
    getAttribute(name) {
      return node.attributes[name] ?? null;
    },
    appendChild(child) {
      node.children.push(child);
      return child;
    },
    replaceChildren(...children) {
      node.children = [...children];
    },
    addEventListener(type, handler) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(handler);
    },
    removeEventListener(type, handler) {
      listeners.get(type)?.delete(handler);
    },
  };
  return node;
}

function fakeDocument() {
  return {
    fullscreenEnabled: false,
    createElement: (tag) => fakeNode(tag),
    createElementNS: (_namespace, tag) => fakeNode(tag),
    createTextNode: (text) => ({ nodeType: 3, textContent: String(text), children: [] }),
    addEventListener() {},
    removeEventListener() {},
  };
}

function walk(node, out = []) {
  if (!node || typeof node !== 'object') return out;
  out.push(node);
  for (const child of node.children ?? []) walk(child, out);
  return out;
}

function findClass(node, className) {
  return walk(node).find((item) => classList(item).includes(className)) ?? null;
}

function textOf(node) {
  if (!node) return '';
  return walk(node).map((item) => item.textContent || '').join(' ');
}

function fakeStore() {
  const state = { connection: 'idle', error: null, pairHandoff: null };
  return {
    getState: () => state,
    subscribe: () => () => {},
  };
}

function buildWith({ doc = fakeDocument(), win = { navigator: {} }, storage = memoryStorage() } = {}) {
  return buildPairing({ store: fakeStore(), doc, win, timers: globalThis, navigate: () => {}, storage });
}

function withFakeDocument(t, doc) {
  const previous = globalThis.document;
  globalThis.document = doc;
  t.after(() => {
    if (previous === undefined) delete globalThis.document;
    else globalThis.document = previous;
  });
}

test('the pairing landing shows the Home Screen hint where full screen is missing in a browser tab', (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const view = buildWith({ doc, win: { navigator: { standalone: false } } });
  const hint = findClass(view.node, 'pair-home-hint');
  assert.ok(hint, 'the hint is rendered on the pairing landing');
  const text = textOf(hint);
  assert.ok(text.includes(copy.settings.fullScreenHomeHint));
  assert.ok(text.includes(copy.settings.fullScreenHomeBody));
});

test('the pairing landing hides the Home Screen hint in standalone mode', (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  for (const win of [
    { navigator: { standalone: true } },
    { navigator: {}, matchMedia: () => ({ matches: true }) },
  ]) {
    const view = buildWith({ doc, win });
    assert.equal(findClass(view.node, 'pair-home-hint'), null);
  }
});

test('the certificate note shows once per browser and never again', (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const storage = memoryStorage();
  const win = { navigator: { standalone: false } };
  const first = buildWith({ doc, win, storage });
  const note = findClass(first.node, 'pair-certificate-note');
  assert.ok(note, 'the note is shown the first time');
  assert.equal(note.textContent, copy.pair.certificateNote);
  assert.equal(copy.pair.certificateNote,
    'Your browser warned you because this PC issues its own certificate. That is normal here.');
  const second = buildWith({ doc, win, storage });
  assert.equal(findClass(second.node, 'pair-certificate-note'), null, 'the note is not shown again');
});

test('the pairing landing hides the Home Screen hint when full screen is supported', (t) => {
  const doc = { ...fakeDocument(), fullscreenEnabled: true };
  withFakeDocument(t, doc);
  const view = buildWith({ doc, win: { navigator: { standalone: false } } });
  assert.equal(findClass(view.node, 'pair-home-hint'), null);
});
