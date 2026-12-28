// The last media, system, usage and AI chats news the PC sent, kept while their streams are not watched. The store forgets
// a stream nobody watches, so without this the Deck and the Music page would flash empty when you go between them.
// One is made in the shell and given to both pages. Tested in web/test/deck/kept.test.js.
// The graph keeps the last 60 CPU and GPU loads and the network's down and up rates (Mbit/s), one per new system news, so the
// PC page's graphs are there when it opens.

import { mbitOf } from '../pc/network-model.js';

const NAMES = ['media', 'system', 'usage', 'chats'];
const GRAPH_LENGTH = 60;

/** `store` is the app store: getState() and subscribe(fn). The object returned changes in place.
 *  `mediaEnd` is null while the PC is heard about media, else the moment that stopped. */
export function createKept(store, { now = () => Date.now(), setTimer = (fn, ms) => globalThis.setTimeout(fn, ms), clearTimer = (id) => globalThis.clearTimeout(id) } = {}) {
  const kept = { media: null, mediaAt: null, mediaEnd: null, system: null, usage: null, chats: null, graph: emptyGraph() };
  let deviceSeen;
  let stale;   // the media the store held when the PC was last not heard
  let graphed = null;   // the system news the graph has taken in
  let lastChats = null;       // the chats the store held at the last change
  let down = false;           // the connection was not ready since the last list: the next watch starts again
  let hold = null;            // an empty list that waits: { list, timer }
  function onStore() {
    const s = store.getState();
    if (s.deviceId !== deviceSeen) {
      // another PC, or the same one after "Forget this PC": nothing of the old one stays
      deviceSeen = s.deviceId;
      for (const name of NAMES) kept[name] = null;
      kept.mediaAt = null;
      kept.graph = emptyGraph();
      graphed = null;
      lastChats = null;
      clearHold();
    }
    for (const name of NAMES) if (s[name] && name !== 'chats') kept[name] = s[name];
    if (s.connection !== 'ready') down = true;
    chatsIn(s);
    lastChats = s.chats ?? null;
    if (s.system && s.system !== graphed) {
      graphed = s.system;
      pushPoint(kept.graph.cpu, s.system.cpuUsagePercent);
      pushPoint(kept.graph.gpu, s.system.gpuUsagePercent);
      pushPoint(kept.graph.down, mbitOf(s.system.netRxBytesPerSec));
      pushPoint(kept.graph.up, mbitOf(s.system.netTxBytesPerSec));
    }
    if (s.media && s.mediaReceivedAtMs != null) kept.mediaAt = s.mediaReceivedAtMs;
    // Heard again only with new news: right after a reconnect the store still holds the old one.
    if (!s.media || s.connection !== 'ready') {
      stale = s.media;
      if (kept.mediaEnd === null) kept.mediaEnd = now();
    } else if (s.media !== stale) kept.mediaEnd = null;
  }
  // The chats: what the PC sent is kept, and gone when the PC no longer gives the chats right (the store then has none).
  // The first list of a watch (the store had no chats, or the connection was not ready) may be empty before the PC has
  // read its chats: an empty list that replaces known ones counts only if it is still the last one 1.5 s later.
  function clearHold() {
    if (hold) clearTimer(hold.timer);
    hold = null;
  }
  function chatsIn(s) {
    if (s.chatsRight === 'missing' || s.chatsRight === 'older') {
      clearHold();
      kept.chats = null;
      return;
    }
    if (!s.chats || s.chats === lastChats) return;
    const fresh = lastChats === null || down;
    down = false;
    const empty = !(s.chats.chats?.length);
    if (empty && fresh && kept.chats?.chats?.length) {
      clearHold();
      const pending = { list: s.chats, timer: null, at: now() + HOLD_MS };
      pending.timer = setTimer(() => {
        if (hold === pending) { hold = null; kept.chats = pending.list; }
      }, HOLD_MS);
      hold = pending;
      return;
    }
    clearHold();
    kept.chats = s.chats;
  }
  // how long an empty list still waits to count, or null: the screens are woken for it (deck/chats-watch.js)
  kept.holdLeftMs = () => (hold ? Math.max(0, hold.at - now()) : null);
  store.subscribe(onStore);
  onStore();
  return kept;
}

const HOLD_MS = 1500;

const emptyGraph = () => ({ cpu: [], gpu: [], down: [], up: [] });

// a load that is not known is a gap in the graph (null), not a repeat of the last one
function pushPoint(points, value) {
  points.push(Number.isFinite(value) ? value : null);
  if (points.length > GRAPH_LENGTH) points.shift();
}
