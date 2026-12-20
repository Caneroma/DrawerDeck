// Run feedback for the Macros page. Pure: the page passes in the runs from the store, its own
// record of when it first saw each finished run, and its clock. Tested in
// web/test/pages/macros-runs.test.js. The PC clock is never compared with this device's clock:
// feedback times are the times this page saw a result.

export const NOTICE_MS = 15_000;
export const FEEDBACK_MS = 15_000;

const FINAL = new Set(['MACRO_RUN_STATE_SUCCEEDED', 'MACRO_RUN_STATE_FAILED', 'MACRO_RUN_STATE_TIMED_OUT']);

const isFinal = (run) => FINAL.has(run.state);

/**
 * Records when this page first saw each finished run. `baseline` marks runs that were already
 * finished when the page opened, so they never count as fresh results. Returns the same object when
 * nothing new was seen.
 */
export function observeRuns(seen, runs, nowMs, baseline = false) {
  let next = seen;
  for (const run of runs) {
    if (!isFinal(run) || Object.hasOwn(seen, run.runId)) continue;
    if (next === seen) next = { ...seen };
    next[run.runId] = { seenAt: baseline ? null : nowMs };
  }
  return next;
}

/** The key feedback for a macro: `running`, `done`, `failed`, or null. Results fade after 15 seconds. */
export function keyFeedback(runs, macroId, seen, nowMs) {
  if (runs.some((run) => run.macroId === macroId && run.state === 'MACRO_RUN_STATE_RUNNING')) return 'running';
  const latest = runs
    .filter((run) => run.macroId === macroId && isFinal(run))
    .sort((a, b) => b.startedAtMs - a.startedAtMs)[0];
  if (!latest) return null;
  const seenAt = seen[latest.runId]?.seenAt;
  if (seenAt === null || seenAt === undefined || nowMs - seenAt >= FEEDBACK_MS) return null;
  return latest.state === 'MACRO_RUN_STATE_SUCCEEDED' ? 'done' : 'failed';
}

/**
 * Where a run started from this page stands: `running` (keep the notice), `finished` (clear it and
 * report the outcome once), or `expired` (15 seconds passed, clear it). A run with an empty id
 * follows the latest run of its macro.
 */
export function trackRun(tracked, runs, nowMs) {
  const run = tracked.runId
    ? runs.find((item) => item.runId === tracked.runId)
    : runs.filter((item) => item.macroId === tracked.macroId).sort((a, b) => b.startedAtMs - a.startedAtMs)[0];
  if (run && isFinal(run)) return { status: 'finished', run };
  if (nowMs - tracked.triggeredAtMs >= NOTICE_MS) return { status: 'expired', run: run ?? null };
  return { status: 'running', run: run ?? null };
}

/** The outcome word for a final run: succeeded, failed or timedOut. */
export function outcomeOf(run) {
  if (run.state === 'MACRO_RUN_STATE_SUCCEEDED') return 'succeeded';
  if (run.state === 'MACRO_RUN_STATE_TIMED_OUT') return 'timedOut';
  return 'failed';
}
