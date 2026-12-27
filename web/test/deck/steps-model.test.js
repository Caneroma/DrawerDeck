// A button of several steps: what its key says while its run goes, and what its sheet lists and offers. The steps come with the
// PC's run (MacroRun.steps); a button with no run that has steps shows as any button. Words come from the PC's names and
// reasons, as text only. Pure: tested without a page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { latestStepsRun, stepsView, sheetRows, sheetActions, notReadyStep, notReadyRows, viewRow, scrollToShow, stepsSayOf, DONE_MS } from '../../public/js/deck/steps-model.js';

const PC = 1_800_000_000_000;
const names = ['Open OBS', 'Wait 3 seconds', 'Press Ctrl F9', 'Run a script'];
const step = (name, state, reason = '') => ({ name, state, reason });
const run = (id, state, steps, more = {}) => ({ runId: id, macroId: 'stream', state, steps, startedAtMs: PC - 10_000, finishedAtMs: 0, stopped: false, ...more });
const RUNNING = 'MACRO_RUN_STATE_RUNNING', OK = 'MACRO_RUN_STATE_SUCCEEDED', FAILED = 'MACRO_RUN_STATE_FAILED';
const ST = { WAITING: 'RUN_STEP_STATE_WAITING', RUNNING: 'RUN_STEP_STATE_RUNNING', DONE: 'RUN_STEP_STATE_DONE', FAILED: 'RUN_STEP_STATE_FAILED', SKIPPED: 'RUN_STEP_STATE_SKIPPED' };

test('the run that counts is the newest one of this button that has steps', () => {
  const older = run('a', OK, [step('Open OBS', ST.DONE)], { startedAtMs: PC - 99_000 });
  const newer = run('b', RUNNING, [step('Open OBS', ST.RUNNING), step('Wait 3 seconds', ST.WAITING)], { startedAtMs: PC - 1000 });
  const plain = { runId: 'c', macroId: 'stream', state: RUNNING, steps: [], startedAtMs: PC };
  const other = run('d', RUNNING, [step('x', ST.RUNNING)], { macroId: 'elsewhere', startedAtMs: PC });
  assert.equal(latestStepsRun([older, plain, newer, other], 'stream').runId, 'b');
  assert.equal(latestStepsRun([plain], 'stream'), null);
  assert.equal(latestStepsRun(undefined, 'stream'), null);
});

test('while it runs the key says "1 of 4" and the step\'s name, and the line along its foot grows with the steps', () => {
  const v = stepsView({ run: run('a', RUNNING, [step(names[0], ST.RUNNING), ...names.slice(1).map((n) => step(n, ST.WAITING))]), pcNow: PC, seen: true });
  assert.equal(v.state, 'running');
  assert.equal(v.word, '1 of 4, Open OBS');
  assert.equal(v.progress, 0.25);
});

test('at the third step it says "3 of 4" with that step\'s name, and the line is three quarters along', () => {
  const steps = [step(names[0], ST.DONE), step(names[1], ST.DONE), step(names[2], ST.RUNNING), step(names[3], ST.WAITING)];
  const v = stepsView({ run: run('a', RUNNING, steps), pcNow: PC, seen: true });
  assert.equal(v.word, '3 of 4, Press Ctrl F9');
  assert.equal(v.progress, 0.75);
});

test('a run that succeeded says Done for two seconds, then the button is at rest again', () => {
  assert.equal(DONE_MS, 2000);
  const steps = names.map((n) => step(n, ST.DONE));
  const finished = run('a', OK, steps, { finishedAtMs: PC - 500 });
  assert.equal(stepsView({ run: finished, pcNow: PC, seen: true }).word, 'Done');
  assert.equal(stepsView({ run: finished, pcNow: PC, seen: true }).progress, 1);
  assert.equal(stepsView({ run: { ...finished, finishedAtMs: PC - 2500 }, pcNow: PC, seen: true }).state, 'none');
});

test('a step that failed: the red lamp, "Stopped at step 3", and the reason is kept for the sheet', () => {
  const steps = [step(names[0], ST.DONE), step(names[1], ST.DONE), step(names[2], ST.FAILED, 'OBS was not in front, so the keys did not reach it.'), step(names[3], ST.WAITING)];
  const v = stepsView({ run: run('a', FAILED, steps, { finishedAtMs: PC }), pcNow: PC, seen: true });
  assert.equal(v.state, 'stopped');
  assert.equal(v.word, 'Stopped at step 3');
  assert.equal(v.lamp, true);
  assert.equal(v.sheet, true);
  assert.equal(v.index, 3);
});

test('a run the person ended says "You stopped it", without the red lamp', () => {
  const steps = [step(names[0], ST.DONE), step(names[1], ST.RUNNING), step(names[2], ST.WAITING), step(names[3], ST.WAITING)];
  const v = stepsView({ run: run('a', FAILED, steps, { stopped: true, finishedAtMs: PC }), pcNow: PC, seen: true });
  assert.equal(v.word, 'You stopped it');
  assert.equal(v.lamp, false);
  assert.equal(v.sheet, true);
});

test('a run that was not seen on this device (it ended before the page looked) shows nothing', () => {
  const failed = run('a', FAILED, [step(names[0], ST.FAILED, 'x')], { finishedAtMs: PC - 5000 });
  assert.equal(stepsView({ run: failed, pcNow: PC, seen: false }).state, 'none');
});

test('a button that could not run (NOT_READY): "Not ready", and the PC\'s sentence, nothing ran', () => {
  const v = stepsView({ run: null, refused: 'Not ready: OBS is not on this PC.', pcNow: PC, seen: false });
  assert.equal(v.state, 'notready');
  assert.equal(v.word, 'Not ready');
  assert.equal(v.sentence, 'Not ready: OBS is not on this PC.');
  assert.equal(v.lamp, true);
});

test('the sheet lists every step with its state: done, running now, stopped here with the reason, not run', () => {
  const steps = [step(names[0], ST.DONE), step(names[1], ST.DONE), step(names[2], ST.FAILED, 'OBS was not in front, so the keys did not reach it.'), step(names[3], ST.SKIPPED)];
  const rows = sheetRows(run('a', FAILED, steps));
  assert.deepEqual(rows.map((r) => [r.name, r.tone, r.note]), [
    ['Open OBS', 'ok', 'Done'],
    ['Wait 3 seconds', 'ok', 'Done'],
    ['Press Ctrl F9', 'bad', 'OBS was not in front, so the keys did not reach it.'],
    ['Run a script', 'off', 'Not run'],
  ]);
  const running = sheetRows(run('b', RUNNING, [step(names[0], ST.RUNNING), step(names[1], ST.WAITING)]));
  assert.equal(running[0].note, 'Running now');
  assert.equal(running[1].note, 'Not run');
});

test('a step name or reason from the PC is kept as the words it is, never read as markup', () => {
  const rows = sheetRows(run('a', FAILED, [step('<img src=x onerror=alert(1)>', ST.FAILED, '<b>no</b>')]));
  assert.equal(rows[0].name, '<img src=x onerror=alert(1)>');
  assert.equal(rows[0].note, '<b>no</b>');
});

test('the sheet offers Stop while it runs, Try step 3 again and Start over after a failure, and Check again when nothing ran', () => {
  const running = stepsView({ run: run('a', RUNNING, [step(names[0], ST.RUNNING)]), pcNow: PC, seen: true });
  assert.deepEqual(sheetActions(running), [{ kind: 'stop' }]);
  const failed = stepsView({ run: run('a', FAILED, [step(names[0], ST.DONE), step(names[1], ST.DONE), step(names[2], ST.FAILED, 'x')], { finishedAtMs: PC }), pcNow: PC, seen: true });
  assert.deepEqual(sheetActions(failed), [{ kind: 'from', step: 3, words: 'Try step 3 again' }, { kind: 'from', step: 1, words: 'Start over' }]);
  const refused = stepsView({ run: null, refused: 'Not ready: OBS is not on this PC.', pcNow: PC, seen: false });
  assert.deepEqual(sheetActions(refused), [{ kind: 'from', step: 1, words: 'Check again' }]);
  assert.deepEqual(sheetActions(stepsView({ run: null, pcNow: PC, seen: false })), []);
});

const SENTENCE = 'Not ready: OBS is not on this PC.';

test('a step that cannot work is the only one whose name holds the thing the sentence names (OBS: "Open OBS")', () => {
  assert.equal(notReadyStep(names, SENTENCE), 0);
  assert.equal(notReadyStep(['Open OBS', 'Open Notepad'], 'Not ready: Notepad is not on this PC.'), 1, '"Open" alone names nothing');
});

test('no step is marked when the sentence names none of them, or two of them', () => {
  assert.equal(notReadyStep(names, 'Not ready: a key is wrong.'), -1);
  assert.equal(notReadyStep(['Open OBS', 'Close OBS'], SENTENCE), -1, 'two steps hold OBS: which one is not clear');
  assert.equal(notReadyStep([], SENTENCE), -1);
  assert.equal(notReadyStep(undefined, SENTENCE), -1);
});

test('before a run, the sheet lists every step: the one that cannot work red with the cross, the others soft "Not run"', () => {
  const rows = notReadyRows(names, SENTENCE);
  assert.deepEqual(rows.map((r) => r.name), names);
  assert.deepEqual(rows.map((r) => r.tone), ['bad', 'off', 'off', 'off']);
  assert.equal(rows[0].note, 'Not ready');
  assert.equal(rows[1].note, 'Not run');
});

test('with no step marked, every step is soft "Not run"', () => {
  assert.deepEqual(notReadyRows(names, 'Not ready: a key is wrong.').map((r) => r.tone), ['off', 'off', 'off', 'off']);
});

test('the not-ready view says nothing ran only when the PC sent step names', () => {
  assert.equal(stepsView({ refused: SENTENCE, names }).nothing, true);
  assert.equal(stepsView({ refused: SENTENCE, names: [] }).nothing, false, 'an older PC sends no names: the sheet is as it was');
  assert.equal(stepsView({ refused: SENTENCE }).nothing, false);
});

test('a name from the PC is text: markup in a name or the sentence stays as words', () => {
  const rows = notReadyRows(['<b>Open OBS</b>'], SENTENCE);
  assert.equal(rows[0].name, '<b>Open OBS</b>');
});

test('the thing the sentence names is the words between "Not ready: " and " is not on this PC." or " can\'t be brought forward on this PC."', () => {
  assert.equal(notReadyStep(['Open OBS'], 'Not ready: OBS can\'t be brought forward on this PC.'), 0);
  assert.equal(notReadyStep(['Open OBS'], 'Not ready: OBS cannot start.'), -1, 'another form names no step');
  assert.equal(notReadyStep(['Open OBS'], 'Not ready, OBS is missing.'), -1, 'no "Not ready: " before it: the sentence is of another form');
  assert.equal(notReadyStep(['Open OBS'], 'OBS is not on this PC.'), -1);
});

test('a sentence that does not name one whole thing marks no step: "Google Chrome" is not "Google Drive"', () => {
  const names = ['Start my browser', 'Open Google Drive'];
  assert.equal(notReadyStep(names, 'Not ready: Google Chrome is not on this PC.'), -1);
  assert.equal(notReadyStep(['Start my browser', 'Open Google Chrome'], 'Not ready: Google Chrome is not on this PC.'), 1);
});

test('two steps with the same program: none is marked, the PC cannot say which one', () => {
  assert.equal(notReadyStep(['Open OBS', 'Close OBS'], 'Not ready: OBS is not on this PC.'), -1);
});

test('a thing with a dot or a plus in it is kept whole: "Notepad++" is not "Notepad"', () => {
  assert.equal(notReadyStep(['Open Notepad', 'Open Notepad++'], 'Not ready: Notepad++ is not on this PC.'), 1);
  assert.equal(notReadyStep(['Open Notepad', 'Wait 3 seconds'], 'Not ready: Notepad++ is not on this PC.'), -1);
});

test('upper and lower case do not matter, and the words must start and end at word limits', () => {
  assert.equal(notReadyStep(['Open OBS'], 'not ready: obs is not on this pc'), 0);
  assert.equal(notReadyStep(['Open OBSidian'], 'Not ready: OBS is not on this PC.'), -1);
});

test('an empty step name is never marked, and an empty thing marks none', () => {
  assert.equal(notReadyStep(['', 'Open OBS'], 'Not ready: OBS is not on this PC.'), 1);
  assert.equal(notReadyStep(['', ''], 'Not ready:  is not on this PC.'), -1);
  assert.equal(notReadyStep([undefined, 'Open OBS'], 'Not ready: OBS is not on this PC.'), 1);
});

test('only the two sentences of the PC name a thing: other "Not ready" sentences mark no step', () => {
  const names = ['Press keys', 'Open links', 'Read the sound'];
  assert.equal(notReadyStep(names, 'Not ready: keys can\'t be pressed on this PC.'), -1);
  assert.equal(notReadyStep(names, 'Not ready: links can\'t be opened on this PC.'), -1);
  assert.equal(notReadyStep(names, 'Not ready: the sound can\'t be read on this PC.'), -1);
  assert.equal(notReadyStep(['Open OBS'], 'Not ready: OBS is not on this PC.'), 0);
  assert.equal(notReadyStep(['Open OBS'], 'Not ready: OBS can\'t be brought forward on this PC.'), 0);
});

test('a run that starts at a later step: the step it is on is the running one, not the first step', () => {
  const st = (name, state, reason = '') => ({ name, state, reason });
  const later = run('a', RUNNING, [st(names[0], ST.SKIPPED, 'Not run again.'), st(names[1], ST.WAITING), st(names[2], ST.RUNNING), st(names[3], ST.WAITING)]);
  assert.equal(stepsView({ run: later, pcNow: PC, seen: true }).word, '3 of 4, Press Ctrl F9');
  const waiting = run('b', RUNNING, [st(names[0], ST.SKIPPED, 'Not run again.'), st(names[1], ST.SKIPPED, 'Not run again.'), st(names[2], ST.WAITING), st(names[3], ST.WAITING)]);
  assert.equal(stepsView({ run: waiting, pcNow: PC, seen: true }).word, '3 of 4, Press Ctrl F9', 'before the first one runs, the first waiting step is the one');
  assert.deepEqual(sheetRows(waiting).slice(0, 2).map((r) => [r.tone, r.note]), [['off', 'Not run again.'], ['off', 'Not run again.']]);
});

test('a run a person stopped: the running step is failed with "Stopped by a person.", the rest not run, and it says "You stopped it"', () => {
  const st = (name, state, reason = '') => ({ name, state, reason });
  const stopped = run('c', FAILED, [st(names[0], ST.DONE), st(names[1], ST.FAILED, 'Stopped by a person.'), st(names[2], ST.SKIPPED), st(names[3], ST.SKIPPED)], { stopped: true });
  const v = stepsView({ run: stopped, pcNow: PC, seen: true });
  assert.equal(v.word, 'You stopped it');
  assert.equal(v.lamp, false, 'no red lamp for a stop by a person');
  assert.deepEqual(sheetRows(stopped).map((r) => [r.tone, r.note]), [['ok', 'Done'], ['bad', 'Stopped by a person.'], ['off', 'Not run'], ['off', 'Not run']]);
});

test('the row the list brings into view: the running step while a run goes; the red step when the sheet opens after a failure or a refusal', () => {
  const rows = (tones) => tones.map((tone, i) => ({ name: `s${i + 1}`, tone, note: '' }));
  const running = rows(['ok', 'ok', 'ok', 'ok', 'run', 'off', 'off']);
  assert.equal(viewRow({ state: 'running', index: 5, rows: running, opened: false }), 4, 'the step that runs is brought into view');
  const failed = rows(['ok', 'ok', 'ok', 'ok', 'ok', 'ok', 'ok', 'ok', 'bad', 'off', 'off', 'off']);
  assert.equal(viewRow({ state: 'stopped', index: 9, rows: failed, opened: true }), 8, 'the red step is in view when the sheet opens');
  assert.equal(viewRow({ state: 'stopped', index: 9, rows: failed, opened: false }), -1, 'a list that is already open is not moved for the failure');
  const refused = rows(['bad', 'off', 'off']);
  assert.equal(viewRow({ state: 'notready', index: 0, rows: refused, opened: true }), 0);
  assert.equal(viewRow({ state: 'done', index: 0, rows: rows(['ok']), opened: true }), -1);
});

test('where the list scrolls to show a row: clear of the 32px soft edge where more follows, 4px where nothing does', () => {
  // a row below the view, with more below: it stands 36px above the list's lower end, so the edge does not fade it
  assert.equal(scrollToShow({ top: 500, bottom: 556, scrollTop: 0, height: 300, above: false, below: true }), 556 + 36 - 300);
  // the same row, nothing below: 4px is enough
  assert.equal(scrollToShow({ top: 500, bottom: 556, scrollTop: 0, height: 300, above: false, below: false }), 556 + 4 - 300);
  // a row above the view, with more above: it stands 36px below the top edge
  assert.equal(scrollToShow({ top: 100, bottom: 156, scrollTop: 200, height: 300, above: true, below: true }), 100 - 36);
  assert.equal(scrollToShow({ top: 100, bottom: 156, scrollTop: 200, height: 300, above: false, below: true }), 100 - 4);
  // a row already clear of the edges moves nothing
  assert.equal(scrollToShow({ top: 150, bottom: 206, scrollTop: 100, height: 300, above: true, below: true }), 100);
  // the first row of a list with more below: the top needs no room above it when the list is at its top
  assert.equal(scrollToShow({ top: 2, bottom: 58, scrollTop: 0, height: 300, above: false, below: true }), 0);
});

// what a steps button says to the screen reader's line when it changes: each word once, and again only after the line went back
// to nothing (a run ends, another starts). `accepted` is a press the PC accepted: "Sent", whatever the run shows yet.
test('the words of a steps button reach the line once: Sent, Done, Stopped at step 2, You stopped it, Not ready', () => {
  let said = null;
  const step = (view, accepted = false) => { const r = stepsSayOf(said, view, accepted); said = r.next; return r.say; };
  const running = { state: 'running', word: '1 of 4, Open OBS' };
  const done = { state: 'done', word: 'Done' };
  const stopped2 = { state: 'stopped', word: 'Stopped at step 2' };
  const you = { state: 'stopped', word: 'You stopped it' };
  const notReady = { state: 'notready', word: 'Not ready' };
  assert.equal(step(running, true), 'Sent', 'the press is accepted');
  assert.equal(step(running, false), null, 'the run goes on: nothing more');
  assert.equal(step(done), 'Done');
  assert.equal(step(done), null, 'a repaint says nothing again');
  assert.equal(step({ state: 'none', word: '' }), null, 'the line goes back to nothing when the view does');
  assert.equal(step(stopped2), 'Stopped at step 2');
  assert.equal(step(stopped2), null);
  assert.equal(step(running), null);
  assert.equal(step(you), 'You stopped it');
  assert.equal(step(notReady), 'Not ready');
  assert.equal(step(notReady), null);
});

test('a second run that ends the same way is said again', () => {
  let said = null;
  const step = (view) => { const r = stepsSayOf(said, view, false); said = r.next; return r.say; };
  assert.equal(step({ state: 'done', word: 'Done' }), 'Done');
  assert.equal(step({ state: 'none', word: '' }), null);
  assert.equal(step({ state: 'running', word: '1 of 4, Open OBS' }), null);
  assert.equal(step({ state: 'done', word: 'Done' }), 'Done', 'the next Done is news');
});
