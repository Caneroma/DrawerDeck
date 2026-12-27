// A waiting ask is an alert by itself. While an ask waits, a waiting alert of its source stands in the alerts, made on the
// page (the PC's chat alert may lag behind the hook's question). Such an alert has no id from the PC: ASK_ALERT_ID. When the
// PC's own waiting alert of the same program is there too, only the ask's is shown. Several asks of one source are one
// alert, from the oldest one's time. Once no ask waits, the PC's alerts are as they were. Tested in
// web/test/deck/ask-alert.test.js; the store keeps the result (core/store.js).
import { pendingAsks } from './answer-model.js';
import { isChatAlert } from './alert-words.js';
import { programOf } from './chats-model.js';

/** The id of an alert the page makes for an ask. The PC's alerts count from 1, so 0 is never one of theirs. */
export const ASK_ALERT_ID = 0;

/**
 * The alerts to show: `pcAlerts` the PC's list (or null), `chatAsks` the ChatAskList (or null). Returns the list to keep as
 * the alerts, or null when there is neither.
 */
export function alertsWithAsks(pcAlerts, chatAsks) {
  const waiting = pendingAsks(chatAsks);
  if (waiting.length === 0) return pcAlerts;
  // one alert for each source, from the oldest of its asks
  const bySource = new Map();
  for (const ask of waiting) {
    const source = ask.source || 'Claude';
    const since = Number(ask.sinceMs ?? 0);
    bySource.set(source, bySource.has(source) ? Math.min(bySource.get(source), since) : since);
  }
  const names = new Set([...bySource.keys()].map((source) => programOf(source).name));
  const fromAsks = [...bySource].map(([source, sinceMs]) => ({ id: ASK_ALERT_ID, source, what: 'waits', name: '', needsYou: true, sinceMs }));
  const others = (pcAlerts ?? []).filter((alert) => !(alert.needsYou && isChatAlert(alert) && names.has(programOf(alert.source).name)));
  return [...fromAsks, ...others];
}
