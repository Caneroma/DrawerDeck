import { test } from "node:test";
import assert from "node:assert/strict";

import {
  HANDOFF_SETTLE_MS,
  appHandoffFromFragment,
  shouldAttemptHandoff,
} from "../public/js/core/pair-handoff.js";
import { buildPairing } from "../public/js/ui/pairing.js";
import { copy } from "../public/js/ui/copy.js";
import { createStore } from "../public/js/core/store.js";
import { memoryStorage } from "../public/js/core/persist.js";
import { FakeSocket, fakeClock, fakeKeys } from "./core/fakes.js";

const TOKEN = "ab".repeat(32);
const FP = "cd".repeat(32);
const FRAGMENT =
  `#pair=${TOKEN}&fp=${FP}&host=host-1&name=Studio%20PC&addr=192.168.1.20%3A47653&addr=198.51.100.7%3A47653`;
const DECK_LINK =
  `deck://pair?v=1&host=host-1&name=Studio%20PC&addr=192.168.1.20%3A47653&addr=198.51.100.7%3A47653&fp=${FP}&token=${TOKEN}`;

const ANDROID_UA =
  "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
const IPHONE_UA =
  "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const IPAD_UA =
  "Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1";
const DESKTOP_CHROME_UA =
  "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

test("a full fragment builds the exact app link and settle time", () => {
  assert.deepEqual(appHandoffFromFragment(FRAGMENT), {
    deckLink: DECK_LINK,
    settleMs: HANDOFF_SETTLE_MS,
  });
  assert.equal(HANDOFF_SETTLE_MS, 1500);
});

test("unknown extra fragment keys are ignored", () => {
  assert.deepEqual(appHandoffFromFragment(`${FRAGMENT}&extra=1&v=1&foo=bar`), {
    deckLink: DECK_LINK,
    settleMs: HANDOFF_SETTLE_MS,
  });
});

test("a fragment without the app fields makes no handoff", () => {
  assert.equal(appHandoffFromFragment(`#pair=${TOKEN}`), null);
});

test("short or non-hex fingerprints and missing fields make no handoff", () => {
  assert.equal(appHandoffFromFragment(`${FRAGMENT.replace(FP, "ab")}`), null);
  assert.equal(appHandoffFromFragment(`${FRAGMENT.replace(FP, "zz".repeat(32))}`), null);
  assert.equal(
    appHandoffFromFragment(`${FRAGMENT.replace("name=Studio%20PC", "name=")}`),
    null,
  );
  assert.equal(
    appHandoffFromFragment(`${FRAGMENT.replace("host=host-1", "host=")}`),
    null,
  );
  assert.equal(
    appHandoffFromFragment(
      FRAGMENT.replace("&addr=192.168.1.20%3A47653&addr=198.51.100.7%3A47653", ""),
    ),
    null,
  );
  assert.equal(
    appHandoffFromFragment(`${FRAGMENT.replace("addr=192.168.1.20%3A47653", "addr=")}`),
    null,
  );
});

test("a PC name with spaces, an ampersand and an apostrophe survives the app link", () => {
  const pcmName = "Rijhan's PC & Co";
  const fragment = FRAGMENT.replace("name=Studio%20PC", "name=Rijhan%27s%20PC%20%26%20Co");
  const handoff = appHandoffFromFragment(fragment);
  assert.ok(handoff);
  assert.match(handoff.deckLink, /name=Rijhan%27s%20PC%20%26%20Co/);
  const url = new URL(handoff.deckLink);
  assert.equal(url.searchParams.get("name"), pcmName);
  assert.equal(url.searchParams.get("host"), "host-1");
  assert.deepEqual(url.searchParams.getAll("addr"), [
    "192.168.1.20:47653",
    "198.51.100.7:47653",
  ]);
  assert.equal(url.searchParams.get("fp"), FP);
  assert.equal(url.searchParams.get("token"), TOKEN);
});

test("the handoff runs only on Android", () => {
  assert.equal(shouldAttemptHandoff(ANDROID_UA), true);
  assert.equal(shouldAttemptHandoff(IPHONE_UA), false);
  assert.equal(shouldAttemptHandoff(IPAD_UA), false);
  assert.equal(shouldAttemptHandoff(DESKTOP_CHROME_UA), false);
});

function classList(node) {
  return String(node.className || "").split(/\s+/).filter(Boolean);
}

function fakeNode(tag) {
  const listeners = new Map();
  const node = {
    tagName: String(tag).toUpperCase(),
    className: "",
    children: [],
    attributes: {},
    style: { setProperty() {} },
    hidden: false,
    disabled: false,
    textContent: "",
    value: "",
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
      if (name === "hidden") node.hidden = true;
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
    dispatch(type, event = {}) {
      for (const handler of listeners.get(type) ?? []) handler(event);
    },
    listenerCount(type) {
      return listeners.get(type)?.size ?? 0;
    },
  };
  return node;
}

function fakeDocument() {
  const listeners = new Map();
  const doc = {
    visibilityState: "visible",
    hidden: false,
    createElement: (tag) => fakeNode(tag),
    createElementNS: (_namespace, tag) => fakeNode(tag),
    createTextNode: (text) => ({ nodeType: 3, textContent: String(text), children: [] }),
    addEventListener(type, handler) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(handler);
    },
    removeEventListener(type, handler) {
      listeners.get(type)?.delete(handler);
    },
    fire(type, event = {}) {
      for (const handler of [...(listeners.get(type) ?? [])]) handler(event);
    },
    listenerCount(type) {
      return listeners.get(type)?.size ?? 0;
    },
  };
  return doc;
}

function walk(node, out = []) {
  if (!node || typeof node !== "object") return out;
  out.push(node);
  for (const child of node.children ?? []) walk(child, out);
  return out;
}

function findClass(node, className) {
  return walk(node).find((item) => classList(item).includes(className)) ?? null;
}

function fakeViewStore({ pairHandoff = null } = {}) {
  let state = { connection: "idle", error: null, pairHandoff };
  const listeners = new Set();
  const pairCalls = [];
  return {
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    pairFromLink(input) {
      pairCalls.push(input);
      state = { ...state, connection: "connecting", pairHandoff: null };
      for (const listener of [...listeners]) listener(state);
      return Promise.resolve({ ok: true, message: null });
    },
    notify(patch = {}) {
      state = { ...state, ...patch };
      for (const listener of [...listeners]) listener(state);
    },
    pairCalls: () => pairCalls,
  };
}

function withFakeDocument(t, doc) {
  const previous = globalThis.document;
  globalThis.document = doc;
  t.after(() => {
    if (previous === undefined) delete globalThis.document;
    else globalThis.document = previous;
  });
}

test("handoff stays visible, then browser pairing continues after the settle window", async (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const clock = fakeClock();
  const navigateCalls = [];
  const store = fakeViewStore({ pairHandoff: { deckLink: DECK_LINK, settleMs: HANDOFF_SETTLE_MS } });
  const view = buildPairing({
    store,
    doc,
    timers: clock,
    navigate: (link) => navigateCalls.push(link),
  });

  assert.deepEqual(navigateCalls, [DECK_LINK]);
  const note = findClass(view.node, "pair-handoff-note");
  const fallback = findClass(view.node, "pair-open-app");
  assert.ok(note, "the handoff note is rendered");
  assert.ok(fallback, "the Open the app fallback is rendered");
  assert.equal(note.hidden, false);
  assert.equal(note.textContent, copy.pair.handoffOpening);
  assert.equal(fallback.hidden, false);
  assert.equal(fallback.textContent, copy.pair.openApp);
  assert.equal(fallback.getAttribute("href"), DECK_LINK);
  assert.equal(clock.pendingCount(), 1);
  assert.deepEqual(store.pairCalls(), []);

  clock.advance(HANDOFF_SETTLE_MS - 1);
  assert.deepEqual(store.pairCalls(), []);

  clock.advance(1);
  await Promise.resolve();
  assert.deepEqual(store.pairCalls(), [DECK_LINK]);
  assert.equal(fallback.hidden, true);
  assert.equal(note.hidden, true);
  assert.equal(doc.listenerCount("visibilitychange"), 0);
});

test("manual browser pairing cancels the pending handoff timer", (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const clock = fakeClock();
  const store = fakeViewStore({ pairHandoff: { deckLink: DECK_LINK, settleMs: HANDOFF_SETTLE_MS } });
  const view = buildPairing({
    store,
    doc,
    timers: clock,
    navigate: () => {},
  });

  assert.equal(clock.pendingCount(), 1);
  store.notify({ pairHandoff: null });

  const note = findClass(view.node, "pair-handoff-note");
  const fallback = findClass(view.node, "pair-open-app");
  assert.equal(note.hidden, true);
  assert.equal(fallback.hidden, true);
  assert.equal(clock.pendingCount(), 0);
  assert.equal(doc.listenerCount("visibilitychange"), 0);

  clock.advance(HANDOFF_SETTLE_MS * 2);
  assert.deepEqual(store.pairCalls(), [], "the handoff timer does not pair after a manual start");
});

test("manual browser pairing after stand-down hides the stand-down note", (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const clock = fakeClock();
  const store = fakeViewStore({ pairHandoff: { deckLink: DECK_LINK, settleMs: HANDOFF_SETTLE_MS } });
  const view = buildPairing({
    store,
    doc,
    timers: clock,
    navigate: () => {},
  });

  const note = findClass(view.node, "pair-handoff-note");
  assert.ok(note);
  doc.visibilityState = "hidden";
  doc.hidden = true;
  doc.fire("visibilitychange");
  assert.equal(note.hidden, false);
  assert.equal(note.textContent, copy.pair.handoffStandDown);

  doc.visibilityState = "visible";
  doc.hidden = false;
  store.notify({ pairHandoff: null });
  assert.equal(note.hidden, true);
  assert.equal(note.textContent, "");
  assert.equal(clock.pendingCount(), 0);
  assert.equal(doc.listenerCount("visibilitychange"), 0);
});

test("a hidden page stands down inside the settle window and leaves the token for the app", (t) => {
  const doc = fakeDocument();
  withFakeDocument(t, doc);
  const clock = fakeClock();
  const navigateCalls = [];
  const store = fakeViewStore({ pairHandoff: { deckLink: DECK_LINK, settleMs: HANDOFF_SETTLE_MS } });
  const view = buildPairing({
    store,
    doc,
    timers: clock,
    navigate: (link) => navigateCalls.push(link),
  });

  const note = findClass(view.node, "pair-handoff-note");
  const fallback = findClass(view.node, "pair-open-app");
  assert.ok(note && fallback);
  assert.deepEqual(navigateCalls, [DECK_LINK]);

  clock.advance(500);
  doc.visibilityState = "hidden";
  doc.hidden = true;
  doc.fire("visibilitychange");

  assert.equal(note.hidden, false);
  assert.equal(note.textContent, copy.pair.handoffStandDown);
  assert.equal(fallback.hidden, true);
  assert.equal(clock.pendingCount(), 0);
  assert.equal(doc.listenerCount("visibilitychange"), 0);

  clock.advance(HANDOFF_SETTLE_MS * 2);
  assert.deepEqual(store.pairCalls(), []);
  assert.deepEqual(navigateCalls, [DECK_LINK], "the app link is navigated to once");
});

function storeHarness({ hash, userAgent }) {
  FakeSocket.reset();
  const replaceCalls = [];
  const store = createStore({
    storage: memoryStorage(),
    keys: fakeKeys(),
    clock: fakeClock(),
    location: { hash, pathname: "/app", search: "" },
    history: {
      state: null,
      replaceState: (...args) => replaceCalls.push(args),
    },
    eventTarget: { addEventListener() {} },
    socketFactory: (url) => new FakeSocket(url),
    url: () => "wss://pc.test:47653/",
    deviceName: () => "Browser on test",
    userAgent,
    random: () => 1,
  });
  return { store, replaceCalls };
}

test("store init defers browser pairing on Android when the fragment has the app fields", () => {
  const h = storeHarness({ hash: FRAGMENT, userAgent: ANDROID_UA });
  h.store.init();
  assert.deepEqual(h.replaceCalls[0].slice(1), ["", "/app"]);
  assert.deepEqual(h.store.getState().pairHandoff, {
    deckLink: DECK_LINK,
    settleMs: HANDOFF_SETTLE_MS,
  });
  assert.equal(FakeSocket.instances.length, 0, "no browser pairing request is sent yet");
});

test("store init pairs in the browser immediately on iPhone and desktop", () => {
  for (const userAgent of [IPHONE_UA, IPAD_UA, DESKTOP_CHROME_UA]) {
    const h = storeHarness({ hash: FRAGMENT, userAgent });
    h.store.init();
    assert.equal(h.store.getState().pairHandoff, null, userAgent);
    assert.equal(FakeSocket.instances.length, 1, userAgent);
  }
});

test("a token-only fragment makes no handoff attempt even on Android", () => {
  const h = storeHarness({ hash: `#pair=${TOKEN}`, userAgent: ANDROID_UA });
  h.store.init();
  assert.equal(h.store.getState().pairHandoff, null);
  assert.equal(FakeSocket.instances.length, 1);
});
