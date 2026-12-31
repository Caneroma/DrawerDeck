// Buttons that show a state: what a key shows from what the PC says, and never more than that.
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { createStates, stateView } from '../../public/js/deck/states.js';
import { createRunMemory } from '../../public/js/deck/model.js';

const PC = 1_800_000_000_000;   // the PC's clock when the page's clock says 0
const mic = { id: 'mic', isSwitch: true, onWord: 'On', offWord: 'Muted', warnWhenOff: true };
const app = { id: 'app' };
const base = { id: 'x', name: 'X', color: 'green', away: false, lamp: false, word: '', time: '', say: '' };
const ready = { state: 'ready', seconds: 0, word: '' };

const list = (states, runs = []) => ({ macros: [mic, app], states, runs });
const off = (id, more = {}) => ({ macroId: id, state: 'SWITCH_STATE_OFF', sinceMs: PC, closedAtMs: 0, ...more });
const on = (id, more = {}) => ({ macroId: id, state: 'SWITCH_STATE_ON', sinceMs: PC, closedAtMs: 0, ...more });
const unknown = (id) => ({ macroId: id, state: 'SWITCH_STATE_UNKNOWN', sinceMs: 0, closedAtMs: 0 });
const run = (id, state, more = {}) => ({ runId: 'r-' + id + state, macroId: id, state: 'MACRO_RUN_STATE_' + state, startedAtMs: PC, finishedAtMs: 0, error: '', ...more });

const show = (states, macro, now = 1000, look = ready, more = {}) =>
  stateView({ ...base, ...more }, look, macro === mic ? 'microphone' : 'globe', macro, states.of(macro.id, now), PC + now);

test('a switch is bright with its word while on, and dark with a ring and a crossed out picture while muted', () => {
  const states = createStates();
  states.update(list([on('mic'), off('app')]), 0, PC);
  assert.deepEqual(show(states, mic), { ...base, state: 'on', lamp: true, warn: false, icon: 'microphone', word: 'On' });
  states.update(list([off('mic'), off('app')]), 10, PC + 10);
  assert.deepEqual(show(states, mic), { ...base, state: 'off', lamp: true, warn: true, color: 'coral', icon: 'microphone-slash', word: 'Muted' });
});

test('a switch with words of its own says them, and one that mutes nothing stays its colour', () => {
  const states = createStates();
  const talk = { id: 'mic', isSwitch: true, onWord: 'Live', offWord: 'Not live', warnWhenOff: false };
  states.update(list([off('mic')]), 0, PC);
  const view = stateView(base, ready, 'broadcast', talk, states.of('mic', 1), PC);
  assert.deepEqual([view.word, view.color, view.icon, view.warn], ['Not live', 'green', 'broadcast:o', false]);
});

test('a switch off shows the outline of its picture even when the picture is one the page set does not have', () => {
  const states = createStates();
  const talk = { id: 'mic', isSwitch: true, onWord: 'Live', offWord: 'Not live', warnWhenOff: false };
  states.update(list([off('mic')]), 0, PC);
  const view = stateView(base, ready, 'cow', talk, states.of('mic', 1), PC);
  assert.equal(view.icon, 'cow:o');
});

test('what is not known claims nothing: the dark lamp and no word', () => {
  const states = createStates();
  states.update(list([unknown('mic'), unknown('app')]), 0, PC);
  assert.deepEqual(show(states, mic), { ...base, state: 'off', lamp: true, warn: false, icon: 'microphone', word: '' });
  assert.deepEqual(show(states, app), { ...base, state: 'ready', icon: 'globe' });
});

test('while the PC is away no key says on, muted or running, and only a lamp that is always there stays', () => {
  const states = createStates();
  states.update(list([on('mic'), on('app')]), 0, PC);
  const away = { away: true };
  assert.deepEqual(show(states, mic, 1000, ready, away), { ...base, ...away, state: 'ready', lamp: true, warn: false, icon: 'microphone' });
  assert.deepEqual(show(states, app, 1000, { state: 'running', seconds: 4, word: '' }, away), { ...base, ...away, state: 'ready', lamp: false, warn: false, icon: 'globe' });
});

test('an open program says Running and since when, and Done for three seconds after it is closed', () => {
  const states = createStates();
  states.update(list([off('app')]), 0, PC);
  states.update(list([on('app', { sinceMs: PC - 65_000 })]), 1000, PC + 1000);
  const view = show(states, app, 1000);
  assert.deepEqual([view.state, view.lamp, view.word, view.time, view.icon], ['open', true, 'Running', '1:06', 'globe']);
  states.update(list([off('app', { closedAtMs: PC + 5000 })]), 5000, PC + 5000);
  for (const at of [5000, 7999]) {
    const done = show(states, app, at);
    assert.deepEqual([done.state, done.word, done.icon], ['done', 'Done', 'check-circle'], `at ${at}`);
  }
  assert.deepEqual(show(states, app, 8000), { ...base, state: 'ready', icon: 'globe' });
  // the same news again does not say Done once more
  states.update(list([off('app', { closedAtMs: PC + 5000 })]), 9000, PC + 9000);
  assert.equal(show(states, app, 9000).state, 'ready');
});

test('a program that was open before the page looked says Running at once, a fresh one after a moment', () => {
  const states = createStates();
  states.update(list([on('app', { sinceMs: PC - 10_000 })]), 0, PC);
  assert.equal(show(states, app, 0).state, 'open');
  const fresh = createStates();
  fresh.update(list([on('app', { sinceMs: PC })]), 0, PC);
  assert.equal(show(fresh, app, 100).state, 'ready');
  assert.equal(fresh.next(100), 150);
  assert.equal(show(fresh, app, 250).state, 'open');
});

test('a close that happened while the page was not looking says nothing', () => {
  const states = createStates();
  states.update(list([off('app', { closedAtMs: PC })]), 0, PC);
  assert.equal(show(states, app, 10).state, 'ready');
  states.stale();
  states.update(list([off('app', { closedAtMs: PC + 1 })]), 20, PC + 20);
  assert.equal(show(states, app, 30).state, 'ready');
});

test('after the connection was lost or the page left, nothing old is claimed until the PC says it again', () => {
  const states = createStates();
  states.update(list([on('mic'), on('app', { sinceMs: PC - 60_000 })]), 0, PC);
  states.stale();
  assert.equal(show(states, mic).word, '');
  assert.equal(show(states, app).state, 'ready');
  states.update(list([off('mic'), off('app')]), 2000, PC + 2000);
  assert.equal(show(states, mic, 2000).word, 'Muted');
});

test('a press shows its result at once, and what the PC says takes over', () => {
  const states = createStates();
  states.update(list([on('mic')]), 0, PC);
  states.press('mic', 100);
  assert.equal(show(states, mic, 100).word, 'Muted');
  // the run has started: the old state still does not count against the press
  states.update(list([on('mic')], [run('mic', 'RUNNING')]), 120, PC + 120);
  assert.equal(show(states, mic, 120).word, 'Muted');
  // the run has ended and the PC says it is still on
  states.update(list([on('mic')], [run('mic', 'SUCCEEDED', { finishedAtMs: PC + 140 })]), 140, PC + 140);
  assert.equal(show(states, mic, 140).word, 'On');
});

test('a press the PC does not answer is not claimed for long, and a refused one not at all', () => {
  const states = createStates();
  states.update(list([on('mic')]), 0, PC);
  states.press('mic', 100);
  assert.equal(states.next(100), 1500);
  assert.equal(show(states, mic, 1599).word, 'Muted');
  assert.equal(show(states, mic, 1600).word, 'On');
  states.press('mic', 2000);
  states.refused('mic');
  assert.equal(show(states, mic, 2000).word, 'On');
  // what is not known is not turned round
  states.update(list([unknown('mic')]), 3000, PC + 3000);
  states.press('mic', 3000);
  assert.equal(show(states, mic, 3000).word, '');
});

test('a press that failed shows so until the state changes, and a running program goes before it', () => {
  const memory = createRunMemory();
  const states = createStates();
  memory.update([], 0, PC);
  const failed = [run('mic', 'FAILED', { finishedAtMs: PC + 100 }), run('app', 'FAILED', { finishedAtMs: PC + 100 })];
  memory.pressed('mic');
  memory.pressed('app');
  memory.started('r-micFAILED');
  memory.update(failed, 100, PC + 100);
  const look = (id, now) => ({ ...memory.look(id, now), failedAtMs: memory.failedAt(id) });
  states.update(list([on('mic', { sinceMs: PC }), off('app')], failed), 100, PC + 100);
  assert.equal(show(states, mic, 100, look('mic', 100)).state, 'failed');
  assert.equal(show(states, app, 100, look('app', 100)).state, 'failed');
  states.update(list([off('mic', { sinceMs: PC + 900 }), on('app', { sinceMs: PC - 9000 })], failed), 900, PC + 900);
  assert.equal(show(states, mic, 900, look('mic', 900)).word, 'Muted');
  assert.equal(show(states, app, 900, look('app', 900)).word, 'Running');
});

test('a press on a switch never shows the tick or Done of a run', () => {
  const states = createStates();
  states.update(list([on('mic')]), 0, PC);
  for (const look of [{ state: 'sent' }, { state: 'done', word: 'Done' }, { state: 'running', seconds: 3 }]) {
    assert.equal(show(states, mic, 10, look).state, 'on', look.state);
  }
});

test('a button that opens a program shows a tick, not Done, when its run ends and the program is not seen', () => {
  const states = createStates();
  states.update(list([off('app')]), 0, PC);
  for (const look of [{ state: 'sent', word: '' }, { state: 'done', word: 'Done' }]) {
    const view = show(states, app, 10, look);
    assert.deepEqual([view.state, view.word, view.icon], ['sent', '', 'check-circle'], look.state);
  }
});

test('a button without a state, and every button of an earlier PC app, shows its runs as before', () => {
  const states = createStates();
  states.update({ macros: [app], runs: [] }, 0, PC);
  assert.equal(states.of('app', 0), null);
  assert.deepEqual(show(states, app, 10, { state: 'done', seconds: 0, word: 'Done' }), { ...base, state: 'done', lamp: true, icon: 'check-circle', word: 'Done', say: 'Done' });
  assert.deepEqual(show(states, app, 10, { state: 'running', seconds: 5, word: '' }), { ...base, state: 'running', lamp: true, icon: 'globe', time: '0:05' });
});

test('the wake for a running program comes once a second, and none while nothing moves', () => {
  const states = createStates();
  states.update(list([on('mic'), off('app')]), 0, PC);
  assert.equal(states.next(10), null);
  states.update(list([on('app', { sinceMs: PC - 60_000 })]), 100, PC + 100);
  assert.equal(states.next(1400), 600);
});

test('an old failure does not come back after the program was open again and closed', () => {
  const memory = createRunMemory();
  const states = createStates();
  memory.update([], 0, PC);
  memory.pressed('app');
  memory.started('r-appFAILED');
  const failed = [run('app', 'FAILED', { finishedAtMs: PC + 100 })];
  const look = (now) => ({ ...memory.look('app', now), failedAtMs: memory.failedAt('app') });
  memory.update(failed, 100, PC + 100);
  states.update(list([off('app', { sinceMs: PC + 100 })], failed), 100, PC + 100);
  assert.equal(show(states, app, 100, look(100)).state, 'failed');
  states.update(list([on('app', { sinceMs: PC + 5000 })], failed), 5000, PC + 5000);
  states.update(list([off('app', { sinceMs: PC + 9000, closedAtMs: PC + 9000 })], failed), 9000, PC + 9000);
  assert.equal(show(states, app, 9000, look(9000)).state, 'done');
  assert.equal(show(states, app, 13_000, look(13_000)).state, 'ready');
});

const opening = (state) => ({ ...state, opening: true });

test('a program that is opening says Opening, with the moving light and no time, and Running with a still light once it is open', () => {
  const states = createStates();
  states.update(list([off('app')]), 0, PC);
  states.update(list([on('app', opening({ sinceMs: PC + 1000 }))]), 1000, PC + 1000);
  const first = show(states, app, 1000);
  assert.deepEqual([first.state, first.lamp, first.word, first.time], ['running', true, 'Opening', '']);
  states.update(list([on('app', { sinceMs: PC + 1000, opening: false })]), 2000, PC + 2000);
  const open = show(states, app, 2000);
  assert.deepEqual([open.state, open.lamp, open.word, open.time], ['open', true, 'Running', '0:01']);
});

test('a page that loads while a program is opening says Opening at once, not Running', () => {
  const states = createStates();
  states.update(list([on('app', opening({ sinceMs: PC - 5000 }))]), 0, PC);
  assert.equal(show(states, app, 0).word, 'Opening');
  assert.equal(show(states, app, 0).time, '');
});

test('a press the PC has not answered yet says Opening, with no time', () => {
  const states = createStates();
  states.update(list([off('app')]), 0, PC);
  const view = show(states, app, 3000, { state: 'running', seconds: 3, word: '' });
  assert.deepEqual([view.state, view.lamp, view.word, view.time], ['running', true, 'Opening', '']);
});

test('a program closed while it is opening says Done, and is not opening any more', () => {
  const states = createStates();
  states.update(list([on('app', opening({ sinceMs: PC }))]), 0, PC);
  states.update(list([off('app', { closedAtMs: PC + 500 })]), 500, PC + 500);
  assert.deepEqual([show(states, app, 500).state, show(states, app, 500).word], ['done', 'Done']);
  assert.equal(states.of('app', 500).opening, false);
});

test('only a program is ever opening: a switch that is on stays bright, and the flag is read from the PC', () => {
  const states = createStates();
  states.update(list([on('mic', opening({})), on('app', opening({ sinceMs: PC }))]), 0, PC);
  assert.equal(show(states, mic).state, 'on');
  assert.equal(states.of('app', 0).opening, true);
});

test('a muted headphones switch keeps its picture with one line across', () => {
  const states = createStates();
  const phones = { id: 'phones', isSwitch: true, onWord: 'On', offWord: 'Deafened', warnWhenOff: true };
  states.update({ macros: [phones], states: [off('phones')], runs: [] }, 0, PC);
  assert.deepEqual(stateView({ ...base, id: 'phones' }, ready, 'headphones', phones, states.of('phones', 1000), PC + 1000),
    { ...base, id: 'phones', state: 'off', lamp: true, warn: true, color: 'coral', icon: 'headphones', slash: true, word: 'Deafened' });
});

test('a mute switch the PC cannot tell about for over 3 s is slate with no lamp and the word "Cannot tell"; a press still goes', () => {
  const states = createStates();
  states.update(list([unknown('mic'), off('app')]), 0, PC);
  assert.equal(show(states, mic, 2999).lamp, true);
  assert.deepEqual(show(states, mic, 3000), { ...base, state: 'ready', lamp: false, warn: false, color: 'slate', icon: 'microphone', word: 'Cannot tell' });
  states.press('mic', 3000);
  states.update(list([on('mic'), off('app')]), 3500, PC + 3500);
  assert.equal(show(states, mic, 3500).word, 'On');
});

test('the wait wakes states.next() at the moment the switch counts as cannot tell', () => {
  const states = createStates();
  states.update(list([unknown('mic'), off('app')]), 0, PC);
  assert.equal(states.next(1000), 2000);
  states.stale();
  states.update(list([unknown('mic'), off('app')]), 5000, PC + 5000);
  assert.equal(show(states, mic, 5500).lamp, true, 'a new wait starts from the new list, not the old one');
});
