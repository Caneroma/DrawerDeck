import { test } from "node:test";
import assert from "node:assert/strict";

import { createMockStore } from "../../public/js/core/mock-store.js";
import { createStore } from "../../public/js/core/store.js";
import { DEFAULT_LAYOUT } from "../../public/js/core/layout.js";
import { initialState } from "../../public/js/core/state-shape.js";

const flush = () => new Promise((resolve) => setImmediate(resolve));
const HELPERS = ["setMockState", "sentInputs", "mediaCommands"];

test("the mock store has the same actions as the real store", () => {
  const real = Object.keys(createStore({ storage: undefined, keys: {} })).sort();
  const mock = Object.keys(createMockStore()).filter((key) => !HELPERS.includes(key)).sort();
  assert.deepEqual(mock, real);
});

test("the default mock is ready with sample data for every page", () => {
  const mock = createMockStore();
  const state = mock.getState();
  assert.equal(state.connection, "ready");
  assert.equal(state.hostName, "Studio PC");
  assert.equal(state.layout.length, 6);
  assert.ok(state.usage.providers.length >= 2);
  assert.ok(state.system.sensors.length > 0);
  assert.ok(state.macros.macros.length > 0);
  assert.ok(state.media.players.length > 0);
});

test("watching a stream fills it with sample data and unwatching clears it", async () => {
  const mock = createMockStore({ state: { usage: null } });
  await mock.watch("usage");
  await flush();
  assert.ok(mock.getState().usage);
  await mock.unwatch("usage");
  assert.equal(mock.getState().usage, null);
});

test("a stream that is still watched elsewhere stays filled", async () => {
  const mock = createMockStore({ state: { system: null } });
  await mock.watch("system");
  await mock.watch("system");
  await flush();
  await mock.unwatch("system");
  assert.ok(mock.getState().system);
});

test("a macro that needs confirmation refuses until it is confirmed, then succeeds", async () => {
  const mock = createMockStore({ runMs: 0 });
  const refused = await mock.runMacro("restart", false);
  assert.equal(refused.ok, false);
  assert.equal(refused.message, "Confirm this before it runs.");
  const accepted = await mock.runMacro("restart", true);
  assert.equal(accepted.ok, true);
  assert.equal(mock.getState().macros.runs[0].state, "MACRO_RUN_STATE_RUNNING");
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(mock.getState().macros.runs[0].state, "MACRO_RUN_STATE_SUCCEEDED");
});

test("an unknown macro is reported plainly", async () => {
  const result = await createMockStore().runMacro("nope");
  assert.deepEqual(result, { ok: false, message: "Macro not found", runId: null });
});

test("media controls change the sample media and are recorded", async () => {
  const mock = createMockStore();
  await mock.mediaControl({ action: "MEDIA_ACTION_PLAY_PAUSE" });
  assert.equal(mock.getState().media.state, "PLAYBACK_STATE_PAUSED");
  await mock.setVolume(150);
  assert.equal(mock.getState().media.volume, 1);
  await mock.setMute(true);
  assert.equal(mock.getState().media.muted, true);
  await mock.mediaControl({ action: "MEDIA_ACTION_SEEK_BY", seekOffsetMs: -10_000_000 });
  assert.equal(mock.getState().media.positionMs, 0);
  assert.equal(mock.mediaCommands().length, 4);
});

test("media without a snapshot reports that media is unavailable", async () => {
  const mock = createMockStore({ state: { media: null } });
  const result = await mock.mediaControl({ action: "MEDIA_ACTION_PLAY" });
  assert.equal(result.ok, false);
});

test("refreshing usage locks it for a minute", async () => {
  const mock = createMockStore();
  assert.equal((await mock.refreshUsage(["claude"])).ok, true);
  const again = await mock.refreshUsage(["claude"]);
  assert.equal(again.ok, false);
  assert.match(again.message, /try again in \d+s\./);
});

test("input events are recorded and report sent", () => {
  const mock = createMockStore();
  assert.equal(mock.sendInput({ textInput: { text: "hi" } }), true);
  assert.deepEqual(mock.sentInputs(), [{ textInput: { text: "hi" } }]);
});

test("pairing with a bad link fails, and a good one brings the sample state back", async () => {
  const mock = createMockStore({ state: { connection: "idle", hostName: null } });
  assert.equal((await mock.pairFromLink("nope")).ok, false);
  assert.equal(mock.getState().connection, "failed");
  assert.equal((await mock.pairFromLink(`#pair=${"ab".repeat(32)}`)).ok, true);
  assert.equal(mock.getState().connection, "ready");
  assert.deepEqual(mock.getState().layout, DEFAULT_LAYOUT);
});

test("forget returns the mock to the empty state", async () => {
  const mock = createMockStore();
  await mock.forget();
  assert.deepEqual(mock.getState(), { ...initialState() });
});

test("the mock store is not tied to a socket or storage", async () => {
  const mock = createMockStore();
  await mock.init();
  assert.equal(await mock.getMacroIcon("open-docs"), null);
  assert.equal(await mock.getMediaArtwork("x"), null);
});
