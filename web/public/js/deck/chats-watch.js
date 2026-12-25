// What watches the AI chats and says when they change. The stream is watched only while a page that shows them is on
// screen (the Deck's strip and side column, the PC page): `use(owner, on)` says which. While one is, a list that has a
// chat starting to ask or done vibrates (deck/chats-model.js). The first list after a page is opened, or after the
// connection is back, is the baseline and never vibrates. The lists themselves are kept by deck/kept.js: `views()` reads
// them, dimmed while the PC is away. Nothing about a chat is logged or stored here.
import { createAlerts, chatViews, nextTextChangeMs } from './chats-model.js';

// The PC said the chats right is not given (or it has no such stream): nothing of the chats is shown.
const gone = (s) => s.chatsRight === 'missing' || s.chatsRight === 'older';

// The PC sends the list as it is when a watch starts: first what it has at hand (maybe nothing), then the chats it has
// read. Its first read counts as the state the page opened with, so the lists of these first seconds are the baseline.
const BASELINE_MS = 2500;

/**
 * `store`: state, subscribe, watch, unwatch. `kept`: the kept news (deck/kept.js) with `chats`. `vibrate(pattern)` is the
 * one way a page vibrates. `now()` is this phone's clock; the PC's clock is the store's pcClockOffsetMs added to it.
 */
export function createChats({ store, kept, vibrate, now = () => Date.now() }) {
  const owners = new Set();
  const alerts = createAlerts();
  let lastSeen = null;    // the ChatList object the alerts have taken in
  let baselineUntil = 0;  // lists before this moment only set the baseline
  let baselinePending = false;   // the connection is gone: the next one starts a baseline

  function onStore() {
    const s = store.getState();
    // a connection that is not ready takes no news: the next list after it is the baseline again
    if (s.connection !== 'ready') {
      alerts.reset();
      baselinePending = true;
      lastSeen = s.chats ?? null;
      return;
    }
    if (baselinePending) {
      baselinePending = false;
      baselineUntil = now() + BASELINE_MS;
    }
    if (!s.chats || s.chats === lastSeen) return;
    lastSeen = s.chats;
    if (owners.size === 0) return;   // no page on screen: the list is not seen, so nothing vibrates for it
    const pattern = alerts.update(chatViews(s.chats, { pcNow: now() + (s.pcClockOffsetMs ?? 0), online: true }));
    if (pattern !== null && now() >= baselineUntil) vibrate(pattern);
  }

  const unsubscribe = store.subscribe(onStore);

  return {
    /** A page that shows the chats is on screen (`on`) or has gone (not). */
    use(owner, on) {
      const was = owners.size > 0;
      if (on) owners.add(owner); else owners.delete(owner);
      const want = owners.size > 0;
      if (want === was) return;
      alerts.reset();
      lastSeen = null;
      if (want) baselineUntil = now() + BASELINE_MS;
      if (want) store.watch('chats');
      else store.unwatch('chats');
    },
    /** The last known chats as views, for the screen; dimmed while the PC is away. */
    views() {
      const s = store.getState();
      if (gone(s)) return [];
      const pcNow = now() + (s.pcClockOffsetMs ?? 0);
      return chatViews(kept.chats, { pcNow, online: s.connection === 'ready' });
    },
    /** Milliseconds until a shown time changes its words, or a held empty list counts; the screens set their timer by it. */
    nextChangeMs() {
      const s = store.getState();
      if (gone(s)) return null;
      // the shown time's next minute, or the end of an empty list's hold, whichever comes first
      const waits = [nextTextChangeMs(kept.chats, now() + (s.pcClockOffsetMs ?? 0)), kept.holdLeftMs?.() ?? null].filter((ms) => ms !== null);
      return waits.length ? Math.min(...waits) : null;
    },
    /** What the PC said to the chats stream: given, missing (the right is off), older (no such stream) or null. */
    right() {
      return store.getState().chatsRight ?? null;
    },
    destroy() {
      unsubscribe?.();
      owners.clear();
    },
  };
}
