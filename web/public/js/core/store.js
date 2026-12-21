// The app state and the actions the pages use. The connection's events become state; actions
// send requests and resolve with plain results. Every action returns a Promise that never rejects,
// except sendInput, which is fire and forget and returns whether the frame was sent.
//
// State: { connection, error, hostName, hostId, deviceId, scopes, layout, usage, system, macros,
//          media, mediaReceivedAtMs, rttMs, usageRefreshLocks, watchErrors }
// - connection: idle | connecting | pairing | pending | ready | reconnecting | offline | failed
// - layout: [{ id, enabled }] or null until known
// - usageRefreshLocks: { [providerId]: epochMs } ('' means "all providers")
// - watchErrors: { [stream]: text } for a stream the PC refused

import { createConnection } from "./connection.js";
import { deviceKeys } from "./keys.js";
import { SCHEMA } from "./proto-schema.js";
import { browserDeviceName, parsePairingInput, parseRetryAfterSeconds, requestErrorText } from "./messages.js";
import { DEFAULT_LAYOUT, LAYOUT_FALLBACK_MS, layoutFromPages } from "./layout.js";
import {
  browserStorage,
  clearIdentity,
  clearLayout,
  readIdentity,
  readLayout,
  stableDeviceSuffix,
  writeIdentity,
  writeLayout,
} from "./persist.js";
import { createStateBox } from "./state-box.js";
import { initialState, STREAM_NAMES } from "./state-shape.js";
import { t } from "../ui/copy.js";

export { initialState, STREAM_NAMES };

const PROVIDER_COOLDOWN_MS = 60000;
const ARTWORK_CACHE_SIZE = 16;
const NO_RETRY_CODES = new Set(["LOST", "NOT_CONNECTED", "TIMEOUT"]);
const BAD_PAIRING_LINK = "That does not look like an Open Deck pairing link.";

const defaultClock = {
  setTimeout: (callback, ms) => globalThis.setTimeout(callback, ms),
  clearTimeout: (handle) => globalThis.clearTimeout(handle),
  now: () => Date.now(),
};

function streamKey(stream) {
  return Object.keys(STREAM_NAMES).find((key) => key === stream || STREAM_NAMES[key] === stream) ?? null;
}

function withoutKey(object, key) {
  const copy = { ...object };
  delete copy[key];
  return copy;
}

function rememberArtwork(cache, id, value) {
  cache.delete(id);
  cache.set(id, value);
  while (cache.size > ARTWORK_CACHE_SIZE) {
    cache.delete(cache.keys().next().value);
  }
}

/**
 * Creates a store. `deps` exists for tests: storage, keys, clock, location, history,
 * eventTarget, socketFactory, url, random, deviceName. The app uses `store` below.
 */
export function createStore(deps = {}) {
  const clock = deps.clock ?? defaultClock;
  const storage = deps.storage ?? browserStorage();
  const keys = deps.keys ?? deviceKeys;
  const location = deps.location ?? globalThis.location;
  const history = deps.history ?? globalThis.history;
  const eventTarget = deps.eventTarget ?? globalThis;
  const deviceName =
    deps.deviceName ??
    (() => browserDeviceName(globalThis.navigator?.userAgent, stableDeviceSuffix(storage)));
  const connection = createConnection({
    keys,
    clock,
    url: deps.url,
    socketFactory: deps.socketFactory,
    random: deps.random,
  });

  const box = createStateBox(initialState());
  const state = () => box.get();
  const set = (patch) => box.set(patch);
  const isReady = () => connection.getStatus().status === "ready";
  const watchCounts = new Map();
  const artwork = new Map();
  const artworkPending = new Map();
  const iconCache = new Map();
  let layoutRevision = -1;
  let layoutLive = false;
  let layoutTimer = null;
  let initialised = false;

  function cancelLayoutFallback() {
    if (layoutTimer !== null) clock.clearTimeout(layoutTimer);
    layoutTimer = null;
  }

  function startLayoutFallback() {
    cancelLayoutFallback();
    layoutTimer = clock.setTimeout(() => {
      layoutTimer = null;
      if (!layoutLive) set({ layout: DEFAULT_LAYOUT });
    }, LAYOUT_FALLBACK_MS);
  }

  function acceptLayout(config) {
    if (config.revision < layoutRevision) return;
    layoutRevision = config.revision;
    layoutLive = true;
    cancelLayoutFallback();
    const layout = layoutFromPages(config.pages);
    set({ layout });
    const hostId = state().hostId;
    if (hostId) writeLayout(storage, hostId, layout);
  }

  function sendWatch(key) {
    connection.request({ watch: { stream: STREAM_NAMES[key] } }).then((result) => {
      const errors = state().watchErrors;
      if (result.ok) {
        if (errors[key] !== undefined) set({ watchErrors: withoutKey(errors, key) });
        return;
      }
      if (!NO_RETRY_CODES.has(result.code)) {
        set({ watchErrors: { ...errors, [key]: result.message } });
      }
      // A PC without the layout stream refuses it: show the default pages at once.
      if (key === "config" && !layoutLive) {
        cancelLayoutFallback();
        set({ layout: DEFAULT_LAYOUT });
      }
    });
  }

  function onStatus({ status, error }) {
    if (status === "idle") cancelLayoutFallback();
    set({ connection: status, error: status === "ready" ? null : (error ?? null) });
  }

  function onPaired({ identity }) {
    writeIdentity(storage, identity);
    set({
      hostId: identity.hostId,
      hostName: identity.hostName,
      deviceId: identity.deviceId,
      layout: readLayout(storage, identity.hostId),
    });
  }

  /** The PC answered the sign-in with ok=false: forget this PC's identity so the pairing screen shows. */
  function onRejected({ hostId }) {
    const forgotten = readIdentity(storage)?.hostId ?? state().hostId ?? hostId ?? null;
    cancelLayoutFallback();
    clearIdentity(storage);
    if (forgotten) clearLayout(storage, forgotten);
    watchCounts.clear();
    artwork.clear();
    artworkPending.clear();
    iconCache.clear();
    set({ ...initialState(), connection: "failed", error: t("pair.unknownDevice") });
  }

  function onReady({ identity, hostName, scopes }) {
    const name = hostName || identity.hostName;
    writeIdentity(storage, { ...identity, hostName: name });
    layoutRevision = -1;
    layoutLive = false;
    set({
      hostId: identity.hostId,
      hostName: name,
      deviceId: identity.deviceId,
      scopes: [...scopes],
      error: null,
    });
    startLayoutFallback();
    for (const key of watchCounts.keys()) sendWatch(key);
    sendWatch("config");
  }

  function onEvent(event) {
    if (event.usage) set({ usage: event.usage });
    else if (event.system) set({ system: event.system });
    else if (event.macroList) set({ macros: event.macroList });
    else if (event.media) set({ media: event.media, mediaReceivedAtMs: clock.now() });
    else if (event.hostConfig) acceptLayout(event.hostConfig);
  }

  connection.on((event) => {
    switch (event.type) {
      case "status":
        onStatus(event);
        break;
      case "paired":
        onPaired(event);
        break;
      case "ready":
        onReady(event);
        break;
      case "rejected":
        onRejected(event);
        break;
      case "event":
        onEvent(event.event);
        break;
      case "rtt":
        set({ rttMs: event.rttMs });
        break;
      default:
        break;
    }
  });

  function waitForOutcome() {
    return new Promise((resolve) => {
      const stop = connection.on((event) => {
        if (event.type !== "status") return;
        if (event.status === "ready") {
          stop();
          resolve({ ok: true, message: null });
        } else if (event.status === "failed") {
          stop();
          resolve({ ok: false, message: event.error || "Pairing failed." });
        } else if (event.status === "idle") {
          stop();
          resolve({ ok: false, message: "Pairing was cancelled." });
        }
      });
    });
  }

  async function pairFromLink(input) {
    const token = parsePairingInput(input);
    if (!token) {
      set({ connection: "failed", error: BAD_PAIRING_LINK });
      return { ok: false, message: BAD_PAIRING_LINK };
    }
    const outcome = waitForOutcome();
    connection.pair(token, deviceName());
    return outcome;
  }

  async function connect() {
    const status = connection.getStatus().status;
    if (status === "ready" || status === "connecting" || status === "pairing" || status === "pending") {
      return { ok: true, message: null };
    }
    if (status === "reconnecting" || status === "offline") {
      connection.retryNow();
      return { ok: true, message: null };
    }
    const identity = readIdentity(storage);
    if (!identity) return { ok: false, message: "This browser is not paired with a PC yet." };
    connection.connectPaired(identity);
    return { ok: true, message: null };
  }

  async function forget() {
    const hostId = state().hostId ?? readIdentity(storage)?.hostId ?? null;
    connection.close();
    cancelLayoutFallback();
    clearIdentity(storage);
    if (hostId) clearLayout(storage, hostId);
    watchCounts.clear();
    artwork.clear();
    artworkPending.clear();
    iconCache.clear();
    try {
      await keys.forget();
    } catch {
      // The key may already be gone; the identity is forgotten either way.
    }
    set(initialState());
    return { ok: true, message: null };
  }

  async function watch(stream) {
    const key = streamKey(stream);
    if (!key || key === "config") return;
    const count = (watchCounts.get(key) ?? 0) + 1;
    watchCounts.set(key, count);
    if (count === 1 && isReady()) sendWatch(key);
  }

  async function unwatch(stream) {
    const key = streamKey(stream);
    if (!key || key === "config" || !watchCounts.has(key)) return;
    const count = watchCounts.get(key) - 1;
    if (count > 0) {
      watchCounts.set(key, count);
      return;
    }
    watchCounts.delete(key);
    const cleared = { [key]: null, watchErrors: withoutKey(state().watchErrors, key) };
    if (key === "media") cleared.mediaReceivedAtMs = null;
    set(cleared);
    if (isReady()) connection.request({ unwatch: { stream: STREAM_NAMES[key] } });
  }

  function lockProviders(ids, untilMs) {
    const locks = { ...state().usageRefreshLocks };
    for (const id of ids) locks[id] = untilMs;
    set({ usageRefreshLocks: locks });
  }

  async function refreshUsage(providerIds = []) {
    if (!isReady()) return { ok: false, message: requestErrorText("NOT_CONNECTED") };
    const ids = providerIds.length ? [...providerIds] : [""];
    lockProviders(ids, clock.now() + PROVIDER_COOLDOWN_MS);
    const results = await Promise.all(
      ids.map((id) =>
        connection.request({ refreshUsage: { providerId: id } }).then((result) => {
          if (!result.ok && result.code === "RATE_LIMITED") {
            const seconds = parseRetryAfterSeconds(result.message) ?? 60;
            lockProviders([id], clock.now() + seconds * 1000);
          }
          return result;
        }),
      ),
    );
    const failed = results.find((result) => !result.ok);
    return failed ? { ok: false, message: failed.message } : { ok: true, message: null };
  }

  async function runMacro(macroId, confirmAcknowledged = false) {
    const result = await connection.request({
      runMacro: { macroId, confirmAcknowledged: confirmAcknowledged === true },
    });
    if (!result.ok) return { ok: false, message: result.message, runId: null };
    return { ok: true, message: null, runId: result.response.runAck?.runId ?? "" };
  }

  async function mediaControl(request) {
    const body = { ...request };
    if (!body.playerId) {
      const active = state().media?.activePlayerId;
      if (active) body.playerId = active;
    }
    const result = await connection.request({ mediaControl: body });
    return result.ok ? { ok: true, message: null } : { ok: false, message: result.message };
  }

  /** Asks the PC to power off, sleep or restart. The PC enforces scope 6; a refusal comes back as a message. */
  async function systemPower(action) {
    const result = await connection.request({ systemPower: { action } });
    return result.ok ? { ok: true, message: null } : { ok: false, message: result.message };
  }

  function setVolume(percent) {
    const number = Number(percent);
    const clamped = Number.isFinite(number) ? Math.min(100, Math.max(0, number)) : 0;
    return mediaControl({ action: "MEDIA_ACTION_SET_VOLUME", volume: clamped / 100 });
  }

  function setMute(muted) {
    return mediaControl({ action: "MEDIA_ACTION_SET_MUTE", flag: muted === true });
  }

  async function getMediaArtwork(artworkId) {
    if (!artworkId) return null;
    if (artwork.has(artworkId)) {
      const hit = artwork.get(artworkId);
      rememberArtwork(artwork, artworkId, hit);
      return hit;
    }
    if (artworkPending.has(artworkId)) return artworkPending.get(artworkId);
    if (!isReady()) return null;
    const pending = connection.request({ getMediaArtwork: { artworkId } }).then((result) => {
      artworkPending.delete(artworkId);
      const item = result.ok ? result.response.mediaArtwork : null;
      if (!item || !item.data || item.data.length === 0) return null;
      const value = { mime: item.mimeType, data: item.data };
      rememberArtwork(artwork, artworkId, value);
      return value;
    });
    artworkPending.set(artworkId, pending);
    return pending;
  }

  /** The site icon for a macro, or null. Cached per icon hash, so a changed icon is asked for again. */
  async function getMacroIcon(macroId, iconHash = "") {
    if (!macroId || !iconHash || !isReady()) return null;
    const key = macroId + "\n" + iconHash;
    if (iconCache.has(key)) return iconCache.get(key);
    const result = await connection.request({ getMacroIcon: { macroId } });
    const icon = result.ok ? result.response.macroIcon : null;
    if (!icon || !icon.data || icon.data.length === 0) return null;
    const value = { mime: icon.mimeType, data: icon.data };
    iconCache.set(key, value);
    return value;
  }

  function sendInput(inputEvent) {
    return connection.sendInput(inputEvent);
  }

  function init() {
    if (initialised) return;
    initialised = true;
    const hash = location?.hash ?? "";
    if (/(?:^#|&)pair=/.test(hash)) {
      // Take the token out of the address bar before anything else can read it.
      history?.replaceState?.(history.state ?? null, "", `${location.pathname}${location.search ?? ""}`);
      pairFromLink(hash);
    } else {
      const identity = readIdentity(storage);
      if (identity) {
        set({
          hostId: identity.hostId,
          hostName: identity.hostName,
          deviceId: identity.deviceId,
          layout: readLayout(storage, identity.hostId),
        });
        connection.connectPaired(identity);
      }
    }
    eventTarget.addEventListener?.("online", () => connection.retryNow());
  }

  return {
    getState: state,
    subscribe: (listener) => box.subscribe(listener),
    init,
    pairFromLink,
    connect,
    forget,
    watch,
    unwatch,
    refreshUsage,
    runMacro,
    mediaControl,
    setVolume,
    setMute,
    systemPower,
    getMediaArtwork,
    getMacroIcon,
    sendInput,
  };
}

/** The app's store. Call `store.init()` once at boot. */
export const store = createStore();
