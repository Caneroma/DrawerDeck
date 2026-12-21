// The mock store: the same interface as store.js, fed by scripted data. UI tests and the
// screenshot harness use it. It never opens a socket and never touches storage.
//
// Extra helpers for tests: setMockState(patch), sentInputs(), mediaCommands().

import { DEFAULT_LAYOUT } from "./layout.js";
import { requestErrorText, parsePairingInput } from "./messages.js";
import { sampleMacros, sampleMedia, sampleState, sampleSystem, sampleUsage } from "./mock-data.js";
import { initialState } from "./state-shape.js";
import { createStateBox } from "./state-box.js";

const PROVIDER_COOLDOWN_MS = 60000;

const SAMPLE_FOR_STREAM = {
  usage: sampleUsage,
  system: sampleSystem,
  macros: sampleMacros,
  media: sampleMedia,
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
  const { runMs = 1200, artwork = null, now = () => Date.now() } = options;
  const box = createStateBox({ ...initialState(), ...sampleState(now()), ...(options.state ?? {}) });
  const state = () => box.get();
  const set = (patch) => box.set(patch);
  const watchCounts = new Map();
  const inputs = [];
  const mediaLog = [];
  let runCounter = 0;

  function fillStream(key) {
    queueMicrotask(() => {
      if (watchCounts.get(key) > 0 && state()[key] === null) set({ [key]: SAMPLE_FOR_STREAM[key](now()) });
    });
  }

  function clearStream(key) {
    const patch = { [key]: null };
    if (key === "media") patch.mediaReceivedAtMs = null;
    set(patch);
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

  async function systemPower() {
    return { ok: false, message: requestErrorText("NOT_CONNECTED") };
  }

  async function runMacro(macroId, confirmAcknowledged = false) {
    const macro = state().macros?.macros.find((item) => item.id === macroId);
    if (!macro) return { ok: false, message: "Macro not found", runId: null };
    if (macro.confirm && !confirmAcknowledged) {
      return { ok: false, message: requestErrorText("CONFIRM_REQUIRED"), runId: null };
    }
    runCounter += 1;
    const runId = `mock-run-${runCounter}`;
    const startedAtMs = now();
    const update = (runState, finishedAtMs) => {
      const runs = state().macros.runs.map((run) =>
        run.runId === runId ? { ...run, state: runState, finishedAtMs } : run,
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
    init() {},
    async pairFromLink(input) {
      const token = parsePairingInput(input);
      if (!token) {
        set({ connection: "failed", error: "That does not look like an Open Deck pairing link." });
        return { ok: false, message: "That does not look like an Open Deck pairing link." };
      }
      set({ ...sampleState(now()), layout: DEFAULT_LAYOUT });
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
      const key = typeof stream === "string" ? stream.replace(/^STREAM_/, "").toLowerCase() : "";
      if (!SAMPLE_FOR_STREAM[key]) return;
      watchCounts.set(key, (watchCounts.get(key) ?? 0) + 1);
      if (watchCounts.get(key) === 1) fillStream(key);
    },
    async unwatch(stream) {
      const key = typeof stream === "string" ? stream.replace(/^STREAM_/, "").toLowerCase() : "";
      if (!SAMPLE_FOR_STREAM[key] || !watchCounts.has(key)) return;
      const count = watchCounts.get(key) - 1;
      if (count > 0) {
        watchCounts.set(key, count);
        return;
      }
      watchCounts.delete(key);
      clearStream(key);
    },
    refreshUsage,
    runMacro,
    systemPower,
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
  };
}

/** A ready mock store with sample data, for UI work that needs one shared instance. */
export const mockStore = createMockStore();
