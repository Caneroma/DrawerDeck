// The PC's answer to a press (deck.js runMacro): an accepted press is never a failure, even before the PC's list with the run has
// come; NOT_READY keeps its sentence; a refusal because the button already runs is no failure; any other refusal says Failed.
// deck.js cannot be driven in Node, so the decision is a function of the model (pressAnswer, deck/model.js), and the run memory's
// view of an accepted press is tested with it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { pressAnswer, createRunMemory } from '../../public/js/deck/model.js';

test('an accepted press is "started" even when the list with its run has not come (no Failed for a moment)', () => {
  assert.equal(pressAnswer({ ok: true, code: null, runId: 'r1' }, false), 'started');
  assert.equal(pressAnswer({ ok: true, code: null, runId: 'r1' }, true), 'started');
});

test('NOT_READY is its own answer: the sentence is kept, nothing says Failed', () => {
  assert.equal(pressAnswer({ ok: false, code: 'NOT_READY', message: 'Not ready: OBS is not on this PC.' }, false), 'notready');
});

test('a refusal because the button already runs (another device) is no failure', () => {
  assert.equal(pressAnswer({ ok: false, code: 'BUSY' }, true), 'busy');
});

test('any other refusal of a button that does not run says Failed', () => {
  assert.equal(pressAnswer({ ok: false, code: 'PERMISSION_DENIED' }, false), 'failed');
  assert.equal(pressAnswer({ ok: false, code: 'NOT_FOUND' }, false), 'failed');
});

test('the run memory shows nothing for an accepted press until its run is listed, then the run', () => {
  const memory = createRunMemory();
  memory.pressed('stream');
  memory.answered('stream');
  memory.started('r1');
  assert.equal(memory.look('stream', 1000).state, 'ready', 'nothing shows for an accepted press before its run is listed');
  memory.update([{ runId: 'r1', macroId: 'stream', state: 'MACRO_RUN_STATE_RUNNING', startedAtMs: 1000, finishedAtMs: 0 }], 1000, 1000, null);
  assert.equal(memory.look('stream', 1300).state, 'running');
});
