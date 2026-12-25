// A try of a button that is not stored yet: the PC runs it, and the runs it reports carry the id of a button
// this phone does not have. Nothing of it may show, sound or vibrate here, and the page keeps nothing of it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRunMemory } from '../../public/js/deck/model.js';
import { createStates } from '../../public/js/deck/states.js';

const PC = 1_800_000_000_000;
const mic = { id: 'mic', isSwitch: true, onWord: 'On', offWord: 'Muted', warnWhenOff: true };
const app = { id: 'app' };
const run = (id, state, more = {}) => ({ runId: 'r-' + id + state, macroId: id, state: 'MACRO_RUN_STATE_' + state, startedAtMs: PC, finishedAtMs: 0, error: '', ...more });
const off = (id, more = {}) => ({ macroId: id, state: 'SWITCH_STATE_OFF', sinceMs: PC, closedAtMs: 0, ...more });
const on = (id, more = {}) => ({ macroId: id, state: 'SWITCH_STATE_ON', sinceMs: PC, closedAtMs: 0, ...more });
const known = (macros) => new Set(macros.map((m) => m.id));

test('a try of a button that is not stored shows nothing, sounds nothing and keeps nothing', () => {
  const macros = [mic, app];
  const memory = createRunMemory();
  const states = createStates();
  memory.update([], 0, PC, known(macros));
  const tried = [run('draft', 'SUCCEEDED', { finishedAtMs: PC + 100 })];
  memory.update(tried, 100, PC + 100, known(macros));
  states.update({ macros, states: [on('mic'), off('app')], runs: tried }, 100, PC + 100);
  assert.deepEqual(memory.events(), [], 'no buzz and no announcement for it');
  assert.equal(memory.going('draft'), false);
  assert.equal(memory.failedAt('draft'), 0, 'a failed try is not kept for the buttons either');
  assert.equal(memory.look('draft', 100).state, 'ready', 'nothing of it shows on any button');
  assert.equal(states.of('mic', 100).on, true, 'the switch of the deck keeps what the PC said');
  assert.equal(states.of('draft', 100), null, 'the page knows no such button');
});

test('a failed try of a button that is not stored keeps no failure and buzzes nothing', () => {
  const macros = [mic, app];
  const memory = createRunMemory();
  memory.update([], 0, PC, known(macros));
  const tried = [run('draft', 'FAILED', { finishedAtMs: PC + 100, error: 'exited with code 2' })];
  memory.update(tried, 100, PC + 100, known(macros));
  assert.deepEqual(memory.events(), []);
  assert.equal(memory.failedAt('draft'), 0);
  assert.equal(memory.look('app', 100).state, 'ready', 'a button of the deck is not claimed failed');
});

test('a run of a button the deck has keeps showing as before', () => {
  const macros = [mic, app];
  const memory = createRunMemory();
  memory.update([], 0, PC, known(macros));
  memory.started('r-appSUCCEEDED');
  memory.update([run('app', 'SUCCEEDED', { finishedAtMs: PC + 100 })], 100, PC + 100, known(macros));
  assert.equal(memory.look('app', 100).state, 'sent', 'a quick run is sent until its time is over');
});
