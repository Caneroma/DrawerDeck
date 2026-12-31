// Why a press failed, in plain words: the key's word, the line over the deck, the sheet's text and what to do on the PC.
// Pure rules (deck/model.js): one table per fault; a run without a fault keeps the words it always had.
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { faultOf, failWords, createRunMemory } from '../../public/js/deck/model.js';

const FAILED = 'MACRO_RUN_STATE_FAILED';
const TIMED = 'MACRO_RUN_STATE_TIMED_OUT';
const OK = 'MACRO_RUN_STATE_SUCCEEDED';
const named = { macroLabel: 'Start Claude', macroId: 'cl' };

test('each fault has its key word, line, sheet text and what to do, with the button name and what is missing filled in', () => {
  assert.deepEqual(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_FILE_GONE' }), {
    did: 'did not open', word: 'Not found', line: 'The file is not where it was.',
    text: 'The file it opens is not where it was. Somebody moved it, renamed it or deleted it.',
    todo: 'On the PC, choose the file again: Your Decks, Start Claude, Change.',
  });
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_NO_PROGRAM' }).word, 'Not installed');
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_FOLDER_GONE' }).word, 'No folder');
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_NOT_ALLOWED' }).word, 'Not allowed');
  const needs = faultOf({ ...named, state: FAILED, fault: 3, needs: 'Python' });
  assert.deepEqual([needs.word, needs.line], ['Needs Python', 'Python is not on the PC.']);
  assert.equal(needs.text, 'This script needs Python, and Python is not on this PC.');
  assert.equal(needs.todo, 'Install Python on the PC, then press again.');
  const bad = faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_ENDED_BADLY', exitCode: 7 });
  assert.deepEqual([bad.word, bad.text], ['Failed', 'It started and then stopped with fault 7.']);
});

test('a run that timed out says it took too long, whatever its fault', () => {
  const t = faultOf({ ...named, state: TIMED, fault: 'RUN_FAULT_UNSPECIFIED', error: 'x' });
  assert.deepEqual([t.word, t.line], ['Took too long', 'It took too long.']);
  assert.equal(t.todo, 'Give it more time on the PC: Your Decks, Start Claude.');
});

test('a run without a fault has no line; its key keeps the words it always had', () => {
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_UNSPECIFIED', error: 'exit code 3' }), null);
  assert.equal(faultOf({ ...named, state: OK }), null);
  assert.equal(failWords({ state: FAILED, error: 'program not found' }), 'Not installed');
  assert.equal(failWords({ state: FAILED, fault: 'RUN_FAULT_FILE_GONE', error: '' }), 'Not found');
  assert.equal(failWords({ state: FAILED, error: 'exit code 3' }), 'Failed');
});

test('run memory: a failure of a press made on this device is told once, with its words; another device\'s is not', () => {
  const m = createRunMemory();
  m.update([], 0, 0);
  m.pressed('cl');
  m.started('mine');
  m.update([{ runId: 'mine', macroId: 'cl', state: FAILED, fault: 'RUN_FAULT_FILE_GONE', macroLabel: 'Start Claude', startedAtMs: 0, finishedAtMs: 5, error: '' },
    { runId: 'theirs', macroId: 'cl', state: FAILED, fault: 'RUN_FAULT_FILE_GONE', macroLabel: 'Start Claude', startedAtMs: 0, finishedAtMs: 6, error: '' }], 1000, 0);
  const told = m.takeFailures();
  assert.deepEqual(told.map((f) => [f.macroId, f.fault.word, f.fault.line]), [['cl', 'Not found', 'The file is not where it was.']]);
  assert.deepEqual(m.takeFailures(), []);
  assert.equal(m.look('cl', 1000).word, 'Not found');
});

test('the sheet says did not open for a file, program, interpreter, folder or permission, and did not finish for a fault or too long', () => {
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_NO_PROGRAM' }).did, 'did not open');
  assert.equal(faultOf({ ...named, state: FAILED, fault: 3, needs: 'Python' }).did, 'did not open');
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_ENDED_BADLY', exitCode: 3 }).did, 'did not finish');
  assert.equal(faultOf({ ...named, state: TIMED }).did, 'did not finish');
});

test('a run that stopped with a fault and no exit code says so without a number', () => {
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_ENDED_BADLY' }).text, 'It started and then stopped with a fault.');
  assert.equal(faultOf({ ...named, state: FAILED, fault: 'RUN_FAULT_ENDED_BADLY', exitCode: 3 }).text, 'It started and then stopped with fault 3.');
});
