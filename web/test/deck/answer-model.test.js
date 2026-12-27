// The model of answering an AI chat's ask: what waits, the time left on this device's clock, what may be allowed, the
// answer that goes out once, and the choices of a question. Pure; a fake clock for the waits.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  pendingAsks, endedOutcomes, askKind, leftMs, mayAllow, outcomeResult, createAnswerer, answerResult,
  resultWordsOf, failedLineOf, isTimedAsk, choiceRows, awayLineOf, RESULT_WORDS,
  answerLimitsOf, answerKeyOf, slowLineOf, buttonWordOf, OPENCODE_ANSWER_MS,
  choiceReady, choiceAnswer, pickChoice, emptyChoice, CHOICE_TEXT_MAX, ANSWER_SHOW_MS,
  lineShape, askTitle, stillWaits, sheetName, chatLineOf, fileNoteOf, KEPT_WHEN_DONE,
} from '../../public/js/deck/answer-model.js';

const cmd = (id, more = {}) => ({ id, source: 'Claude', title: 'Fix the login page', project: 'web-shop', sinceMs: 1, leftMs: 60000, command: { command: 'npm test', says: 'Runs the tests.' }, ...more });
const ended = (id, outcome) => ({ id, ended: { outcome } });

test('the pending asks are the ones that do not end, in the order the PC sent them', () => {
  const list = { asks: [cmd('a'), ended('x', 'ASK_ALLOWED'), cmd('b'), ended('y', 'ASK_TOO_LATE')] };
  assert.deepEqual(pendingAsks(list).map((a) => a.id), ['a', 'b']);
  assert.deepEqual(pendingAsks(null), []);
  assert.deepEqual(pendingAsks(undefined), []);
});

test('the endings of the list are read by the ask they end', () => {
  const list = { asks: [cmd('a'), ended('x', 'ASK_ALLOWED'), ended('y', 'ASK_ELSEWHERE')] };
  assert.equal(endedOutcomes(list).get('x'), 'ASK_ALLOWED');
  assert.equal(endedOutcomes(list).get('y'), 'ASK_ELSEWHERE');
  assert.equal(endedOutcomes(list).has('a'), false);
});

test('the kind of an ask is the one of its content, and an ask with no content is a tool', () => {
  assert.equal(askKind(cmd('a')), 'command');
  assert.equal(askKind({ id: 'f', file: { file: 'a.js', lines: [], more: 0 } }), 'file');
  assert.equal(askKind({ id: 't', tool: { tool: 'Bash', detail: '' } }), 'tool');
  assert.equal(askKind({ id: 'q', questions: { questions: [] } }), 'questions');
  assert.equal(askKind({ id: 'n' }), 'tool');
});

test('the time left is counted on this device from when the list came, and never below zero', () => {
  const ask = cmd('a', { leftMs: 60000 });
  assert.equal(leftMs(ask, 1000, 1000), 60000);
  assert.equal(leftMs(ask, 1000, 21000), 40000);
  assert.equal(leftMs(ask, 1000, 999999), 0);
  assert.equal(leftMs(ask, 5000, 1000), 60000, 'a time before the list came counts as none gone');
});

test('Allow is never offered for an ask that was shortened, and never for a question', () => {
  assert.equal(mayAllow(cmd('a')), true);
  assert.equal(mayAllow(cmd('a', { denyOnly: true })), false);
  assert.equal(mayAllow({ id: 'q', questions: { questions: [] } }), false);
  assert.equal(mayAllow({ id: 'f', file: { file: 'a', lines: [], more: 3 }, denyOnly: true }), false);
});

test('what the PC said about an ending is one of the words, and an answer of this device is its own result', () => {
  assert.deepEqual(outcomeResult('ASK_ALLOWED', null), 'allowed');
  assert.deepEqual(outcomeResult('ASK_DENIED', null), 'denied');
  assert.deepEqual(outcomeResult('ASK_ELSEWHERE', null), 'elsewhere');
  assert.deepEqual(outcomeResult('ASK_TOO_LATE', null), 'late');
  assert.deepEqual(outcomeResult('ASK_ANSWERED', 'allowed'), 'allowed');
  assert.deepEqual(outcomeResult('ASK_ANSWERED', null), 'answered-device');
});

function fakeTimers() {
  const waits = [];
  return {
    after(ms, fn) {
      const wait = { ms, fn, done: false };
      waits.push(wait);
      return () => { wait.done = true; };
    },
    fire(ms) { waits.filter((w) => !w.done && w.ms === ms).forEach((w) => { w.done = true; w.fn(); }); },
    count: () => waits.filter((w) => !w.done).length,
  };
}

function deferred() {
  let resolve;
  const promise = new Promise((r) => { resolve = r; });
  return { promise, resolve };
}

test('an answer goes out once: a second press for the same ask sends nothing', async () => {
  const sends = [];
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: (id, body) => { sends.push([id, body]); return deferred().promise; }, after: timers.after, onChange() {} });
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), true);
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), false);
  assert.equal(answerer.submit('a', 'denied', { deny: {} }), false);
  assert.equal(sends.length, 1);
});

test('the PC answers ok: the state is the answer that was sent', async () => {
  const d = deferred();
  const timers = fakeTimers();
  const changes = [];
  const answerer = createAnswerer({ send: () => d.promise, after: timers.after, onChange: (id) => changes.push(id) });
  answerer.submit('a', 'allowed', { allow: {} });
  d.resolve({ ok: true, code: null });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(answerer.state('a'), { phase: 'acked', kind: 'allowed', code: null });
  assert.ok(changes.includes('a'));
});

test('no answer from the PC in five seconds says it is not sure, and nothing is sent again', async () => {
  const d = deferred();
  const timers = fakeTimers();
  const sends = [];
  const answerer = createAnswerer({ send: (...args) => { sends.push(args); return d.promise; }, after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  timers.fire(5000);
  assert.deepEqual(answerer.state('a'), { phase: 'unsure', kind: 'allowed', code: null });
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), false);
  assert.equal(sends.length, 1);
});

test('a PC that answers late with ok ends the not-sure state with the answer', async () => {
  const d = deferred();
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: () => d.promise, after: timers.after, onChange() {} });
  answerer.submit('a', 'denied', { deny: {} });
  timers.fire(5000);
  d.resolve({ ok: true, code: null });
  await new Promise((r) => setImmediate(r));
  assert.equal(answerer.state('a').phase, 'acked');
});

test('a refusal is its code: ASK_GONE is too late, and nothing is sent again', async () => {
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: async () => ({ ok: false, code: 'ASK_GONE' }), after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  assert.deepEqual(answerer.state('a'), { phase: 'failed', kind: 'allowed', code: 'ASK_GONE' });
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), false);
});

test('nothing sent (the PC is away) leaves the ask open to an answer again once the PC is back', async () => {
  const timers = fakeTimers();
  let calls = 0;
  const answerer = createAnswerer({ send: async () => { calls += 1; return { ok: false, code: 'NOT_CONNECTED' }; }, after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  assert.equal(answerer.state('a'), undefined);
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), true);
  assert.equal(calls, 2);
});

test('a lost connection during the answer is not sure; the timer that waits for it is stopped at once', async () => {
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: async () => ({ ok: false, code: 'LOST' }), after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  assert.equal(answerer.state('a').phase, 'lost', 'neither allowed nor failed: the page waits for the list');
  assert.equal(answerResult(answerer.state('a')), null, 'no result is shown');
  assert.equal(timers.count(), 0, 'no five-second wait is left running');
});

test('the words of a question: a choice is ready when one is chosen; Something else needs its text', () => {
  const q = { choices: [{ name: 'A' }, { name: 'B' }], several: false };
  let st = emptyChoice();
  assert.equal(choiceReady(q, st), false);
  st = pickChoice(q, st, 0);
  assert.equal(choiceReady(q, st), true);
  st = pickChoice(q, st, 2);           // Something else, the index after the last choice
  assert.equal(choiceReady(q, st), false, 'no text yet');
  st = { ...st, text: '  Teal  ' };
  assert.equal(choiceReady(q, st), true);
});

test('one choice: another tap changes it; several: a tap toggles', () => {
  const single = { choices: [{}, {}, {}], several: false };
  let st = pickChoice(single, emptyChoice(), 0);
  st = pickChoice(single, st, 1);
  assert.deepEqual([...st.sel], [1]);
  const many = { choices: [{}, {}, {}], several: true };
  st = pickChoice(many, emptyChoice(), 0);
  st = pickChoice(many, st, 2);
  assert.deepEqual([...st.sel].sort(), [0, 2]);
  st = pickChoice(many, st, 0);
  assert.deepEqual([...st.sel], [2]);
});

test('the answer of a question: the chosen indexes, and the own text only when Something else is chosen', () => {
  const q = { choices: [{}, {}], several: true };
  let st = pickChoice(q, emptyChoice(), 1);
  assert.deepEqual(choiceAnswer(q, st), { chosen: [1], ownText: '' });
  st = pickChoice(q, st, 2);
  st = { ...st, text: 'Teal' };
  assert.deepEqual(choiceAnswer(q, st), { chosen: [1], ownText: 'Teal' });
  st = pickChoice(q, st, 2);           // the own text is left out when it is not chosen
  assert.deepEqual(choiceAnswer(q, st), { chosen: [1], ownText: '' });
});

test('the own text is at most 2000 characters and carries no hidden marks', () => {
  const q = { choices: [{}], several: false };
  const st = { sel: new Set([1]), text: `a\u202eb${'c'.repeat(3000)}` };
  const answer = choiceAnswer(q, st);
  assert.equal(answer.ownText.length, CHOICE_TEXT_MAX);
  assert.equal(answer.ownText.includes('\u202e'), false);
});

test('the shown time of a sent answer is 1.5 seconds', () => {
  assert.equal(ANSWER_SHOW_MS, 1500);
});

test('a line of a file change: a removed line is a minus on red, an added one a plus on green, the rest is plain', () => {
  assert.deepEqual(lineShape('FILE_LINE_GONE'), { sign: '-', cls: 'del' });
  assert.deepEqual(lineShape('FILE_LINE_NEW'), { sign: '+', cls: 'add' });
  assert.deepEqual(lineShape('FILE_LINE_SAME'), { sign: ' ', cls: 'same' });
  assert.deepEqual(lineShape(undefined), { sign: ' ', cls: 'same' });
});

test('the headline says what is asked, in the program\'s own words', () => {
  assert.equal(askTitle(cmd('a')), 'Claude wants to run a command');
  assert.equal(askTitle({ id: 'f', source: 'Claude', file: { file: 'a.js', lines: [], more: 0 } }), 'Claude wants to change a file');
  assert.equal(askTitle({ id: 't', source: 'Claude', tool: { tool: 'Bash', detail: '' } }), 'Claude wants to use Bash');
  assert.equal(askTitle({ id: 'q', source: 'OpenCode', questions: { questions: [] } }), 'OpenCode asks');
  assert.equal(askTitle({ id: 'n' }), 'Claude wants to use a tool');
});

test('an ask that has ended, or left the list, is no longer waiting: nothing can be sent for it', () => {
  const list = { asks: [cmd('a'), ended('b', 'ASK_ELSEWHERE')] };
  assert.equal(stillWaits(list, 'a'), true);
  assert.equal(stillWaits(list, 'b'), false, 'ended');
  assert.equal(stillWaits(list, 'gone'), false, 'not in the list');
  assert.equal(stillWaits(null, 'a'), false, 'no list');
});

test('the sheet is named as the program waiting for an answer', () => {
  assert.equal(sheetName(cmd('a')), 'Claude waits for your answer');
  assert.equal(sheetName({ id: 'o', source: 'OpenCode', questions: { questions: [] } }), 'OpenCode waits for your answer');
});

test('the chat line: title and project, only the project when the title is empty, nothing when neither is', () => {
  assert.equal(chatLineOf({ title: 'Fix the login', project: 'web-shop' }), 'Fix the login, in web-shop');
  assert.equal(chatLineOf({ title: '', project: 'web-shop' }), 'In web-shop');
  assert.equal(chatLineOf({ title: 'Fix the login', project: '' }), 'Fix the login');
  assert.equal(chatLineOf({ title: '', project: '' }), '');
});

test('the note of a file change is shown when the PC sent one, and nothing when it did not', () => {
  assert.equal(fileNoteOf({ file: { file: 'a.js', lines: [], more: 0, note: 'Writes the whole file.' } }), 'Writes the whole file.');
  assert.equal(fileNoteOf({ file: { file: 'a.js', lines: [], more: 0 } }), '');
  assert.equal(fileNoteOf({ command: { command: 'ls' } }), '');
});

test('after a result what stays is the ask itself: the command or change and what Claude says; a question keeps only the question; never the buttons', () => {
  assert.ok(KEPT_WHEN_DONE.command.includes('box') && KEPT_WHEN_DONE.command.includes('says'));
  assert.ok(KEPT_WHEN_DONE.file.includes('box') && KEPT_WHEN_DONE.file.includes('file'));
  assert.deepEqual(KEPT_WHEN_DONE.questions, ['question']);
  for (const kind of Object.keys(KEPT_WHEN_DONE)) assert.equal(KEPT_WHEN_DONE[kind].includes('btns'), false, kind);
});

test('the result lines name the program: "Allowed. OpenCode goes on." and Claude as before', () => {
  assert.deepEqual(resultWordsOf('allowed', 'OpenCode'), ['check', 'Allowed. OpenCode goes on.']);
  assert.deepEqual(resultWordsOf('denied', 'OpenCode'), ['x', 'Denied. OpenCode knows.']);
  assert.deepEqual(resultWordsOf('sent', 'OpenCode'), ['check', 'Sent. OpenCode goes on.']);
  assert.deepEqual(resultWordsOf('allowed', undefined), ['check', 'Allowed. Claude goes on.']);
  assert.deepEqual(resultWordsOf('late', 'OpenCode'), RESULT_WORDS.late, 'the lines without a name stay as they are');
});

test('ASK_FAILED: the sheet stays, the buttons work again, and the line says the answer did not reach the program', async () => {
  const timers = fakeTimers();
  const sends = [];
  const answerer = createAnswerer({ send: async (...args) => { sends.push(args); return sends.length === 1 ? { ok: false, code: 'ASK_FAILED' } : { ok: true, code: null }; }, after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  assert.equal(answerer.state('a').code, 'ASK_FAILED');
  assert.equal(answerResult(answerer.state('a')), null, 'no result: the sheet is not finished');
  assert.equal(failedLineOf('OpenCode', 'ASK_FAILED'), 'That did not reach OpenCode. Try again, or answer on the PC.');
  assert.equal(failedLineOf('OpenCode', 'ASK_GONE'), null, 'other codes keep their results');
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), true, 'the buttons work again');
  await new Promise((r) => setImmediate(r));
  assert.equal(answerer.state('a').phase, 'acked');
  assert.equal(sends.length, 2);
});

test('a connection that ends while an answer is on its way: no result, no second answer, and the list decides when it is back', async () => {
  const timers = fakeTimers();
  const sends = [];
  const answerer = createAnswerer({ send: async (...args) => { sends.push(args); return sends.length === 1 ? { ok: false, code: 'LOST' } : { ok: true, code: null }; }, after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  assert.equal(answerResult(answerer.state('a')), null, 'neither Allowed nor failed');
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), false, 'nothing is sent again while the list is not read');
  answerer.reconcile({ asks: [{ id: 'a', source: 'OpenCode' }] }, { readyNow: true, listAt: Number.MAX_SAFE_INTEGER });   // back: the ask still waits on the PC
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), true, 'it still waits, so it may be answered again');
  await new Promise((r) => setImmediate(r));
  assert.equal(sends.length, 2);
});

test('a lost answer whose ask ended on the PC stays as the list says: no answer is sent again', async () => {
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: async () => ({ ok: false, code: 'LOST' }), after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} });
  await new Promise((r) => setImmediate(r));
  answerer.reconcile({ asks: [{ id: 'a', ended: { outcome: 'ASK_ALLOWED' } }] }, { readyNow: true, listAt: Number.MAX_SAFE_INTEGER });
  assert.equal(answerer.state('a').phase, 'lost', 'the ask is ended: its result comes from the list, not from a second answer');
  assert.equal(answerer.submit('a', 'allowed', { allow: {} }), false);
});

test('an ask of OpenCode has no time of its own: only Claude\'s asks count down', () => {
  assert.equal(isTimedAsk({ source: 'Claude' }), true);
  assert.equal(isTimedAsk({}), true, 'an ask without a source is Claude\'s');
  assert.equal(isTimedAsk({ source: 'OpenCode' }), false);
});

test('with choices only, "Something else" is not one of the rows', () => {
  const question = { text: 'Which?', several: false, choices: [{ name: 'Blue', explains: 'a' }, { name: 'Green', explains: 'b' }] };
  assert.deepEqual(choiceRows(question, { choicesOnly: false }).map((r) => r.name), ['Blue', 'Green', 'Something else']);
  assert.deepEqual(choiceRows(question, { choicesOnly: true }).map((r) => r.name), ['Blue', 'Green']);
  assert.equal(choiceRows(question, { choicesOnly: true }).some((r) => r.other), false);
});

test('while the PC is away: "Nothing was sent" only when nothing left; a lost answer says only that the PC is being looked for', () => {
  assert.equal(awayLineOf(undefined), 'Looking for your PC. Nothing was sent.');
  assert.equal(awayLineOf({ phase: 'sending' }), 'Looking for your PC.', 'it may have gone out');
  assert.equal(awayLineOf({ phase: 'lost' }), 'Looking for your PC.', 'the connection ended while it was on its way');
});

test('only a list that came after the loss, while the PC is ready, may decide a lost answer', async () => {
  const timers = fakeTimers();
  const answerer = createAnswerer({ send: async () => ({ ok: false, code: 'LOST' }), after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' });
  await new Promise((r) => setImmediate(r));
  const waiting = { asks: [{ id: 'a', source: 'OpenCode' }] };
  answerer.reconcile(waiting, { readyNow: true, listAt: 0 });
  assert.equal(answerer.state('a').phase, 'lost', 'a list from before the loss says nothing new');
  answerer.reconcile(waiting, { readyNow: false, listAt: Number.MAX_SAFE_INTEGER });
  assert.equal(answerer.state('a').phase, 'lost', 'the PC is not ready: the list is not read yet');
  answerer.reconcile(waiting, { readyNow: true, listAt: Number.MAX_SAFE_INTEGER });
  assert.equal(answerer.state('a'), undefined, 'the list came after, and the ask waits: it may be answered again');
});

test('an OpenCode answer has 20 seconds for the PC; Claude\'s keeps 5, and the request keeps the default limit', async () => {
  assert.deepEqual(answerLimitsOf('OpenCode'), { unsureMs: OPENCODE_ANSWER_MS, requestMs: OPENCODE_ANSWER_MS });
  assert.equal(OPENCODE_ANSWER_MS, 20_000);
  assert.deepEqual(answerLimitsOf('Claude'), { unsureMs: 5000, requestMs: undefined });
  assert.deepEqual(answerLimitsOf(undefined), { unsureMs: 5000, requestMs: undefined });
  const timers = fakeTimers();
  const sent = [];
  const answerer = createAnswerer({ send: (...args) => { sent.push(args); return deferred().promise; }, after: timers.after, onChange() {} });
  answerer.submit('a', 'allowed', { allow: {} }, { source: 'OpenCode' });
  assert.deepEqual(sent[0][2], { timeoutMs: OPENCODE_ANSWER_MS });
  timers.fire(5000);
  assert.equal(answerer.state('a').phase, 'sending', 'five seconds are not too short for OpenCode');
  timers.fire(OPENCODE_ANSWER_MS);
  assert.equal(answerer.state('a').phase, 'unsure', 'after 20 seconds it is not sure');
});

test('the result of a lost answer: none while the list is not read after the loss; "Too late" when the ask is gone', () => {
  const waiting = true, none = false;
  assert.equal(answerKeyOf({ state: { phase: 'lost' }, waiting, listFresh: false }), null, 'the old list says nothing');
  assert.equal(answerKeyOf({ state: { phase: 'lost' }, waiting, listFresh: true }), null, 'it still waits: the page answers again');
  assert.equal(answerKeyOf({ state: { phase: 'lost' }, waiting: none, listFresh: true }), 'late');
  assert.equal(answerKeyOf({ ending: 'ASK_ALLOWED', state: { phase: 'lost', kind: 'allowed' }, waiting: none, listFresh: true, sentKind: 'allowed' }), 'allowed', 'the list\'s word');
  assert.equal(answerKeyOf({ state: { phase: 'acked', kind: 'denied' }, waiting: none, listFresh: false }), 'denied');
  assert.equal(answerKeyOf({ state: undefined, waiting, listFresh: false }), null);
  assert.equal(answerKeyOf({ state: undefined, waiting: none, listFresh: false }), 'late');
});

test('a slow OpenCode answer says "OpenCode takes a moment." after 5 seconds; Claude\'s never does', () => {
  assert.equal(slowLineOf({ state: { phase: 'sending' }, source: 'OpenCode', sentAt: 0, nowAt: 4999 }), null);
  assert.equal(slowLineOf({ state: { phase: 'sending' }, source: 'OpenCode', sentAt: 0, nowAt: 5000 }), 'OpenCode takes a moment.');
  assert.equal(slowLineOf({ state: { phase: 'sending' }, source: 'Claude', sentAt: 0, nowAt: 9000 }), null);
  assert.equal(slowLineOf({ state: { phase: 'acked' }, source: 'OpenCode', sentAt: 0, nowAt: 9000 }), null);
});

test('while an answer is on its way only the pressed button says "Sending…"; the other keeps its word and is dimmed', () => {
  const sendingDeny = { phase: 'sending', kind: 'denied' };
  assert.deepEqual(buttonWordOf('denied', sendingDeny, 'Deny'), { word: 'Sending…', dim: false });
  assert.deepEqual(buttonWordOf('allowed', sendingDeny, 'Hold to allow'), { word: 'Hold to allow', dim: true });
  assert.deepEqual(buttonWordOf('allowed', undefined, 'Hold to allow'), { word: 'Hold to allow', dim: false });
});
