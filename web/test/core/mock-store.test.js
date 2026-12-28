import { mock, test } from "node:test";
import assert from "node:assert/strict";

import { createMockStore } from "../../public/js/core/mock-store.js";
import { createStore } from "../../public/js/core/store.js";
import { DEFAULT_LAYOUT } from "../../public/js/core/layout.js";
import { initialState } from "../../public/js/core/state-shape.js";

const flush = () => new Promise((resolve) => setImmediate(resolve));
const HELPERS = ["mockSet", "setMockState", "sentInputs", "mediaCommands", "pairSent", "setPairOutcome", "levelCommands"];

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
  const mock = createMockStore({ state: { connection: "idle", hostName: null, deviceId: null } });
  assert.equal((await mock.pairFromLink("nope")).ok, false);
  assert.equal(mock.getState().connection, "failed");
  assert.equal((await mock.pairFromLink(`#pair=${"ab".repeat(32)}`)).ok, true);
  assert.equal(mock.getState().connection, "pending", "the PC is asked first");
  await new Promise((resolve) => setTimeout(resolve, 1000));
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

test("a power request the mock refuses gives the same code the real store gives", async () => {
  const store = createMockStore();
  const result = await store.systemPower("POWER_ACTION_SUSPEND");
  assert.equal(result.ok, false);
  assert.equal(result.code, "NOT_CONNECTED");
  assert.equal(typeof result.message, "string");
});

test("after a failed pairing the mock looks for a known PC and keeps the word, like the real store", async () => {
  const known = createMockStore();
  known.setPairOutcome("used");
  await known.pairFromLink("ab".repeat(32));
  await new Promise((resolve) => setTimeout(resolve, 1000));
  assert.equal(known.getState().connection, "connecting");
  assert.equal(known.getState().connectWord, "used");
  await known.pairFromLink("nope");
  assert.equal(known.getState().connection, "connecting");
  assert.equal(known.getState().connectWord, "bad-link");
  known.dropConnectWord();
  assert.equal(known.getState().connectWord, null);
});

test("the pretended PC answers levels: a value is kept, a refusal names the state, a turn and a choice are logged", async () => {
  const macro = (o) => ({ description: "", group: "", iconHash: "", confirm: false, isSwitch: false, onWord: "", offWord: "", warnWhenOff: false, holdsKeys: false, stoppable: false, blind: false, choices: [], color: "#52CDEB", icon: ":x", ...o });
  const store = createMockStore({
    levelMs: 0,
    state: {
      connection: "ready",
      macros: {
        macros: [
          macro({ id: "game", label: "Game", control: "CONTROL_WHEEL" }),
          macro({ id: "zoom", label: "Zoom", control: "CONTROL_WHEEL", blind: true }),
          macro({ id: "out", label: "Speakers", control: "CONTROL_ONE_OF_A_FEW", choices: [{ id: 1, label: "A", icon: ":x" }, { id: 2, label: "B", icon: ":x" }] }),
        ],
        states: [
          { macroId: "game", state: "SWITCH_STATE_ON", sinceMs: 0, closedAtMs: 0, opening: false, value: 0.7 },
          { macroId: "out", state: "SWITCH_STATE_ON", sinceMs: 0, closedAtMs: 0, opening: false, chosen: 1 },
        ],
        runs: [],
      },
    },
  });
  const settled = () => new Promise((resolve) => setTimeout(resolve, 5));   // the PC tells its state after it answers
  assert.deepEqual(await store.setLevel("game", 0.25), { ok: true, code: null });
  await settled();
  assert.equal(store.getState().macros.states[0].value, 0.25);
  assert.deepEqual(await store.setLevel("game", 9), { ok: true, code: null });
  await settled();
  assert.equal(store.getState().macros.states[0].value, 1, "clamped, as the PC does");
  assert.deepEqual(await store.setLevel("zoom", 0.5), { ok: false, code: "NOT_THERE" }, "no state for it: the PC does not have it");
  assert.deepEqual(await store.turnKeys("zoom", -2), { ok: true, code: null });
  assert.deepEqual(await store.choose("out", 2), { ok: true, code: null });
  assert.equal(store.getState().macros.states[1].chosen, 2);
  assert.deepEqual(await store.choose("out", 7), { ok: false, code: "INVALID" }, "no such output");
  assert.deepEqual(store.levelCommands().map((c) => c.kind), ["setLevel", "setLevel", "setLevel", "turnKeys", "choose"]);
  assert.deepEqual(store.levelCommands()[3], { kind: "turnKeys", macroId: "zoom", steps: -2 });
});

test("the pretended mic hears a voice only while it is watched and a mic button is on; silent and none send less", async () => {
  const withMic = (micVoice, on) => {
    const data = { macros: { macros: [{ id: "mic", showsMicLevel: true, isSwitch: true }], runs: [], states: [{ macroId: "mic", state: on ? "SWITCH_STATE_ON" : "SWITCH_STATE_OFF" }] } };
    return createMockStore({ state: data, micVoice });
  };
  const voice = withMic("voice", true);
  assert.equal(voice.getState().micLevel, null, "not watched: no level");
  await voice.watch("micLevel");
  await new Promise((resolve) => setTimeout(resolve, 260));
  const heard = voice.getState().micLevel;
  assert.equal(typeof heard.level, "number");
  assert.ok(heard.level >= 0 && heard.level <= 1);
  await voice.unwatch("micLevel");
  assert.equal(voice.getState().micLevel, null, "the last watcher gone: the level is let go");

  const muted = withMic("voice", false);
  await muted.watch("STREAM_MIC_LEVEL");
  await new Promise((resolve) => setTimeout(resolve, 260));
  assert.equal(muted.getState().micLevel.level, undefined, "muted: no level is claimed");
  await muted.unwatch("micLevel");

  const silent = withMic("silent", true);
  await silent.watch("micLevel");
  await new Promise((resolve) => setTimeout(resolve, 260));
  assert.equal(silent.getState().micLevel.level, 0);
  await silent.unwatch("micLevel");

  const none = withMic("none", true);
  await none.watch("micLevel");
  await new Promise((resolve) => setTimeout(resolve, 260));
  assert.equal(none.getState().micLevel, null, "an older PC never sends a level");
  await none.unwatch("micLevel");
});

test("the pretended speed test: a start needs the watch, runs down and up, ends with the result; stop and the last watch end it", async () => {
  mock.timers.enable({ apis: ["setInterval"] });
  try {
    let clockMs = 5_000_000;
    const store = createMockStore({ now: () => clockMs });
    const refused = await store.startSpeedTest();
    assert.equal(refused.ok, false, "not watched: no test");
    assert.equal(refused.code, "INVALID_ARGUMENT");

    await store.watch("speedTest");
    await flush();
    assert.equal(store.getState().speedTest.phase, "SPEED_PHASE_IDLE");
    assert.equal(store.getState().speedTest.last.length, 3);
    assert.equal((await store.startSpeedTest()).ok, true);
    assert.equal(store.getState().speedTest.phase, "SPEED_PHASE_DOWN");
    for (let i = 0; i < 10; i += 1) { clockMs += 250; mock.timers.tick(250); }
    assert.equal(store.getState().speedTest.phase, "SPEED_PHASE_UP");
    for (let i = 0; i < 10; i += 1) { clockMs += 250; mock.timers.tick(250); }
    const done = store.getState().speedTest;
    assert.equal(done.phase, "SPEED_PHASE_DONE");
    assert.equal(done.downMbit, 412);
    assert.equal(done.upMbit, 38);
    assert.equal(done.words, "Fast enough for everything at once.", "412 Mbit/s down is 100 or more");
    assert.equal(done.last[0].downMbit, 412, "the newest result comes first");
    assert.equal(done.last.length, 3);

    await store.startSpeedTest();
    clockMs += 250;
    mock.timers.tick(250);
    await store.stopSpeedTest();
    assert.equal(store.getState().speedTest.phase, "SPEED_PHASE_IDLE", "stop ends it at once");
    mock.timers.tick(10_000);
    assert.equal(store.getState().speedTest.phase, "SPEED_PHASE_IDLE", "and no result comes after it");

    await store.startSpeedTest();
    await store.unwatch("speedTest");
    assert.equal(store.getState().speedTest, null, "the last watcher gone: the test ends");
  } finally {
    mock.timers.reset();
  }
});

test("the mock refuses a start and a mute without the right to run", async () => {
  const store = createMockStore({ state: { scopes: ["SCOPE_SYSTEM_READ"] } });
  await store.watch("speedTest");
  assert.equal((await store.startSpeedTest()).code, "PERMISSION_DENIED");
  assert.equal((await store.muteMic(true)).code, "PERMISSION_DENIED");
});

test("mute my mic sets the mic's mute on the On air list", async () => {
  const store = createMockStore({ state: { onAir: { mic: [{ program: "Discord", sinceMs: 1 }], camera: [], micMuted: false } } });
  await store.watch("onAir");
  assert.equal((await store.muteMic(true)).ok, true);
  assert.equal(store.getState().onAir.micMuted, true);
  assert.equal(store.getState().onAir.mic[0].program, "Discord");
});
