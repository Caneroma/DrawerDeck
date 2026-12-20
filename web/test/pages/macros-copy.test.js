import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MACROS_COPY, macroRunToast, confirmBody } from '../../public/js/pages/macros-copy.js';

const BANNED = /[!—–]|\b(TLS|scope|fingerprint|stream|seamless|supercharge)\b/i;

function sentences(value) {
  if (typeof value === 'string') return [value];
  return Object.values(value).flatMap(sentences);
}

test('every macro sentence is plain: no exclamation marks, no dashes, no jargon', () => {
  for (const text of sentences(MACROS_COPY)) assert.doesNotMatch(text, BANNED, text);
  assert.doesNotMatch(macroRunToast('Lock PC', 'succeeded').message, BANNED);
  assert.doesNotMatch(confirmBody('Turns the PC off'), BANNED);
});

test('the empty state uses the sentence the Android app shows', () => {
  assert.equal(MACROS_COPY.empty.title, 'No macros on this PC yet');
  assert.equal(MACROS_COPY.empty.body, 'Make buttons in Open Deck on your PC and they show up here.');
});

test('a finished run says so in plain words, and a failed one points to the PC', () => {
  assert.deepEqual(macroRunToast('Lock PC', 'succeeded'), { kind: 'info', message: 'Lock PC finished on your PC.' });
  assert.equal(macroRunToast('Lock PC', 'failed').kind, 'error');
  assert.equal(macroRunToast('Lock PC', 'timedOut').message, 'Lock PC took too long and was stopped.');
});

test('the confirm sheet explains that the macro runs on the PC', () => {
  assert.equal(confirmBody(''), 'This will run on your PC.');
  assert.equal(confirmBody('Locks the screen'), 'Locks the screen. This will run on your PC.');
  assert.equal(confirmBody('Restarts the PC.'), 'Restarts the PC. This will run on your PC.');
});
