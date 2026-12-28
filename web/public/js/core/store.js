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
// - pairing, pairName, connectWord: the page for connecting reads these (join/model.js); never a PC sentence

import { createConnection } from "./connection.js";
import { deviceKeys } from "./keys.js";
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
import { shownAlerts } from "../deck/alert-words.js";
import { alertsWithAsks } from "../deck/ask-alert.js";

export { initialState, STREAM_NAMES };

const PROVIDER_COOLDOWN_MS = 60000;
const ARTWORK_CACHE_SIZE = 16;
// a voice picture whose question failed is asked again after this long
const VOICE_PICTURE_RETRY_MS = 60_000;
const NO_RETRY_CODES = new Set(["LOST", "NOT_CONNECTED", "TIMEOUT"]);
const BAD_PAIRING_LINK = "That does not look like a DrawerDeck pairing link.";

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
/** The name a device has for its PC: `pairName` (the name it paired with) when there is one, else what `computed()` gives. */
export function ownNameOf(pairName, computed) {
  return String(pairName || (typeof computed === "function" ? computed() : "") || "").trim();
}

export function createStore(deps = {}) {
  const clock = deps.clock ?? defaultClock;
  const storage = deps.storage ?? browserStorage();
  const keys = deps.keys ?? deviceKeys;
  // this device's own clock for the timers: the PC's countdown is counted from the moment a list came, not the device's time
  const perfNow = deps.perfNow ?? (() => globalThis.performance.now());
  const location = deps.location ?? globalThis.location;
  const history = deps.history ?? globalThis.history;
  const eventTarget = deps.eventTarget ?? globalThis;
  // the model the browser gives on request (Chrome on Android): it is asked once, and used when it has come
  let model = "";
  const nav = globalThis.navigator;
  if (!deps.deviceName && typeof nav?.userAgentData?.getHighEntropyValues === "function") {
    nav.userAgentData.getHighEntropyValues(["model"]).then(
      (values) => { model = String(values?.model ?? ""); },
      () => {},
    );
  }
  const deviceName =
    deps.deviceName ??
    (() => browserDeviceName(nav?.userAgent, stableDeviceSuffix(storage), {
      model,
      touchPoints: nav?.maxTouchPoints ?? 0,
      coarse: Boolean(globalThis.matchMedia?.("(pointer: coarse)").matches),
    }));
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
  // the people's pictures (GetVoicePicture) by wire id: a picture that came is kept; a question that failed is asked again after 60 s
  const voicePictures = new Map();
  const voicePicturePending = new Map();
  const voicePictureFailed = new Map();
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
    set({ layout, chatPrograms: config.chatPrograms ?? [] });
    const hostId = state().hostId;
    if (hostId) writeLayout(storage, hostId, layout);
  }

  // A PC without the chats right (PERMISSION_DENIED) or without the chats stream (INVALID_ARGUMENT) gets no second
  // Watch on the same connection: its answer does not change until the next connection.
  const chatsRefused = () => state().chatsRight === "missing" || state().chatsRight === "older";

  function sendWatch(key) {
    if (key === "chats" && chatsRefused()) return;
    connection.request({ watch: { stream: STREAM_NAMES[key] } }).then((result) => {
      const errors = state().watchErrors;
      if (key === "chats" && !NO_RETRY_CODES.has(result.code)) {
        // a PC that does not give the chats any more sends none: what was kept of them is no longer shown
        if (result.ok) set({ chatsRight: "given" });
        else set({ chatsRight: result.code === "PERMISSION_DENIED" ? "missing" : "older", chats: null });
      }
      if (result.ok) {
        if (errors[key] !== undefined) set({ watchErrors: withoutKey(errors, key) });
        return;
      }
      if (!NO_RETRY_CODES.has(result.code) && key !== "chats") {
        set({ watchErrors: { ...errors, [key]: result.message } });
      }
      // A PC without the layout stream refuses it: show the default pages at once.
      if (key === "config" && !layoutLive) {
        cancelLayoutFallback();
        set({ layout: DEFAULT_LAYOUT });
      }
    });
  }

  /** Looks for the known PC, if there is one. It ends a search that already runs; a ready connection is left alone. */
  function lookForPc() {
    const identity = readIdentity(storage);
    // A PC that ended the link with Disconnect is connected again only by "Connect again" or a load of the page.
    if (identity && !isReady() && !connection.getStatus().disconnectedOnPc) connection.connectPaired(identity);
  }

  function onStatus({ status, error, reason }) {
    if (status === "idle") cancelLayoutFallback();
    // a pairing ends with its outcome: ready, failed or idle (cancelled)
    const ends = status === "ready" || status === "failed" || status === "idle";
    const pairingFailed = status === "failed" && state().pairing;
    // looking for the PC keeps the word, so that the page that says why stays until the PC answers
    let { connectWord } = state();
    if (status === "failed") connectWord = reason ?? null;
    else if (status === "ready" || status === "idle") connectWord = null;
    set({
      connection: status,
      error: status === "ready" ? null : (error ?? null),
      connectWord,
      ...(ends ? { pairing: false } : {}),
    });
    if (pairingFailed) lookForPc();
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
    voicePictures.clear();
    voicePicturePending.clear();
    voicePictureFailed.clear();
    iconCache.clear();
    set({ ...initialState(), connection: "failed", error: t("pair.unknownDevice"), connectWord: "removed" });
  }

  function onReady({ identity, hostName, scopes, serverTimeMs }) {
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
      // the PC's last news can be hours old: its times are read on the PC's clock, not this phone's
      pcClockOffsetMs: serverTimeMs > 0 ? serverTimeMs - clock.now() : 0,
    });
    lastToken = null;
    startLayoutFallback();
    set({ chatsRight: null, chatAsks: null, chatAsksAt: null, alerts: alertsState(state().pcAlerts, null) });   // the asks of the last connection are not answered from the list
    for (const key of watchCounts.keys()) sendWatch(key);
    sendWatch("config");
  }

  // The alerts to show: the PC's alerts, with a waiting ask's own alert while an ask waits (deck/ask-alert.js).
  const alertsState = (pcAlerts, chatAsks) => {
    const list = alertsWithAsks(pcAlerts, chatAsks);
    return list ? { alerts: list } : null;
  };

  function onEvent(event) {
    if (event.usage) set({ usage: event.usage });
    else if (event.system) set({ system: event.system });
    else if (event.macroList) set({ macros: event.macroList });
    else if (event.media) set({ media: event.media, mediaReceivedAtMs: clock.now() });
    else if (event.chatList) set({ chats: event.chatList });
    else if (event.timerList) set({ timers: event.timerList, timersAt: perfNow() });
    else if (event.alertList) {   // what says nothing is left out
      const pcAlerts = shownAlerts(event.alertList.alerts);
      set({ pcAlerts, alerts: alertsState(pcAlerts, state().chatAsks) });
    } else if (event.chatAsks) set({ chatAsks: event.chatAsks, chatAsksAt: perfNow(), alerts: alertsState(state().pcAlerts, event.chatAsks) });
    else if (event.micLevel) {
      // a level comes ten times a second and is read on the Deck's own timer: only a level that turns known or unknown is news
      const was = typeof state().micLevel?.level === "number", is = typeof event.micLevel.level === "number";
      if (was === is) box.quiet({ micLevel: event.micLevel });
      else set({ micLevel: event.micLevel });
    }
    else if (event.speedTest) set({ speedTest: event.speedTest });
    else if (event.onAir) set({ onAir: event.onAir });
    else if (event.network) set({ network: event.network });
    else if (event.voice) set({ voice: event.voice });
    else if (event.front) set({ front: event.front });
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

  // The code of the last link, kept in memory only: "ask again" sends it once more. Never stored.
  let lastToken = null;

  function startPairing(token) {
    lastToken = token;
    set({ pairing: true, pairName: deviceName(), connectWord: null });
    const outcome = waitForOutcome();
    connection.pair(token, state().pairName);
    return outcome;
  }

  async function pairFromLink(input) {
    const token = parsePairingInput(input);
    if (!token) {
      // with a known PC the connection says how the search for it goes, not how the link went
      const failed = readIdentity(storage) ? {} : { connection: "failed" };
      set({ ...failed, error: BAD_PAIRING_LINK, connectWord: "bad-link", pairing: false });
      lookForPc();
      return { ok: false, message: BAD_PAIRING_LINK };
    }
    return startPairing(token);
  }

  /** Sends the code of the last link once more. Does nothing when there is none. */
  async function askAgain() {
    if (!lastToken) return { ok: false, message: null };
    return startPairing(lastToken);
  }

  /** The page for connecting was left: what it said is old news. */
  function dropConnectWord() {
    set({ connectWord: null });
  }

  /**
   * Ends the pairing that waits. The PC takes its question away when the socket closes. A PC that is known is looked
   * for again, since "Connect again" keeps it.
   */
  function cancelPairing() {
    lastToken = null;
    connection.close();
    set({ pairing: false, connectWord: null });
    lookForPc();
    return { ok: true, message: null };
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
    set({ connectWord: null });
    connection.connectPaired(identity);
    return { ok: true, message: null };
  }

  async function forget() {
    lastToken = null;
    const hostId = state().hostId ?? readIdentity(storage)?.hostId ?? null;
    connection.close();
    cancelLayoutFallback();
    clearIdentity(storage);
    if (hostId) clearLayout(storage, hostId);
    watchCounts.clear();
    artwork.clear();
    artworkPending.clear();
    voicePictures.clear();
    voicePicturePending.clear();
    voicePictureFailed.clear();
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
    if (key === "timers") cleared.timersAt = null;
    if (key === "chatAsks") { cleared.chatAsksAt = null; cleared.alerts = alertsState(state().pcAlerts, null); }
    if (key === "alerts") { cleared.pcAlerts = null; cleared.alerts = alertsState(null, state().chatAsks); }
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

  // `fromStep` starts a button of several steps at that step (counted from 1); 0 or 1 is the first step. A refusal says its
  // code too: NOT_READY means a step cannot work and nothing ran.
  // `asked` is the question the person saw and confirmed, word for word ("" when none was asked): the PC refuses when it is not the
  // question now ("It changed meanwhile. Look again.").
  async function runMacro(macroId, confirmAcknowledged = false, fromStep = 0, asked = "") {
    const result = await connection.request({
      runMacro: { macroId, confirmAcknowledged: confirmAcknowledged === true, fromStep: Math.max(0, Math.trunc(Number(fromStep)) || 0), asked: String(asked ?? "") },
    });
    if (!result.ok) return { ok: false, message: result.message, runId: null, code: result.code };
    return { ok: true, message: null, runId: result.response.runAck?.runId ?? "" };
  }

  // of these the page needs only whether the PC did it, and the code when it did not
  async function ask(body, opts) {
    const result = await connection.request(body, opts);
    return result.ok ? { ok: true, code: null } : { ok: false, code: result.code };
  }
  // the keys of a talk tile: the PC's own words come with a refusal, for the tile to show
  async function askKeys(body) {
    const result = await connection.request(body);
    return result.ok ? { ok: true, code: null, message: null } : { ok: false, code: result.code, message: result.message ?? null };
  }
  /** Ends the running script of a button. */
  const stopMacro = (macroId) => ask({ stopMacro: { macroId } });
  /** Presses the keys of a button that holds them; with `again` it only keeps them down. */
  const holdKeys = (macroId, again = false) => askKeys({ holdKeys: { macroId, again: again === true } });
  /** Lets go of the keys (a talk tile's mic) of this connection; `keep` leaves the mic open until the next tap. */
  const releaseKeys = (macroId, keep = false) => askKeys({ releaseKeys: { macroId, keep: keep === true } });

  // Levels (a wheel or a slider, one of a few). A value that is not finite is never sent; the rest is clamped as the PC
  // clamps it. The PC refuses a level that cannot be read or moved with a code (NOT_PLAYING, NOT_THERE, ...).
  const refused = () => Promise.resolve({ ok: false, code: "INTERNAL" });
  const setLevel = (macroId, value) => {
    const number = Number(value);
    if (!Number.isFinite(number)) return refused();
    return ask({ setLevel: { macroId, value: Math.min(1, Math.max(0, number)) } });
  };
  /** Presses the keys of a wheel of keys: whole steps, a minus is left, at most 20 at a time. */
  const turnKeys = (macroId, steps) => {
    const number = Math.trunc(Number(steps));
    if (!Number.isFinite(number)) return refused();
    return ask({ turnKeys: { macroId, steps: Math.min(20, Math.max(-20, number)) } });
  };
  const choose = (macroId, choice) => ask({ choose: { macroId, choice: Number(choice) } });
  // Opens the page of an info tile on the PC (GitHub's page for a GitHub tile): an Ack when it was opened, else the PC's words.
  const openInfo = (macroId) => askKeys({ openInfo: { macroId } });
  // A row of a button of another program (OBS, Docker, Steam): the PC runs it or refuses with its words. `confirmed` answers its question.
  // `asked`: the row's question as the person confirmed it; `can`: what the row offered when it was tapped (RowCan name, or "")
  const runRow = (macroId, rowId, confirmed = false, asked = "", can = "") => askKeys({ runRow: { macroId, rowId, confirmAcknowledged: confirmed === true, asked: String(asked ?? ""), can: can || "ROW_CAN_NONE" } });
  // The timer tile: the PC starts it for a length (1 second to 24 hours) and a name it cleans; stopping rests it.
  const setTimer = (macroId, name, lengthMs) => ask({ setTimer: { macroId, name: String(name ?? ""), lengthMs: Math.round(Number(lengthMs)) } });
  const stopTimer = (macroId) => ask({ stopTimer: { macroId } });
  // Takes alerts that do not wait (no ids: every one that does not wait). A waiting alert is never taken by a tap.
  const clearAlerts = (ids = []) => ask({ clearAlerts: { ids: [...ids] } });
  // Answers an ask of an AI chat once: `answer` is { allow: {} }, { deny: {} } or { answers: { answers: [...] } }. The PC checks
  // it again; a refusal comes back as its code (ASK_GONE, PERMISSION_DENIED, INVALID_ARGUMENT). Nothing is sent when not ready.
  // `opts.timeoutMs` gives the PC longer for an answer of OpenCode (20 s; the connection's 15 s otherwise)
  const answerChat = (askId, answer, opts) => ask({ answerChat: { askId: String(askId), ...answer } }, opts);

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
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Starts a speed test on the PC (the PC runs one at a time; a test that runs already is joined). Needs SCOPE_MACROS_RUN and
   *  a watch of the speed test. A refusal comes back as its code and message. */
  async function startSpeedTest() {
    const result = await connection.request({ startSpeedTest: {} });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Joins the Discord voice channel with this id (an id of the Voice's channels). Needs SCOPE_MACROS_RUN and a device on Discord's own list. */
  async function joinVoice(channelId) {
    const result = await connection.request({ joinVoice: { channelId: String(channelId) } });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Mutes or deafens the person's Discord, or leaves its channel; a field left out stays as it is. `show` brings Discord to the
   *  front on the PC, and opens it when it is closed. Needs SCOPE_MACROS_RUN and a device on Discord's own list. */
  async function setVoice({ muted, deafened, leave = false, show = false, micLevel, soundLevel, pushToTalk } = {}) {
    const change = { leave: leave === true };
    if (show === true) change.show = true;
    if (typeof muted === "boolean") change.muted = muted;
    if (typeof deafened === "boolean") change.deafened = deafened;
    if (Number.isFinite(micLevel)) change.micLevel = micLevel;
    if (Number.isFinite(soundLevel)) change.soundLevel = soundLevel;
    if (typeof pushToTalk === "boolean") change.pushToTalk = pushToTalk;
    const result = await connection.request({ setVoice: change });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Sets one person's volume (0 to 200, 100 normal) or mutes them for this PC only (`hushed`); a field left out stays as it is. */
  async function setVoicePerson({ person, volume, hushed } = {}) {
    const change = { person: String(person) };
    if (Number.isFinite(volume)) change.volume = volume;
    if (typeof hushed === "boolean") change.hushed = hushed;
    const result = await connection.request({ setVoicePerson: change });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Stops the speed test that runs on the PC, whichever device started it. */
  async function stopSpeedTest() {
    const result = await connection.request({ stopSpeedTest: {} });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** Mutes or unmutes the PC's mic, as its mic button does. Needs SCOPE_MACROS_RUN. */
  async function muteMic(muted) {
    const result = await connection.request({ muteMic: { muted: muted === true } });
    return result.ok ? { ok: true, message: null, code: null } : { ok: false, message: result.message, code: result.code };
  }

  /** The name this device has for the PC: the one it paired with, else the browser's own name now (read when asked, so a
   *  better name that comes later is used by the next sheet). Empty when neither is known. */
  const ownDeviceName = () => ownNameOf(state().pairName, deviceName);

  /** Asks the PC to open its window at the place (PC_PLACE_CHATS_ANSWER: Connections, with the chat that waits). Changes
   *  nothing. Needs the chats right; a PC without a window, or an older PC, refuses, and the refusal comes back as its code. */
  async function showOnPc(place = "PC_PLACE_CHATS_ANSWER") {
    const result = await connection.request({ showOnPc: { place } });
    return result.ok ? { ok: true, code: null, message: null } : { ok: false, code: result.code, message: result.message ?? null };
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

  /** The picture of a person in the voice channel ({ mime, data }), or null. Asked once while it waits; a picture that came is kept. */
  async function getVoicePicture(picture) {
    if (!picture) return null;
    if (voicePictures.has(picture)) return voicePictures.get(picture);
    if (voicePicturePending.has(picture)) return voicePicturePending.get(picture);
    if (voicePictureFailed.has(picture) && Date.now() - voicePictureFailed.get(picture) < VOICE_PICTURE_RETRY_MS) return null;
    if (!isReady()) return null;
    const pending = connection.request({ getVoicePicture: { picture } }).then((result) => {
      voicePicturePending.delete(picture);
      const item = result.ok ? result.response.voicePicture : null;
      const value = item && item.data && item.data.length > 0 ? { mime: item.mime, data: item.data } : null;
      if (value) voicePictures.set(picture, value);
      else voicePictureFailed.set(picture, Date.now());
      return value;
    });
    voicePicturePending.set(picture, pending);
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
    // the known PC is in the state also while a link is tried: it is only replaced when the new one is allowed
    const identity = readIdentity(storage);
    if (identity) {
      set({
        hostId: identity.hostId,
        hostName: identity.hostName,
        deviceId: identity.deviceId,
        layout: readLayout(storage, identity.hostId),
      });
    }
    if (/(?:^#|&)pair=/.test(hash)) {
      // Take the token out of the address bar before anything else can read it.
      history?.replaceState?.(history.state ?? null, "", `${location.pathname}${location.search ?? ""}`);
      pairFromLink(hash);
    } else if (identity) {
      connection.connectPaired(identity);
    }
    eventTarget.addEventListener?.("online", () => connection.retryNow());
  }

  return {
    getState: state,
    subscribe: (listener) => box.subscribe(listener),
    init,
    pairFromLink,
    askAgain,
    cancelPairing,
    dropConnectWord,
    connect,
    forget,
    watch,
    unwatch,
    refreshUsage,
    runMacro,
    stopMacro,
    holdKeys,
    releaseKeys,
    setLevel,
    turnKeys,
    choose,
    openInfo,
    runRow,
    setTimer,
    stopTimer,
    clearAlerts,
    answerChat,
    mediaControl,
    setVolume,
    setMute,
    systemPower,
    startSpeedTest,
    stopSpeedTest,
    muteMic,
    joinVoice,
    setVoice,
    setVoicePerson,
    showOnPc,
    ownDeviceName,
    getMediaArtwork,
    getVoicePicture,
    getMacroIcon,
    sendInput,
  };
}

/** The app's store. Call `store.init()` once at boot. */
export const store = createStore();
