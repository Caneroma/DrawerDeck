// The mock store: the same interface as store.js, fed by scripted data. UI tests and the
// screenshot harness use it. It never opens a socket and never touches storage.
//
// Extra helpers for tests: setMockState(patch), sentInputs(), mediaCommands(), pairSent(), setPairOutcome(word).
// A pairing waits `pairMs` and then ends with the outcome set by setPairOutcome: null for ready (the default), or a
// reason word (see core/connection.js) for a failure.

import { DEFAULT_LAYOUT } from "./layout.js";
import { requestErrorText, parsePairingInput } from "./messages.js";
import { sampleMacros, sampleMedia, sampleState, sampleSystem, sampleUsage } from "./mock-data.js";
import { initialState } from "./state-shape.js";
import { createStateBox } from "./state-box.js";
import { cleanName } from "../deck/timer-model.js";
import { alertsWithAsks } from "../deck/ask-alert.js";

const PROVIDER_COOLDOWN_MS = 60000;
const PAIR_MS = 900;   // how long the PC takes to answer a pairing in the mock

const SAMPLE_FOR_STREAM = {
  usage: sampleUsage,
  system: sampleSystem,
  macros: sampleMacros,
  media: sampleMedia,
  micLevel: () => ({}),   // no level until the pretended voice starts (startMicLevel)
};

// The stream a watch names: the store's key ("micLevel") or the PC's name ("STREAM_MIC_LEVEL"), else the name without its prefix.
const keyOf = (stream) => {
  if (stream === "micLevel" || stream === "STREAM_MIC_LEVEL") return "micLevel";
  return typeof stream === "string" ? stream.replace(/^STREAM_/, "").toLowerCase() : "";
};

function clamp(value, min, max) {
  return Math.min(max, Math.max(min, value));
}

/**
 * Creates a mock store. Options: `state` (merged over the sample state), `runMs` (how long a
 * macro run takes before it succeeds, default 1200), `artwork` ({ mime, data } for every artwork
 * request, default none), `now` (clock, for tests).
 */
export function createMockStore(options = {}) {
  const { runMs = 1200, artwork = null, now = () => Date.now(), levelMs = 40, steps: stepsPlan = null } = options;
  const box = createStateBox({ ...initialState(), ...sampleState(now()), ...(options.state ?? {}) });
  const state = () => box.get();
  const set = (patch) => box.set(patch);
  // The PC's alerts as the PC sent them; the shown alerts add a waiting ask's own alert while an ask waits (as the real store).
  let pcAlerts = state().alerts?.alerts ?? null;
  // (the asks are passed in: the set below is made from the new list, not the one the state still holds)
  const alertsFor = (chatAsks = state().chatAsks) => {
    const list = alertsWithAsks(pcAlerts, chatAsks);
    return list ? { alerts: list } : null;
  };
  set({ alerts: alertsFor() });
  const watchCounts = new Map();
  const inputs = [];
  const mediaLog = [];
  let runCounter = 0;
  const pairLog = [];
  let pairOutcome = null;
  let pairTimer = null;
  let lastToken = null;
  // a run of a preset that ends by itself, as a run of the PC does (endsInMs, then the state endsAs)
  for (const run of state().macros?.runs ?? []) {
    if (!run.endsInMs) continue;
    setTimeout(() => {
      if (!state().macros) return;
      const runs = state().macros.runs.map((item) => (item.runId === run.runId ? { ...item, state: run.endsAs, finishedAtMs: now() } : item));
      set({ macros: { ...state().macros, runs } });
    }, run.endsInMs);
  }

  // The asks that come after an answer: the next one of `asksNext` is put in `nextAfterMs` after each answer (checks of the row).
  const asksNext = [...(options.asksNext ?? [])];
  const nextAfterMs = options.nextAfterMs ?? 1000;
  const appendAsk = (ask) => {
    const chatAsks = { asks: [...(state().chatAsks?.asks ?? []), ask] };
    set({ chatAsks, alerts: alertsFor(chatAsks) });
  };
  // The asks that end on the PC by themselves, as a PC does when another device or the PC itself answers (pictures only).
  for (const end of options.asksEnd ?? []) {
    setTimeout(() => {
      const list = state().chatAsks;
      if (!list) return;
      const chatAsks = { asks: list.asks.map((item) => (item.id === end.id ? { id: end.id, ended: { outcome: end.outcome } } : item)) };
      set({ chatAsks, alerts: alertsFor(chatAsks) });
    }, end.afterMs);
  }

  function fillStream(key) {
    queueMicrotask(() => {
      // the buttons a preset starts with come back when the stream is watched again, as the PC sends its own
      const sample = key === "macros" && options.state?.macros ? options.state.macros : SAMPLE_FOR_STREAM[key](now());
      if (watchCounts.get(key) > 0 && state()[key] === null) set({ [key]: sample });
    });
  }

  function clearStream(key) {
    const patch = { [key]: null };
    if (key === "media") patch.mediaReceivedAtMs = null;
    set(patch);
  }

  // The pretended mic level while it is watched (`micVoice`): 'voice' hears sentences with pauses and a quiet room now and then,
  // 'silent' hears nothing, 'none' never sends a level (an older PC). The level is set only while a mic button is on, as the PC does.
  const micVoice = options.micVoice ?? "voice";
  const voice = { talkUntil: 0, quietUntil: 0, syllable: 0.5 };
  let micTimer = null;
  function voiceLevel(at) {
    if (at > voice.talkUntil && at > voice.quietUntil) {
      voice.quietUntil = at + 500 + Math.random() * 2200;
      voice.talkUntil = voice.quietUntil + 900 + Math.random() * 3000;
    }
    if (Math.random() < 0.35) voice.syllable = 0.25 + Math.random() * (Math.random() < 0.12 ? 0.8 : 0.5);
    return at < voice.quietUntil ? (Math.random() < 0.1 ? 0.14 : 0) : voice.syllable * (0.6 + Math.random() * 0.4);
  }
  function startMicLevel() {
    if (micVoice === "none" || micTimer !== null) return;
    micTimer = setInterval(() => {
      const micIds = (state().macros?.macros ?? []).filter((m) => m.showsMicLevel).map((m) => m.id);
      const on = (state().macros?.states ?? []).some((st) => micIds.includes(st.macroId) && st.state === "SWITCH_STATE_ON");
      // as the store does: a level is read without telling the subscribers; only a level that turns known or unknown is news
      const patch = { micLevel: on ? { level: micVoice === "silent" ? 0 : voiceLevel(now()) } : {} };
      const was = typeof state().micLevel?.level === "number", is = typeof patch.micLevel.level === "number";
      if (was === is) box.quiet(patch);
      else set(patch);
    }, 100);
  }
  function stopMicLevel() {
    clearInterval(micTimer);
    micTimer = null;
  }

  function lockProviders(ids, untilMs) {
    const locks = { ...state().usageRefreshLocks };
    for (const id of ids) locks[id] = untilMs;
    set({ usageRefreshLocks: locks });
  }

  function applyMediaAction(request) {
    const media = state().media;
    if (!media) return null;
    const next = { ...media, positionUpdatedAtMs: now() };
    switch (request.action) {
      case "MEDIA_ACTION_PLAY":
        next.state = "PLAYBACK_STATE_PLAYING";
        break;
      case "MEDIA_ACTION_PAUSE":
        next.state = "PLAYBACK_STATE_PAUSED";
        break;
      case "MEDIA_ACTION_PLAY_PAUSE":
        next.state = media.state === "PLAYBACK_STATE_PLAYING" ? "PLAYBACK_STATE_PAUSED" : "PLAYBACK_STATE_PLAYING";
        break;
      case "MEDIA_ACTION_STOP":
        next.state = "PLAYBACK_STATE_STOPPED";
        next.positionMs = 0;
        break;
      case "MEDIA_ACTION_NEXT":
      case "MEDIA_ACTION_PREVIOUS":
        next.positionMs = 0;
        break;
      case "MEDIA_ACTION_SEEK_BY":
        next.positionMs = clamp(media.positionMs + request.seekOffsetMs, 0, media.durationMs || Infinity);
        break;
      case "MEDIA_ACTION_SEEK_TO":
        next.positionMs = clamp(request.positionMs, 0, media.durationMs || Infinity);
        break;
      case "MEDIA_ACTION_SET_SHUFFLE":
        next.shuffle = request.flag === true;
        break;
      case "MEDIA_ACTION_SET_REPEAT":
        next.repeat = request.repeat;
        break;
      case "MEDIA_ACTION_SET_VOLUME":
        next.volume = clamp(Number(request.volume), 0, 1);
        break;
      case "MEDIA_ACTION_SET_MUTE":
        next.muted = request.flag === true;
        break;
      case "MEDIA_ACTION_SELECT_PLAYER":
        if (media.players.some((player) => player.id === request.playerId)) next.activePlayerId = request.playerId;
        break;
      default:
        return null;
    }
    set({ media: next, mediaReceivedAtMs: now() });
    return next;
  }

  async function mediaControl(request) {
    mediaLog.push({ ...request });
    if (!state().media) return { ok: false, message: requestErrorText("NOT_CONNECTED") };
    const applied = applyMediaAction(request);
    return applied ? { ok: true, message: null } : { ok: false, message: "This media action is not supported on this PC." };
  }

  // the same answer shape as the real store: a code with the refusal, so that a PC that is gone is told apart from a refusal
  async function systemPower() {
    return { ok: false, message: requestErrorText("NOT_CONNECTED"), code: "NOT_CONNECTED" };
  }

  // the name this page has for the PC when it did not pair in this page (a reload): the pictures' own device name
  const ownDeviceName = () => state().pairName || "Pixel 9";

  // the picture of the sheet's "Show me on the PC": the PC's window is not there in the pictures, so it says so
  async function showOnPc() {
    return { ok: true, code: null, message: null };
  }

  // A button of several steps (options.steps: macroId, names, failAt (the step that stops the first run, counted from 1; 0 for
  // none), notReady, stepMs). Its run has the steps as the PC sends them: each one waits, runs, then is done or failed; the
  // steps after a failed one are not run. A run fails at its step once: a try after that goes through.
  let stepsFailed = false;
  const STEP = { WAITING: "RUN_STEP_STATE_WAITING", RUNNING: "RUN_STEP_STATE_RUNNING", DONE: "RUN_STEP_STATE_DONE", FAILED: "RUN_STEP_STATE_FAILED", SKIPPED: "RUN_STEP_STATE_SKIPPED" };
  function runSteps(macro, fromStep) {
    if (stepsPlan.notReady) return { ok: false, code: "NOT_READY", message: "Not ready: OBS is not on this PC.", runId: null };
    const names = stepsPlan.names, first = Math.min(names.length, Math.max(1, Number(fromStep) || 1));
    runCounter += 1;
    const runId = `mock-run-${runCounter}`;
    // a run that starts at a later step (Try step N again) does not run the steps before it: the PC says they are skipped
    const steps = names.map((name, i) => (i + 1 < first ? { name, state: STEP.SKIPPED, reason: "Not run again." } : { name, state: STEP.WAITING, reason: "" }));
    const put = (patch) => {
      if (!state().macros) return;
      const runs = state().macros.runs.map((run) => (run.runId === runId ? { ...run, ...patch } : run));
      set({ macros: { ...state().macros, runs } });
    };
    const setStep = (i, stepState, reason = "") => {
      const run = state().macros?.runs.find((item) => item.runId === runId);
      if (run) put({ steps: run.steps.map((step, n) => (n === i ? { ...step, state: stepState, reason } : step)) });
    };
    const alive = () => state().macros?.runs.find((item) => item.runId === runId)?.state === "MACRO_RUN_STATE_RUNNING";
    set({ macros: { ...state().macros, runs: [{ runId, macroId: macro.id, macroLabel: macro.label, state: "MACRO_RUN_STATE_RUNNING", exitCode: null, startedAtMs: now(), finishedAtMs: 0, outputTail: "", error: "", stopped: false, steps }, ...state().macros.runs].slice(0, 20) } });
    const failAt = stepsPlan.failAt && !stepsFailed && first <= stepsPlan.failAt ? stepsPlan.failAt : 0;
    const go = (i) => {
      if (!alive()) return;
      if (i >= names.length) { put({ state: "MACRO_RUN_STATE_SUCCEEDED", finishedAtMs: now() }); return; }
      setStep(i, STEP.RUNNING);
      setTimeout(() => {
        if (!alive()) return;
        if (failAt === i + 1) {
          stepsFailed = true;
          setStep(i, STEP.FAILED, "OBS was not in front, so the keys did not reach it.");
          put({ state: "MACRO_RUN_STATE_FAILED", finishedAtMs: now() });
          return;
        }
        setStep(i, STEP.DONE);
        go(i + 1);
      }, stepsPlan.stepMs ?? 2500);
    };
    go(first - 1);
    return { ok: true, message: null, runId };
  }

  async function runMacro(macroId, confirmAcknowledged = false, fromStep = 0) {
    const macro = state().macros?.macros.find((item) => item.id === macroId);
    if (!macro) return { ok: false, message: "Macro not found", runId: null };
    if (macro.confirm && !confirmAcknowledged) {
      return { ok: false, message: requestErrorText("CONFIRM_REQUIRED"), runId: null };
    }
    if (stepsPlan && macroId === stepsPlan.macroId) return runSteps(macro, fromStep);
    runCounter += 1;
    const runId = `mock-run-${runCounter}`;
    const startedAtMs = now();
    const update = (runState, finishedAtMs) => {
      if (!state().macros) return;   // the stream went off (the Deck is hidden): nothing to change
      const runs = state().macros.runs.map((run) =>
        run.runId === runId && !run.stopped ? { ...run, state: runState, finishedAtMs } : run,
      );
      set({ macros: { ...state().macros, runs } });
    };
    const run = {
      runId,
      macroId,
      macroLabel: macro.label,
      state: "MACRO_RUN_STATE_RUNNING",
      exitCode: null,
      startedAtMs,
      finishedAtMs: 0,
      outputTail: "",
      error: "",
    };
    set({ macros: { ...state().macros, runs: [run, ...state().macros.runs].slice(0, 20) } });
    setTimeout(() => update("MACRO_RUN_STATE_SUCCEEDED", now()), runMs);
    return { ok: true, message: null, runId };
  }

  // the pretended PC ends the run at once, and holds nothing
  async function stopMacro(macroId) {
    if (!state().macros) return { ok: true, code: null };
    // a stopped run leaves its running step failed ("Stopped by a person."), and the steps not yet run skipped, as the PC does
    const runs = state().macros.runs.map((run) => (run.macroId === macroId && run.state === "MACRO_RUN_STATE_RUNNING"
      ? {
          ...run,
          state: "MACRO_RUN_STATE_FAILED",
          stopped: true,
          finishedAtMs: now(),
          ...(run.steps?.length ? { steps: run.steps.map((step) => (step.state === STEP.RUNNING ? { ...step, state: STEP.FAILED, reason: "Stopped by a person." }
            : step.state === STEP.WAITING ? { ...step, state: STEP.SKIPPED, reason: "" } : step)) } : {}),
        }
      : run));
    set({ macros: { ...state().macros, runs } });
    return { ok: true, code: null };
  }
  // Keys: a talk tile's mic opens while a finger holds it and is shut when the hold is let go, as the PC does (`keep` leaves it
  // open). The other buttons that hold keys press nothing here.
  const talkHolds = new Map();   // talk button id -> { kept }
  const isTalk = (macroId) => macroOf(macroId)?.control === "CONTROL_TALK";
  async function holdKeys(macroId, again = false) {
    if (!isTalk(macroId)) return { ok: true, code: null, message: null };
    if (again && !talkHolds.has(macroId)) return { ok: false, code: "NOT_HELD", message: "Those keys are not held" };
    if (!again) {
      talkHolds.set(macroId, { kept: false });
      // a tile that mutes while held shuts the mic while the finger is on it; the others open it
      const open = !macroOf(macroId)?.heldMutes;
      setTimeout(() => { if (talkHolds.has(macroId) && stateOf(macroId)) setStateOf(macroId, { state: open ? "SWITCH_STATE_ON" : "SWITCH_STATE_OFF", closedByLink: false }); }, levelMs);
    }
    return answerLater({ ok: true, code: null, message: null });
  }
  async function releaseKeys(macroId, keep = false) {
    if (!isTalk(macroId)) return { ok: true, code: null, message: null };
    if (keep) {
      if (talkHolds.has(macroId)) talkHolds.get(macroId).kept = true;
      return answerLater({ ok: true, code: null, message: null });
    }
    if (talkHolds.has(macroId)) {
      talkHolds.delete(macroId);
      const open = macroOf(macroId)?.heldMutes === true;
      if (stateOf(macroId)) setStateOf(macroId, { state: open ? "SWITCH_STATE_ON" : "SWITCH_STATE_OFF", closedByLink: false });
    }
    return answerLater({ ok: true, code: null, message: null });
  }

  // Levels: the pretended PC keeps a wheel's or a slider's value in its state and answers after `levelMs`, as a PC does.
  // A level with no state is "not here", one that is off is "not playing"; the same codes as the real PC.
  const levelLog = [];
  const answerLater = (result) => new Promise((resolve) => setTimeout(() => resolve(result), levelMs));
  const macroOf = (id) => state().macros?.macros.find((item) => item.id === id);
  const stateOf = (id) => state().macros?.states.find((item) => item.macroId === id);
  const setStateOf = (id, patch) => {
    const states = state().macros.states.map((item) => (item.macroId === id ? { ...item, ...patch } : item));
    set({ macros: { ...state().macros, states } });
  };
  async function setLevel(macroId, value) {
    const number = Number(value);
    if (!Number.isFinite(number)) return { ok: false, code: "INTERNAL" };
    const macro = macroOf(macroId);
    if (!macro || !state().macros || (macro.control !== "CONTROL_WHEEL" && macro.control !== "CONTROL_SLIDER")) return { ok: false, code: "NOT_FOUND" };
    levelLog.push({ kind: "setLevel", macroId, value: clamp(number, 0, 1) });
    const known = stateOf(macroId);
    if (!known || known.state === "SWITCH_STATE_UNKNOWN") return answerLater({ ok: false, code: "NOT_THERE" });
    if (known.state === "SWITCH_STATE_OFF") return answerLater({ ok: false, code: "NOT_PLAYING" });
    // the answer first, then the PC's list with the new number, as a PC that answers and then tells the state
    const answer = answerLater({ ok: true, code: null });
    setTimeout(() => setStateOf(macroId, { value: clamp(number, 0, 1) }), levelMs + 1);
    return answer;
  }
  async function turnKeys(macroId, steps) {
    const number = Math.trunc(Number(steps));
    if (!Number.isFinite(number)) return { ok: false, code: "INTERNAL" };
    levelLog.push({ kind: "turnKeys", macroId, steps: clamp(number, -20, 20) });
    return answerLater({ ok: true, code: null });
  }
  async function choose(macroId, choice) {
    const macro = macroOf(macroId);
    if (!macro || !state().macros) return { ok: false, code: "NOT_FOUND" };
    if (!macro.choices.some((item) => item.id === Number(choice))) return { ok: false, code: "INVALID" };
    levelLog.push({ kind: "choose", macroId, choice: Number(choice) });
    setStateOf(macroId, { state: "SWITCH_STATE_ON", chosen: Number(choice) });
    return answerLater({ ok: true, code: null });
  }

  // The timers: the mock counts them the way the PC does, from the moment the list is set, and rings (is up) at the end.
  const timerRuns = new Map();   // macro id -> the run that may end it
  const timerEntries = () => state().timers?.timers ?? [];
  const setTimerEntry = (id, patch) => {
    const timers = timerEntries().map((item) => (item.macroId === id ? { ...item, ...patch } : item));
    set({ timers: { timers }, timersAt: performance.now() });
  };
  async function setTimer(macroId, name, lengthMs) {
    const macro = macroOf(macroId);
    if (!macro || !state().macros) return { ok: false, code: "NOT_FOUND" };
    if (macro.control !== "CONTROL_TIMER") return { ok: false, code: "INVALID" };
    const length = Math.round(Number(lengthMs));
    if (!Number.isFinite(length) || length < 1000 || length > 86_400_000) return { ok: false, code: "INVALID" };
    const run = {};
    timerRuns.set(macroId, run);
    const entry = { macroId, name: cleanName(name), state: "TIMER_STATE_RUNNING", lengthMs: length, leftMs: length };
    const others = timerEntries().filter((item) => item.macroId !== macroId);
    set({ timers: { timers: [...others, entry] }, timersAt: performance.now() });
    setTimeout(() => { if (timerRuns.get(macroId) === run) { timerRuns.delete(macroId); setTimerEntry(macroId, { state: "TIMER_STATE_UP", leftMs: 0 }); } }, length);
    return answerLater({ ok: true, code: null });
  }
  async function stopTimer(macroId) {
    const macro = macroOf(macroId);
    if (!macro || !state().macros) return { ok: false, code: "NOT_FOUND" };
    if (macro.control !== "CONTROL_TIMER") return { ok: false, code: "INVALID" };
    timerRuns.delete(macroId);
    const entry = timerEntries().find((item) => item.macroId === macroId);
    if (entry) setTimerEntry(macroId, { state: "TIMER_STATE_RESTING", leftMs: 0 });
    return answerLater({ ok: true, code: null });
  }

  // The alerts: a tap takes the ones that do not wait (no ids: all of them), as the PC does; a waiting one stays.
  function clearAlerts(ids = []) {
    if (!state().alerts) return answerLater({ ok: true, code: null });
    const takes = (a) => !a.needsYou && (ids.length === 0 || ids.includes(a.id));
    pcAlerts = (pcAlerts ?? []).filter((a) => !takes(a));
    set({ alerts: alertsFor() });
    return answerLater({ ok: true, code: null });
  }

  // The asks of the AI chats: an answer ends the ask as the PC would (the ask stays as ended, without its content). A
  // shortened ask (denyOnly) is never allowed, and an ask that is gone is refused, as on the PC.
  function answerChat(askId, answer) {
    const list = state().chatAsks;
    const ask = list?.asks.find((item) => item.id === askId && item.ended === undefined);
    if (!ask) return answerLater({ ok: false, code: "ASK_GONE" });
    if (answer.allow !== undefined && ask.denyOnly) return answerLater({ ok: false, code: "INVALID_ARGUMENT" });
    // a pretended answer the program takes long over (mockSlowMs), or one whose link drops on the way (mockLost: LOST, and the
    // connection is down) — the answer on its way, as the page sees it
    if (ask.mockSlowMs || ask.mockLost) {
      const outcome = answer.allow !== undefined ? "ASK_ALLOWED" : answer.deny !== undefined ? "ASK_DENIED" : "ASK_ANSWERED";
      if (ask.mockLost) {
        return new Promise((resolve) => setTimeout(() => { set({ connection: "offline" }); resolve({ ok: false, code: "LOST" }); }, 1200));
      }
      return new Promise((resolve) => setTimeout(() => {
        const after = { chatAsks: { asks: state().chatAsks.asks.map((item) => (item.id === askId ? { id: askId, ended: { outcome } } : item)) } };
        set(after);
        resolve({ ok: true, code: null });
      }, ask.mockSlowMs));
    }
    // a pretended answer that the program does not take the first time: ASK_FAILED, the ask keeps waiting (mockFail, once)
    if (ask.mockFail) {
      set({ chatAsks: { asks: list.asks.map((item) => (item.id === askId ? { ...item, mockFail: false } : item)) } });
      return answerLater({ ok: false, code: "ASK_FAILED" });
    }
    const outcome = answer.allow !== undefined ? "ASK_ALLOWED" : answer.deny !== undefined ? "ASK_DENIED" : "ASK_ANSWERED";
    const chatAsks = { asks: list.asks.map((item) => (item.id === askId ? { id: askId, ended: { outcome } } : item)) };
    set({ chatAsks, alerts: alertsFor(chatAsks) });
    if (asksNext.length) setTimeout(() => appendAsk(asksNext.shift()), nextAfterMs);
    return answerLater({ ok: true, code: null });
  }

  function startPairing(token) {
    lastToken = token;
    pairLog.push(token);
    set({ pairing: true, pairName: "Browser on Android (Pixel 9)", connectWord: null, connection: "pending", error: null });
    clearTimeout(pairTimer);
    pairTimer = setTimeout(() => {
      pairTimer = null;
      if (pairOutcome === null) {
        set({ ...sampleState(now()), layout: DEFAULT_LAYOUT, pairing: false, connectWord: null });
      } else {
        // a known PC is looked for again, and the word stays until it answers
        set({ connection: state().deviceId ? "connecting" : "failed", error: null, connectWord: pairOutcome, pairing: false });
      }
    }, PAIR_MS);
    return { ok: true, message: null };
  }

  async function refreshUsage(providerIds = []) {
    const ids = providerIds.length ? [...providerIds] : [""];
    const locks = state().usageRefreshLocks;
    const locked = ids.find((id) => (locks[id] ?? 0) > now());
    if (locked !== undefined) {
      const seconds = Math.ceil((locks[locked] - now()) / 1000);
      return { ok: false, message: `Refresh rate limited; try again in ${seconds}s.` };
    }
    lockProviders(ids, now() + PROVIDER_COOLDOWN_MS);
    if (state().usage) set({ usage: { ...state().usage, fetchedAtMs: now() } });
    return { ok: true, message: null };
  }

  return {
    getState: state,
    subscribe: (listener) => box.subscribe(listener),
    // the screenshot harness only: a step the PC would take (the connection going, for one), as an EVAL step sets it
    mockSet: set,
    init() {},
    async pairFromLink(input) {
      const token = parsePairingInput(input);
      if (!token) {
        set({ connection: state().deviceId ? "connecting" : "failed", error: "That does not look like a DrawerDeck pairing link.", connectWord: "bad-link", pairing: false });
        return { ok: false, message: "That does not look like a DrawerDeck pairing link." };
      }
      return startPairing(token);
    },
    /** Sends the code of the last link once more. */
    async askAgain() {
      if (!lastToken) return { ok: false, message: null };
      return startPairing(lastToken);
    },
    dropConnectWord() {
      set({ connectWord: null });
    },
    /** Ends the pairing that waits; a known PC is looked for again, as in the real store. */
    cancelPairing() {
      clearTimeout(pairTimer);
      pairTimer = null;
      lastToken = null;
      set({ pairing: false, connectWord: null, connection: state().deviceId ? "connecting" : "idle" });
      return { ok: true, message: null };
    },
    async connect() {
      set({ connection: "ready", error: null });
      return { ok: true, message: null };
    },
    async forget() {
      set(initialState());
      return { ok: true, message: null };
    },
    async watch(stream) {
      const key = keyOf(stream);
      if (!SAMPLE_FOR_STREAM[key]) return;
      watchCounts.set(key, (watchCounts.get(key) ?? 0) + 1);
      if (key === "micLevel") startMicLevel();   // its own timer says the level (none from an older PC: nothing is set)
      else if (watchCounts.get(key) === 1) fillStream(key);
    },
    async unwatch(stream) {
      const key = keyOf(stream);
      if (!SAMPLE_FOR_STREAM[key] || !watchCounts.has(key)) return;
      const count = watchCounts.get(key) - 1;
      if (count > 0) {
        watchCounts.set(key, count);
        return;
      }
      watchCounts.delete(key);
      if (key === "micLevel") stopMicLevel();
      clearStream(key);
    },
    refreshUsage,
    runMacro,
    stopMacro,
    holdKeys,
    releaseKeys,
    setLevel,
    turnKeys,
    choose,
    setTimer,
    stopTimer,
    clearAlerts,
    answerChat,
    systemPower,
    showOnPc,
    ownDeviceName,
    mediaControl,
    setVolume(percent) {
      const number = Number(percent);
      const volume = Number.isFinite(number) ? clamp(number, 0, 100) / 100 : 0;
      return mediaControl({ action: "MEDIA_ACTION_SET_VOLUME", volume });
    },
    setMute(muted) {
      return mediaControl({ action: "MEDIA_ACTION_SET_MUTE", flag: muted === true });
    },
    async getMediaArtwork() {
      return artwork;
    },
    async getMacroIcon() {
      return null;
    },
    sendInput(input) {
      inputs.push(input);
      return true;
    },
    /** Test helper: merges `patch` into the state, like a PC update would. */
    setMockState(patch) {
      set(patch);
    },
    /** Test helper: every input event the UI sent, oldest first. */
    sentInputs: () => [...inputs],
    /** Test helper: every media control the UI sent, oldest first. */
    mediaCommands: () => [...mediaLog],
    /** Test helper: every level request the UI sent (setLevel, turnKeys, choose), oldest first. */
    levelCommands: () => [...levelLog],
    /** Test helper: every code sent with a link or ask again, oldest first. */
    pairSent: () => [...pairLog],
    /** Test helper: how the next pairing ends: null for ready, or a reason word. */
    setPairOutcome(word) {
      pairOutcome = word;
    },
  };
}

/** A ready mock store with sample data, for UI work that needs one shared instance. */
