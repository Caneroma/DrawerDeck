import { test } from "node:test";
import assert from "node:assert/strict";

import { createStore } from "../../public/js/core/store.js";
import { decode } from "../../public/js/core/proto.js";
import { DEFAULT_LAYOUT } from "../../public/js/core/layout.js";
import { memoryStorage, stableDeviceSuffix, writeIdentity, writeLayout } from "../../public/js/core/persist.js";
import { browserDeviceName } from "../../public/js/core/messages.js";
import { FakeSocket, fakeClock, fakeKeys, serverFrame, serverHello } from "./fakes.js";

const TOKEN = "ef".repeat(32);
const flush = () => new Promise((resolve) => setImmediate(resolve));
const SCOPES = [
  "SCOPE_USAGE_READ",
  "SCOPE_SYSTEM_READ",
  "SCOPE_MACROS_READ",
  "SCOPE_MACROS_RUN",
  "SCOPE_INPUT_CONTROL",
];

function harness({ hash = "", identity = null, layout = null, keys = fakeKeys() } = {}) {
  FakeSocket.reset();
  const clock = fakeClock();
  const storage = memoryStorage();
  if (identity) {
    writeIdentity(storage, identity);
    if (layout) writeLayout(storage, identity.hostId, layout);
  }
  const order = [];
  const replaceCalls = [];
  const target = {
    handlers: {},
    addEventListener(type, handler) {
      this.handlers[type] = handler;
    },
  };
  const store = createStore({
    storage,
    keys,
    clock,
    location: { hash, pathname: "/app", search: "" },
    history: {
      state: null,
      replaceState: (...args) => {
        order.push("replaceState");
        replaceCalls.push(args);
      },
    },
    eventTarget: target,
    socketFactory: (url) => {
      order.push("socket");
      return new FakeSocket(url);
    },
    url: () => "wss://pc.test:47653/",
    deviceName: () => "Browser on iPhone",
    random: () => 1,
  });
  return {
    store,
    storage,
    clock,
    keys,
    order,
    replaceCalls,
    target,
    socket: () => FakeSocket.instances.at(-1),
  };
}

function requestsOf(socket) {
  return socket.sent
    .map((bytes) => decode("Envelope", bytes))
    .filter((env) => env.request)
    .map((env) => env.request);
}

function lastRequest(socket, key) {
  return requestsOf(socket).filter((request) => request[key] !== undefined).at(-1);
}

/** Pairs through a browser link and returns the authenticated socket. */
async function pairThroughLink(h) {
  const outcome = h.store.pairFromLink(`https://pc.test:47653/#pair=${TOKEN}`);
  const first = h.socket();
  first.serverOpen();
  first.serverSend(serverHello());
  await flush();
  first.serverSend(serverFrame({ pairDecision: { accepted: true, deviceId: "dev-1", grantedScopes: SCOPES } }));
  const second = h.socket();
  second.serverOpen();
  second.serverSend(serverHello());
  await flush();
  second.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: "", serverTimeMs: 1 } }));
  return { outcome: await outcome, socket: second };
}

/** Starts a store that already has a stored identity and is ready. */
async function readyStore(options = {}) {
  const identity = { deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" };
  const h = harness({ identity, ...options });
  h.store.init();
  const socket = h.socket();
  socket.serverOpen();
  socket.serverSend(serverHello());
  await flush();
  socket.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: "", serverTimeMs: 1 } }));
  return { ...h, socket };
}

test("without a stored identity the store is idle and opens nothing", () => {
  const h = harness();
  h.store.init();
  assert.equal(FakeSocket.instances.length, 0);
  assert.equal(h.store.getState().connection, "idle");
});

test("a pairing token in the hash is removed from the address bar before any socket opens", () => {
  const h = harness({ hash: `#pair=${TOKEN}` });
  h.store.init();
  assert.deepEqual(h.order.slice(0, 2), ["replaceState", "socket"]);
  assert.deepEqual(h.replaceCalls[0].slice(1), ["", "/app"]);
  assert.equal(h.store.getState().connection, "connecting");
});

test("pairing through the link stores only the identity and becomes ready", async () => {
  const h = harness({ hash: `#pair=${TOKEN}` });
  h.store.init();
  const first = h.socket();
  first.serverOpen();
  first.serverSend(serverHello());
  await flush();
  first.serverSend(serverFrame({ pairDecision: { accepted: true, deviceId: "dev-1", grantedScopes: SCOPES } }));
  const second = h.socket();
  second.serverOpen();
  second.serverSend(serverHello());
  await flush();
  second.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: "", serverTimeMs: 1 } }));
  await flush();

  const state = h.store.getState();
  assert.equal(state.connection, "ready");
  assert.equal(state.hostName, "Studio PC");
  assert.equal(state.hostId, "host-1");
  assert.equal(state.deviceId, "dev-1");
  assert.deepEqual(state.scopes, SCOPES);
  const saved = h.storage.getItem("open-deck.identity");
  assert.deepEqual(JSON.parse(saved), { deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" });
  assert.equal(saved.includes("privateKey"), false);
});

test("pairFromLink resolves once the PC has approved and the device is ready", async () => {
  const h = harness();
  const { outcome } = await pairThroughLink(h);
  assert.deepEqual(outcome, { ok: true, message: null });
});

test("a denied pairing resolves with the PC's message and keeps nothing", async () => {
  const h = harness();
  const outcome = h.store.pairFromLink(TOKEN);
  const first = h.socket();
  first.serverOpen();
  first.serverSend(serverHello());
  await flush();
  first.serverSend(serverFrame({ pairDecision: { accepted: false, reason: "Denied on host" } }));
  assert.deepEqual(await outcome, { ok: false, message: "The PC did not approve this browser." });
  assert.equal(h.storage.getItem("open-deck.identity"), null);
  assert.equal(h.store.getState().connection, "failed");
});

test("a text that is not a pairing link fails at once", async () => {
  const h = harness();
  const result = await h.store.pairFromLink("hello there");
  assert.equal(result.ok, false);
  assert.equal(FakeSocket.instances.length, 0);
  assert.equal(h.store.getState().connection, "failed");
  assert.match(h.store.getState().error, /pairing link/);
});

test("a stored identity connects on start and authenticates", async () => {
  const h = await readyStore();
  assert.equal(h.store.getState().connection, "ready");
  assert.equal(h.store.getState().hostName, "Studio PC");
  assert.deepEqual(await h.store.connect(), { ok: true, message: null });
});

test("watch sends one Watch for the first watcher and one Unwatch for the last", async () => {
  const h = await readyStore();
  await h.store.watch("usage");
  await h.store.watch("usage");
  const watches = requestsOf(h.socket).filter((request) => request.watch?.stream === "STREAM_USAGE");
  assert.equal(watches.length, 1);

  h.socket.serverSend(serverFrame({ event: { usage: { fetchedAtMs: 7, providers: [] } } }));
  assert.equal(h.store.getState().usage.fetchedAtMs, 7);

  await h.store.unwatch("usage");
  assert.equal(h.store.getState().usage.fetchedAtMs, 7, "one watcher still wants usage");
  assert.equal(lastRequest(h.socket, "unwatch"), undefined);

  await h.store.unwatch("usage");
  assert.equal(lastRequest(h.socket, "unwatch").unwatch.stream, "STREAM_USAGE");
  assert.equal(h.store.getState().usage, null);
});

test("a stream is watched again after a reconnect", async () => {
  const h = await readyStore();
  await h.store.watch("system");
  h.socket.serverClose(1006);
  assert.equal(h.store.getState().connection, "reconnecting");
  h.clock.advance(1000);
  const again = FakeSocket.instances.at(-1);
  again.serverOpen();
  again.serverSend(serverHello());
  await flush();
  again.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: "", serverTimeMs: 1 } }));
  await flush();
  const streams = requestsOf(again).filter((r) => r.watch).map((r) => r.watch.stream);
  assert.deepEqual(streams, ["STREAM_SYSTEM", "STREAM_CONFIG"]);
});

test("the layout falls back to the six default pages when the PC sends none within 3 seconds", async () => {
  const h = await readyStore();
  assert.equal(h.store.getState().layout, null);
  assert.equal(lastRequest(h.socket, "watch").watch.stream, "STREAM_CONFIG");
  h.clock.advance(2999);
  assert.equal(h.store.getState().layout, null);
  h.clock.advance(1);
  assert.deepEqual(h.store.getState().layout, DEFAULT_LAYOUT);
});

test("a HostConfig from the PC sets the layout and is kept for the next launch", async () => {
  const h = await readyStore();
  h.socket.serverSend(
    serverFrame({
      event: {
        hostConfig: {
          revision: 2,
          pages: [
            { id: "media", enabled: true },
            { id: "usage", enabled: true },
            { id: "keyboard", enabled: false },
          ],
        },
      },
    }),
  );
  const layout = h.store.getState().layout;
  assert.deepEqual(layout.map((page) => page.id).slice(0, 2), ["media", "usage"]);
  assert.equal(layout.find((page) => page.id === "keyboard").enabled, false);
  h.clock.advance(5000);
  assert.equal(h.store.getState().layout, layout, "a live layout is not replaced by the fallback");
  assert.equal(JSON.parse(h.storage.getItem("open-deck.layout.host-1")).length, 6);
});

test("an older HostConfig revision does not replace a newer one", async () => {
  const h = await readyStore();
  const config = (revision, id) =>
    serverFrame({ event: { hostConfig: { revision, pages: [{ id, enabled: true }] } } });
  h.socket.serverSend(config(5, "media"));
  h.socket.serverSend(config(4, "keyboard"));
  assert.equal(h.store.getState().layout[0].id, "media");
});

test("a PC without the layout stream gets the default pages at once", async () => {
  const h = await readyStore();
  h.socket.serverSend(serverFrame({ response: { id: lastRequest(h.socket, "watch").id, ok: false, error: { code: "INVALID_ARGUMENT", message: "Invalid stream", retryable: false } } }));
  await flush();
  assert.deepEqual(h.store.getState().layout, DEFAULT_LAYOUT);
});

test("a cached layout shows at launch, then the default after 3 seconds without a live one", async () => {
  const cached = [{ id: "keyboard", enabled: true }];
  const identity = { deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" };
  const h = harness({ identity, layout: cached });
  h.store.init();
  assert.deepEqual(h.store.getState().layout, cached);
  const socket = h.socket();
  socket.serverOpen();
  socket.serverSend(serverHello());
  await flush();
  socket.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: SCOPES, reason: "", serverTimeMs: 1 } }));
  h.clock.advance(3000);
  assert.deepEqual(h.store.getState().layout, DEFAULT_LAYOUT);
});

test("runMacro reports the run id, or the PC's message when it cannot run", async () => {
  const h = await readyStore();
  const running = h.store.runMacro("open-docs", true);
  const request = lastRequest(h.socket, "runMacro");
  assert.equal(request.runMacro.macroId, "open-docs");
  assert.equal(request.runMacro.confirmAcknowledged, true);
  h.socket.serverSend(serverFrame({ response: { id: request.id, ok: true, runAck: { runId: "run-9" } } }));
  assert.deepEqual(await running, { ok: true, message: null, runId: "run-9" });

  const busy = h.store.runMacro("open-docs");
  const again = lastRequest(h.socket, "runMacro");
  h.socket.serverSend(
    serverFrame({ response: { id: again.id, ok: false, error: { code: "BUSY", message: "Macro is busy", retryable: true } } }),
  );
  assert.deepEqual(await busy, { ok: false, message: "Macro is busy", runId: null });
});

test("media controls address the active player and volume is clamped to 0 to 1", async () => {
  const h = await readyStore();
  h.socket.serverSend(
    serverFrame({ event: { media: { available: true, activePlayerId: "spotify", players: [], title: "Song" } } }),
  );
  void h.store.mediaControl({ action: "MEDIA_ACTION_PLAY" });
  assert.equal(lastRequest(h.socket, "mediaControl").mediaControl.playerId, "spotify");
  void h.store.setVolume(150);
  assert.equal(lastRequest(h.socket, "mediaControl").mediaControl.volume, 1);
  void h.store.setVolume(-5);
  assert.equal(lastRequest(h.socket, "mediaControl").mediaControl.volume, 0);
  void h.store.setMute(true);
  const mute = lastRequest(h.socket, "mediaControl").mediaControl;
  assert.equal(mute.action, "MEDIA_ACTION_SET_MUTE");
  assert.equal(mute.flag, true);
});

test("system power sends the action and reports a refusal message", async () => {
  const h = await readyStore();
  const sent = h.store.systemPower("POWER_ACTION_SUSPEND");
  const request = lastRequest(h.socket, "systemPower");
  assert.equal(request.systemPower.action, "POWER_ACTION_SUSPEND");
  h.socket.serverSend(
    serverFrame({ response: { id: request.id, ok: false, error: { code: "PERMISSION_DENIED", message: "", retryable: false } } }),
  );
  const result = await sent;
  assert.equal(result.ok, false);
  assert.equal(typeof result.message, "string");
});

test("media artwork is fetched once and then served from the cache", async () => {
  const h = await readyStore();
  const first = h.store.getMediaArtwork("0123456789abcdef");
  const request = lastRequest(h.socket, "getMediaArtwork");
  const second = h.store.getMediaArtwork("0123456789abcdef");
  h.socket.serverSend(
    serverFrame({
      response: {
        id: request.id,
        ok: true,
        mediaArtwork: { artworkId: "0123456789abcdef", mimeType: "image/png", data: new Uint8Array([137, 80, 78, 71]) },
      },
    }),
  );
  const value = await first;
  assert.equal(value.mime, "image/png");
  assert.deepEqual(value.data, new Uint8Array([137, 80, 78, 71]));
  assert.equal(await second, value);
  assert.equal(await h.store.getMediaArtwork("0123456789abcdef"), value);
  assert.equal(requestsOf(h.socket).filter((r) => r.getMediaArtwork).length, 1);
});

test("macro icons are requested per icon hash, cached, and answered by the PC", async () => {
  const h = await readyStore();
  const first = h.store.getMacroIcon("open-docs", "0123456789abcdef");
  const request = lastRequest(h.socket, "getMacroIcon");
  assert.equal(request.getMacroIcon.macroId, "open-docs");
  h.socket.serverSend(
    serverFrame({
      response: {
        id: request.id,
        ok: true,
        macroIcon: { mimeType: "image/png", data: new Uint8Array([137, 80, 78, 71]) },
      },
    }),
  );
  const value = await first;
  assert.equal(value.mime, "image/png");
  assert.deepEqual(value.data, new Uint8Array([137, 80, 78, 71]));
  assert.equal(await h.store.getMacroIcon("open-docs", "0123456789abcdef"), value);
  assert.equal(requestsOf(h.socket).filter((r) => r.getMacroIcon).length, 1);
});

test("a changed icon hash asks the PC again instead of returning the old icon", async () => {
  const h = await readyStore();
  const first = h.store.getMacroIcon("open-docs", "0123456789abcdef");
  const one = lastRequest(h.socket, "getMacroIcon");
  h.socket.serverSend(serverFrame({ response: { id: one.id, ok: true, macroIcon: { mimeType: "image/png", data: new Uint8Array([1]) } } }));
  await first;
  const second = h.store.getMacroIcon("open-docs", "fedcba9876543210");
  const two = lastRequest(h.socket, "getMacroIcon");
  assert.notEqual(two.id, one.id);
  h.socket.serverSend(serverFrame({ response: { id: two.id, ok: true, macroIcon: { mimeType: "image/png", data: new Uint8Array([2]) } } }));
  assert.deepEqual((await second).data, new Uint8Array([2]));
});

test("a macro with no icon hash is not requested", async () => {
  const h = await readyStore();
  assert.equal(await h.store.getMacroIcon("open-docs", ""), null);
  assert.equal(await h.store.getMacroIcon("open-docs"), null);
  assert.equal(requestsOf(h.socket).filter((r) => r.getMacroIcon).length, 0);
});

test("an error or empty icon answer gives null and is not cached", async () => {
  const h = await readyStore();
  const failed = h.store.getMacroIcon("open-docs", "0123456789abcdef");
  const one = lastRequest(h.socket, "getMacroIcon");
  h.socket.serverSend(
    serverFrame({
      response: { id: one.id, ok: false, error: { code: "NOT_FOUND", message: "Icon not found.", retryable: false } },
    }),
  );
  assert.equal(await failed, null);
  const empty = h.store.getMacroIcon("open-docs", "0123456789abcdef");
  const two = lastRequest(h.socket, "getMacroIcon");
  assert.notEqual(two.id, one.id);
  h.socket.serverSend(serverFrame({ response: { id: two.id, ok: true, macroIcon: { mimeType: "image/png", data: new Uint8Array() } } }));
  assert.equal(await empty, null);
  assert.equal(requestsOf(h.socket).filter((r) => r.getMacroIcon).length, 2);
});

test("refreshUsage locks each provider for a minute, or for the wait the PC names", async () => {
  const h = await readyStore();
  const pending = h.store.refreshUsage(["claude"]);
  const request = lastRequest(h.socket, "refreshUsage");
  assert.equal(request.refreshUsage.providerId, "claude");
  assert.equal(h.store.getState().usageRefreshLocks.claude, h.clock.now() + 60000);
  h.socket.serverSend(
    serverFrame({
      response: {
        id: request.id,
        ok: false,
        error: { code: "RATE_LIMITED", message: "Refresh rate limited; try again in 42s.", retryable: true },
      },
    }),
  );
  assert.deepEqual(await pending, { ok: false, message: "Refresh rate limited; try again in 42s." });
  assert.equal(h.store.getState().usageRefreshLocks.claude, h.clock.now() + 42000);
});

test("refreshUsage with no ids refreshes everything through the empty provider id", async () => {
  const h = await readyStore();
  const pending = h.store.refreshUsage();
  const request = lastRequest(h.socket, "refreshUsage");
  assert.equal(request.refreshUsage.providerId, "");
  h.socket.serverSend(serverFrame({ response: { id: request.id, ok: true, ack: {} } }));
  assert.deepEqual(await pending, { ok: true, message: null });
  assert.equal(h.store.getState().usageRefreshLocks[""] > 0, true);
});

test("input is sent only while ready", async () => {
  const offline = harness();
  assert.equal(offline.store.sendInput({ keyChord: { modifiers: [], key: "a" } }), false);
  const h = await readyStore();
  assert.equal(h.store.sendInput({ keyChord: { modifiers: ["MODIFIER_CTRL"], key: "c" } }), true);
});

test("forget removes the identity, the layout and the key, and resets the state", async () => {
  let forgotten = 0;
  const keys = fakeKeys();
  keys.forget = async () => {
    forgotten += 1;
  };
  const h = await readyStore({ keys, layout: [{ id: "usage", enabled: true }] });
  await h.store.forget();
  assert.equal(forgotten, 1);
  assert.equal(h.storage.getItem("open-deck.identity"), null);
  assert.equal(h.storage.getItem("open-deck.layout.host-1"), null);
  assert.equal(h.socket.closedWith, 1000);
  const state = h.store.getState();
  assert.equal(state.connection, "idle");
  assert.equal(state.hostId, null);
  assert.equal(state.layout, null);
  assert.deepEqual(await h.store.connect(), { ok: false, message: "This browser is not paired with a PC yet." });
});

test("a PC that no longer knows this device clears the identity and asks for a new pairing", async () => {
  const identity = { deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" };
  const h = harness({ identity, layout: [{ id: "usage", enabled: true }] });
  h.store.init();
  h.socket().serverOpen();
  h.socket().serverSend(serverHello());
  await flush();
  h.socket().serverSend(serverFrame({ authResult: { ok: false, grantedScopes: [], reason: "Authentication failed", serverTimeMs: 1 } }));
  assert.equal(h.storage.getItem("open-deck.identity"), null);
  assert.equal(h.storage.getItem("open-deck.layout.host-1"), null);
  const state = h.store.getState();
  assert.equal(state.connection, "failed");
  assert.equal(state.error, "This PC no longer knows this device. Scan its QR code again to pair.");
  assert.equal(state.deviceId, null);
  assert.equal(state.hostId, null);
  assert.equal(state.layout, null);
  h.clock.advance(60000);
  assert.equal(FakeSocket.instances.length, 1);
  assert.deepEqual(await h.store.connect(), { ok: false, message: "This browser is not paired with a PC yet." });
});

test("a network drop keeps the identity and the layout", async () => {
  const h = await readyStore({ layout: [{ id: "usage", enabled: true }] });
  h.socket.onclose({ code: 1006 });
  assert.equal(h.storage.getItem("open-deck.identity") !== null, true);
  assert.equal(h.storage.getItem("open-deck.layout.host-1") !== null, true);
  assert.equal(h.store.getState().deviceId, "dev-1");
});

test("the device name keeps one random suffix per browser for an Android browser that hides its model", async () => {
  const storage = memoryStorage();
  const ua = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/120 Mobile";
  const first = stableDeviceSuffix(storage, () => "3fa9");
  assert.equal(first, "3fa9");
  assert.equal(stableDeviceSuffix(storage, () => "ffff"), "3fa9");
  assert.equal(browserDeviceName(ua, first), "Browser on Android (3fa9)");
  assert.equal(browserDeviceName(ua, stableDeviceSuffix(storage, () => "1234")), "Browser on Android (3fa9)");
  const other = stableDeviceSuffix(memoryStorage(), () => "1234");
  assert.notEqual(other, first);
});

test("the browser coming back online retries a waiting connection at once", () => {
  const identity = { deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" };
  const h = harness({ identity });
  h.store.init();
  FakeSocket.instances[0].serverClose(1006);
  assert.equal(h.store.getState().connection, "offline");
  h.target.handlers.online();
  assert.equal(FakeSocket.instances.length, 2);
});

test("subscribers hear about a batch of changes once, and earlier states do not change", async () => {
  const h = await readyStore();
  const before = h.store.getState();
  let notified = 0;
  const stop = h.store.subscribe(() => {
    notified += 1;
  });
  h.socket.serverSend(serverFrame({ event: { usage: { fetchedAtMs: 1, providers: [] } } }));
  h.socket.serverSend(serverFrame({ event: { usage: { fetchedAtMs: 2, providers: [] } } }));
  await flush();
  assert.equal(notified, 1);
  assert.equal(before.usage, null);
  assert.equal(h.store.getState().usage.fetchedAtMs, 2);
  stop();
  h.socket.serverSend(serverFrame({ event: { usage: { fetchedAtMs: 3, providers: [] } } }));
  await flush();
  assert.equal(notified, 1);
});

test("rtt is reported after the first ping is answered", async () => {
  const h = await readyStore();
  const ping = requestsOf(h.socket).find((request) => request.ping);
  h.socket.serverSend(serverFrame({ response: { id: ping.id, ok: true, pong: { clientTimeMs: 0, serverTimeMs: 1 } } }));
  await flush();
  assert.equal(typeof h.store.getState().rttMs, "number");
});
