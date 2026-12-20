import { test } from 'node:test';
import assert from 'node:assert/strict';
import { observeRuns, keyFeedback, trackRun, outcomeOf, NOTICE_MS, FEEDBACK_MS } from '../../public/js/pages/macros-runs.js';

const run = (runId, macroId, state, startedAtMs = 1) => ({ runId, macroId, state, startedAtMs, finishedAtMs: 0 });
const RUNNING = 'MACRO_RUN_STATE_RUNNING';
const OK = 'MACRO_RUN_STATE_SUCCEEDED';
const FAILED = 'MACRO_RUN_STATE_FAILED';
const TIMED = 'MACRO_RUN_STATE_TIMED_OUT';

test('the notice lasts 15 seconds at most', () => {
  assert.equal(NOTICE_MS, 15_000);
});

test('a running run keeps the notice up until it reaches a final state', () => {
  const tracked = { runId: 'r1', macroId: 'lock', label: 'Lock PC', triggeredAtMs: 1000 };
  assert.equal(trackRun(tracked, [run('r1', 'lock', RUNNING)], 2000).status, 'running');
});

test('the notice clears as soon as the run is final, and reports the outcome once', () => {
  const tracked = { runId: 'r1', macroId: 'lock', label: 'Lock PC', triggeredAtMs: 1000 };
  const result = trackRun(tracked, [run('r1', 'lock', OK)], 2000);
  assert.equal(result.status, 'finished');
  assert.equal(outcomeOf(result.run), 'succeeded');
  assert.equal(outcomeOf(run('x', 'x', FAILED)), 'failed');
  assert.equal(outcomeOf(run('x', 'x', TIMED)), 'timedOut');
});

test('the notice clears after 15 seconds even if the run never reports', () => {
  const tracked = { runId: 'r1', macroId: 'lock', label: 'Lock PC', triggeredAtMs: 1000 };
  assert.equal(trackRun(tracked, [run('r1', 'lock', RUNNING)], 1000 + NOTICE_MS - 1).status, 'running');
  assert.equal(trackRun(tracked, [run('r1', 'lock', RUNNING)], 1000 + NOTICE_MS).status, 'expired');
});

test('before the PC echoes the run the notice still shows, and an empty run id follows the latest run of the macro', () => {
  const tracked = { runId: '', macroId: 'lock', label: 'Lock PC', triggeredAtMs: 1000 };
  assert.equal(trackRun(tracked, [], 1500).status, 'running');
  assert.equal(trackRun(tracked, [run('r9', 'lock', OK, 5)], 1500).status, 'finished');
  assert.equal(trackRun(tracked, [run('r9', 'other', OK, 5)], 1500).status, 'running');
});

test('a key shows running while its macro runs, and the result for 15 seconds after this page saw it', () => {
  const runs = [run('r1', 'lock', OK, 1)];
  let seen = observeRuns({}, runs, 5000, true);
  assert.equal(keyFeedback(runs, 'lock', seen, 5000), null, 'results that were already there do not count');
  const later = [run('r2', 'lock', FAILED, 2), run('r1', 'lock', OK, 1)];
  seen = observeRuns(seen, later, 10_000, false);
  assert.equal(keyFeedback(later, 'lock', seen, 10_000), 'failed');
  assert.equal(keyFeedback(later, 'lock', seen, 10_000 + FEEDBACK_MS - 1), 'failed');
  assert.equal(keyFeedback(later, 'lock', seen, 10_000 + FEEDBACK_MS), null);
  const running = [run('r3', 'lock', RUNNING, 3), ...later];
  seen = observeRuns(seen, running, 11_000, false);
  assert.equal(keyFeedback(running, 'lock', seen, 11_000), 'running');
});

test('a success is reported as done, and a timeout as failed', () => {
  const runs = [run('r1', 'lock', TIMED, 1)];
  const seen = observeRuns({}, runs, 3000, false);
  assert.equal(keyFeedback(runs, 'lock', seen, 3000), 'failed');
  const ok = [run('r2', 'open', OK, 1)];
  assert.equal(keyFeedback(ok, 'open', observeRuns({}, ok, 3000, false), 3000), 'done');
});

test('observing again changes nothing when no run is new', () => {
  const runs = [run('r1', 'lock', OK, 1)];
  const seen = observeRuns({}, runs, 3000, false);
  assert.equal(observeRuns(seen, runs, 4000, false), seen);
});
