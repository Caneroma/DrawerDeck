import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as model from '../../public/js/deck/model.js';
import { pagesOf, nearestColour, pictureFor, failWords, createRunMemory, keyView, readingsOf, gauge } from '../../public/js/deck/model.js';

const RUNNING = 'MACRO_RUN_STATE_RUNNING';
const OK = 'MACRO_RUN_STATE_SUCCEEDED';
const FAILED = 'MACRO_RUN_STATE_FAILED';
const TIMED = 'MACRO_RUN_STATE_TIMED_OUT';

const run = (runId, macroId, state, extra = {}) => ({ runId, macroId, state, startedAtMs: 0, error: '', ...extra });

test('pagesOf: no catalog or no buttons gives no pages', () => {
  assert.deepEqual(pagesOf(null), []);
  assert.deepEqual(pagesOf(undefined), []);
  assert.deepEqual(pagesOf({ macros: [] }), []);
});

test('pagesOf: buttons without a group come first as Buttons, then groups in first-seen order', () => {
  const macros = [
    { id: 'a', group: 'Work' },
    { id: 'b', group: '' },
    { id: 'c', group: 'Play' },
    { id: 'd', group: 'Work' },
    { id: 'e' },
  ];
  const pages = pagesOf({ macros });
  assert.deepEqual(pages.map((p) => p.name), ['Buttons', 'Work', 'Play']);
  assert.deepEqual(pages[0].macros.map((m) => m.id), ['b', 'e']);
  assert.deepEqual(pages[1].macros.map((m) => m.id), ['a', 'd']);
  assert.deepEqual(pages[2].macros.map((m) => m.id), ['c']);
});

test('pagesOf: a catalog with only grouped buttons has no Buttons page', () => {
  const pages = pagesOf({ macros: [{ id: 'a', group: 'Work' }] });
  assert.deepEqual(pages.map((p) => p.name), ['Work']);
});

test('nearestColour: the fixed colours, in any case', () => {
  assert.equal(nearestColour('#DAFA9C'), 'green');
  assert.equal(nearestColour('#5eead4'), 'cyan');
  assert.equal(nearestColour('#60A5FA'), 'blue');
  assert.equal(nearestColour('#FBBF24'), 'amber');
  assert.equal(nearestColour('#F87171'), 'coral');
  assert.equal(nearestColour('#C4B5FD'), 'violet');
  assert.equal(nearestColour('#F9A8D4'), 'coral');
  assert.equal(nearestColour('#A3A599'), 'slate');
});

test('nearestColour: greys and things that are not colours are slate', () => {
  assert.equal(nearestColour('#808080'), 'slate');
  assert.equal(nearestColour('#FFFFFF'), 'slate');
  assert.equal(nearestColour(''), 'slate');
  assert.equal(nearestColour(undefined), 'slate');
  assert.equal(nearestColour('red'), 'slate');
});

test('nearestColour: other colours go to the nearest hue', () => {
  assert.equal(nearestColour('#FF0000'), 'coral');
  assert.equal(nearestColour('#FFFF00'), 'amber');
  assert.equal(nearestColour('#00FF00'), 'green');
  assert.equal(nearestColour('#00FFFF'), 'cyan');
  assert.equal(nearestColour('#0000FF'), 'violet');
  assert.equal(nearestColour('#FF00FF'), 'violet');
});

test('pictureFor: the picture for each symbol', () => {
  const pic = (icon) => pictureFor({ icon });
  assert.equal(pic('▶'), 'play');
  assert.equal(pic('▸'), 'play');
  assert.equal(pic('◀'), 'skip-back');
  assert.equal(pic('«'), 'skip-back');
  assert.equal(pic('»'), 'skip-forward');
  assert.equal(pic('+'), 'speaker-high');
  assert.equal(pic('−'), 'speaker-low');
  assert.equal(pic('×'), 'speaker-slash');
  assert.equal(pic('●'), 'record');
  assert.equal(pic('◉'), 'record');
  assert.equal(pic('○'), 'record');
  assert.equal(pic('■'), 'stop-circle');
  assert.equal(pic('▲'), 'arrow-up');
  assert.equal(pic('↑'), 'arrow-up');
  assert.equal(pic('⬆'), 'arrow-up');
  assert.equal(pic('⇧'), 'arrow-up');
  assert.equal(pic('^'), 'arrow-up');
  assert.equal(pic('▼'), 'arrow-down');
  assert.equal(pic('↓'), 'arrow-down');
  assert.equal(pic('⬇'), 'arrow-down');
  assert.equal(pic('⇥'), 'arrow-right');
  assert.equal(pic('↵'), 'check');
  assert.equal(pic('↻'), 'arrow-clockwise');
  assert.equal(pic('>_'), 'terminal-window');
  assert.equal(pic('@'), 'globe');
  assert.equal(pic('/'), 'code');
  assert.equal(pic('|'), 'code');
  assert.equal(pic('▤'), 'folder');
  assert.equal(pic('▣'), 'app-window');
  assert.equal(pic('?'), 'lightbulb');
  assert.equal(pic('!'), 'bell');
  assert.equal(pic('$'), 'lightning');
  assert.equal(pic('%'), 'flask');
  assert.equal(pic('#'), 'stack');
  assert.equal(pic('&'), 'stack');
  assert.equal(pic('='), 'stack');
  assert.equal(pic('~'), 'broom');
});

test('pictureFor: unknown symbols are a star, or a globe when the macro has a site icon', () => {
  assert.equal(pictureFor({ icon: 'D' }), 'star');
  assert.equal(pictureFor({ icon: '' }), 'star');
  assert.equal(pictureFor({}), 'star');
  assert.equal(pictureFor({ icon: 'D', iconHash: '0123456789abcdef' }), 'globe');
  assert.equal(pictureFor({ icon: '', iconHash: '0123456789abcdef' }), 'globe');
});

test('failWords: a run that timed out says so, whatever its error', () => {
  assert.equal(failWords({ state: TIMED, error: 'anything' }), 'Took too long');
});

test('failWords: a missing program says Not installed, a start error says Cannot run it, all else Failed', () => {
  assert.equal(failWords({ state: FAILED, error: 'Interpreter not found: python' }), 'Not installed');
  assert.equal(failWords({ state: FAILED, error: 'No such file or directory' }), 'Not installed');
  assert.equal(failWords({ state: FAILED, error: 'program not found' }), 'Not installed');
  assert.equal(failWords({ state: FAILED, error: 'failed to start the process' }), 'Cannot run it');
  assert.equal(failWords({ state: FAILED, error: 'exit code 3' }), 'Failed');
  assert.equal(failWords({ state: FAILED, error: '' }), 'Failed');
});

test('failWords: never returns the PC text itself', () => {
  const words = failWords({ state: FAILED, error: 'C:\\secret\\token=abc' });
  assert.equal(words, 'Failed');
});

test('run memory: runs that were already finished when the page first looks are old and show nothing', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', OK)], 1000);
  assert.equal(m.look('a', 1000).state, 'ready');
  m.update([run('r1', 'a', OK)], 2000);
  assert.equal(m.look('a', 2000).state, 'ready');
  m.update([run('r1', 'a', OK), run('r0', 'a', FAILED, { error: 'exit code 1' })], 2500);
  assert.equal(m.look('a', 60000).state, 'failed');
});

test('run memory: a run already running at the first look counts from now, and shows after 250 ms', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  assert.equal(m.look('a', 1000).state, 'ready');
  assert.equal(m.look('a', 1249).state, 'ready');
  assert.deepEqual(m.look('a', 1250), { state: 'running', seconds: 0, word: '' });
  assert.equal(m.look('a', 2000).seconds, 1);
  assert.equal(m.look('a', 3000).seconds, 2);
});

test('run memory: a quick success shows sent for 900 ms', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', OK)], 1100);
  assert.equal(m.look('a', 1100).state, 'sent');
  assert.equal(m.look('a', 1999).state, 'sent');
  assert.equal(m.look('a', 2000).state, 'ready');
});

test('run memory: a success that was shown as running shows done for 1600 ms', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', OK)], 1500);
  assert.deepEqual(m.look('a', 1500), { state: 'done', seconds: 0, word: 'Done' });
  assert.equal(m.look('a', 3099).state, 'done');
  assert.equal(m.look('a', 3100).state, 'ready');
});

test('run memory: a failure stays until pressed or until a new run of the same button', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', FAILED, { error: 'Interpreter not found' })], 1500);
  assert.deepEqual(m.look('a', 1500), { state: 'failed', seconds: 0, word: 'Not installed' });
  assert.equal(m.look('a', 600000).state, 'failed');
  m.pressed('a');
  assert.equal(m.look('a', 600001).state, 'ready');
});

test('run memory: a run that timed out shows Took too long, and a new run replaces it', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', TIMED)], 90000);
  assert.equal(m.look('a', 90000).word, 'Took too long');
  m.update([run('r1', 'a', TIMED), run('r2', 'a', RUNNING, { startedAtMs: 5 })], 91000);
  assert.equal(m.look('a', 91000).state, 'ready');
  assert.equal(m.look('a', 91250).state, 'running');
});

test('run memory: a refused press shows the words until pressed', () => {
  const m = createRunMemory();
  m.refused('a', 'Failed');
  assert.deepEqual(m.look('a', 5000), { state: 'failed', seconds: 0, word: 'Failed' });
  m.pressed('a');
  assert.equal(m.look('a', 5001).state, 'ready');
});

test('run memory: a long run still shows its end', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 0);
  assert.equal(m.look('a', 3_000_000).seconds, 3000);
  m.update([run('r1', 'a', OK)], 3_600_000);
  assert.equal(m.look('a', 3_600_000).state, 'done');
});

test('run memory: a program that was open before this page looked shows the time since the PC started it', () => {
  const m = createRunMemory();
  // this device's clock is 10_000; the PC's is 5_000_000, and the run started 3753 s before that
  m.update([run('r1', 'a', RUNNING, { startedAtMs: 1_247_000 })], 10_000, 5_000_000);
  assert.deepEqual(m.look('a', 10_000), { state: 'running', seconds: 3753, word: '' });
  assert.equal(model.keyView({}, m.look('a', 10_000), 'star').time, '1:02:33');
  assert.equal(m.look('a', 11_000).seconds, 3754);
});

test('run memory: a run that has only just started counts from when this page saw it', () => {
  const m = createRunMemory();
  // a clock that is a second or so off changes nothing about a press
  m.update([run('r1', 'a', RUNNING, { startedAtMs: 4_998_500 })], 10_000, 5_000_000);
  assert.equal(m.look('a', 10_000).state, 'ready');
  assert.equal(m.look('a', 10_250).state, 'running');
});

test('run memory: several open programs wake the page once a second between them', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1100);
  m.update([run('r1', 'a', RUNNING), run('r2', 'b', RUNNING)], 1400);
  m.update([run('r1', 'a', RUNNING), run('r2', 'b', RUNNING), run('r3', 'c', RUNNING)], 1700);
  const wakes = [];
  for (let now = 2000; now < 6000; now += m.next(now)) wakes.push(now);
  assert.deepEqual(wakes, [2000, 3000, 4000, 5000]);
  // and every time beside Running has moved on at each of them
  assert.deepEqual(['a', 'b', 'c'].map((id) => m.look(id, 5000).seconds), [4, 4, 4]);
});

test('run memory: a button takes no second press while one is on its way', () => {
  const m = createRunMemory();
  assert.equal(m.holds('a'), false);
  m.pressed('a');
  assert.equal(m.holds('a'), true);
  assert.equal(m.holds('b'), false);
  m.answered('a');
  assert.equal(m.holds('a'), false);
});

test('run memory: a button whose run has not ended takes no press, also before it shows as running', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  assert.equal(m.look('a', 1000).state, 'ready');
  assert.equal(m.holds('a'), true);
  m.update([run('r1', 'a', OK)], 1100);
  assert.equal(m.holds('a'), false);
});

test('run memory: next() gives the time to the next change by itself, or null', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  assert.equal(m.next(1000), 250);
  assert.equal(m.next(1250), 750);
  m.update([run('r1', 'a', OK)], 1500);
  assert.equal(m.next(1500), 1600);
  assert.equal(m.next(3100), null);
});

test('run memory: next() counts the sent window', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', OK)], 1100);
  assert.equal(m.next(1100), 900);
});

test('run memory: events() reports only the runs this device started, once', () => {
  const m = createRunMemory();
  m.update([run('r0', 'b', RUNNING)], 1000);
  m.started('r0');
  m.update([run('r0', 'b', FAILED, { error: 'exit code 1' }), run('x', 'c', RUNNING)], 2000);
  assert.deepEqual(m.events(), [{ macroId: 'b', ok: false }]);
  assert.deepEqual(m.events(), []);
  m.update([run('x', 'c', OK)], 2100);
  assert.deepEqual(m.events(), []);
});

test('run memory: a started run that finished before started() was called is still reported', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', OK)], 1100);
  m.started('r1');
  assert.deepEqual(m.events(), [{ macroId: 'a', ok: true }]);
});

test('run memory: after a rest, a run that was running and has ended shows its end from then', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.rest();
  m.update([run('r1', 'a', OK)], 60000);
  assert.equal(m.look('a', 60000).state, 'done');
  assert.equal(m.look('a', 61599).state, 'done');
  assert.equal(m.look('a', 61600).state, 'ready');
});

test('run memory: after a rest, an unseen finished run is old, unless this device started it', () => {
  const m = createRunMemory();
  m.update([], 1000);
  m.rest();
  m.started('r2');
  m.update([run('r1', 'a', FAILED, { error: 'exit code 1' }), run('r2', 'b', OK)], 5000);
  assert.equal(m.look('a', 5000).state, 'ready');
  assert.equal(m.look('b', 5000).state, 'sent');
  assert.deepEqual(m.events(), [{ macroId: 'b', ok: true }]);
  // only the first list after the rest is judged that way
  m.update([run('r1', 'a', FAILED), run('r2', 'b', OK), run('r3', 'c', OK)], 6000);
  assert.equal(m.look('c', 6000).state, 'sent');
});

test('run memory: a running run that left the list is ready again, a failed one stays', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING), run('r2', 'b', RUNNING)], 1000);
  m.update([run('r1', 'a', RUNNING), run('r2', 'b', FAILED, { error: 'exit code 1' })], 2000);
  m.update([], 3000);   // the PC program started again
  assert.equal(m.look('a', 3000).state, 'ready');
  assert.equal(m.look('b', 3000).state, 'failed');
  assert.equal(m.next(3000), null);
});

test('run memory: a failure gives way to a newer run of the same button that finished during a rest', () => {
  const m = createRunMemory();
  m.update([run('r1', 'a', RUNNING)], 1000);
  m.update([run('r1', 'a', FAILED, { error: 'exit code 1' })], 2000);
  m.rest();
  m.update([run('r1', 'a', FAILED), run('r2', 'a', OK, { startedAtMs: 5 })], 9000);
  assert.equal(m.look('a', 9000).state, 'ready');
});

const system = (over = {}) => ({
  cpuUsagePercent: 23.4, memoryUsedBytes: 11.4e9, memoryTotalBytes: 32e9, gpuUsagePercent: 38, sensors: [], ...over,
});
const claudeUsage = (windows = [{ usedPercent: 71 }]) => ({ providers: [{ id: 'claude', groups: [{ windows }] }] });

test('readingsOf: before the first numbers the labels show a dash at 0 percent', () => {
  assert.deepEqual(readingsOf(null, null, ['system', 'usage']), [
    { label: 'Processor', text: '–', percent: 0, ai: false },
    { label: 'Graphics', text: '–', percent: 0, ai: false },
    { label: 'Memory', text: '–', percent: 0, ai: false },
    { label: 'Claude', text: '–', percent: 0, ai: true },
  ]);
});

test('readingsOf: only the pages the PC allows count', () => {
  assert.deepEqual(readingsOf(system(), claudeUsage(), ['usage']).map((r) => r.label), ['Claude']);
  assert.deepEqual(readingsOf(system(), claudeUsage(), ['system']).map((r) => r.label), ['Processor', 'Graphics', 'Memory']);
  assert.deepEqual(readingsOf(system(), claudeUsage(), []), []);
});

test('readingsOf: processor and graphics show their load, memory the share in use', () => {
  const [cpu, gpu, mem] = readingsOf(system(), claudeUsage(), ['system', 'usage']);
  assert.deepEqual(cpu, { label: 'Processor', text: '23%', percent: 23, ai: false });
  assert.deepEqual(gpu, { label: 'Graphics', text: '38%', percent: 38, ai: false });
  assert.deepEqual(mem, { label: 'Memory', text: '36%', percent: 36, ai: false });
});

test('readingsOf: graphics falls back to the graphics temperature, and is left out with neither', () => {
  const hot = system({ gpuUsagePercent: undefined, sensors: [{ id: 'g', label: 'GPU Core', group: 'GPU', kind: 'SENSOR_KIND_TEMPERATURE_C', value: 61 }] });
  const gpu = readingsOf(hot, null, ['system']).find((r) => r.label === 'Graphics');
  assert.deepEqual(gpu, { label: 'Graphics', text: '61 °C', percent: 61, ai: false });
  const none = readingsOf(system({ gpuUsagePercent: undefined, sensors: [] }), null, ['system']);
  assert.equal(none.some((r) => r.label === 'Graphics'), false);
});

test('readingsOf: Claude is the first limit of the first group, and left out when there is none', () => {
  const [claude] = readingsOf(null, claudeUsage(), ['usage']);
  assert.deepEqual(claude, { label: 'Claude', text: '71%', percent: 71, ai: true, old: false });
  assert.deepEqual(readingsOf(null, { providers: [{ id: 'claude', groups: [{ windows: [] }] }] }, ['usage']), []);
  assert.deepEqual(readingsOf(null, { providers: [{ id: 'opencode', groups: [{ windows: [{ usedPercent: 5 }] }] }] }, ['usage']), []);
});

test('gauge: readings warn from 90 and never go bad', () => {
  assert.equal(gauge(89, false), '');
  assert.equal(gauge(90, false), 'warn');
  assert.equal(gauge(100, false), 'warn');
});

test('gauge: AI limits have no amber step; they are bad from 90 and not before', () => {
  assert.equal(gauge(69, true), '');
  assert.equal(gauge(70, true), '');
  assert.equal(gauge(89, true), '');
  assert.equal(gauge(90, true), 'bad');
  assert.equal(gauge(100, true), 'bad');
});

test('run memory: what was sent without a run shows Sent for as long as a quick run does', () => {
  const m = createRunMemory();
  m.refused('a', 'Failed');
  m.sent('a', 1000);
  assert.equal(m.look('a', 1000).state, 'sent');
  assert.equal(m.next(1000), 900);
  assert.equal(m.look('a', 1899).state, 'sent');
  assert.equal(m.look('a', 1900).state, 'ready');
});

test('keyView: sent, failed and ready as a key shows them', () => {
  const base = { id: 'a', name: 'A', color: 'amber', away: false, lamp: false, word: '', time: '', say: '' };
  assert.deepEqual(keyView(base, { state: 'sent' }, 'moon'), { ...base, state: 'sent', icon: 'check-circle', say: 'Sent' });
  assert.deepEqual(keyView(base, { state: 'failed', word: 'Failed' }, 'moon'), { ...base, state: 'failed', lamp: true, icon: 'warning', word: 'Failed', say: 'Failed' });
  assert.deepEqual(keyView(base, { state: 'ready' }, 'moon'), { ...base, state: 'ready', icon: 'moon' });
  assert.equal(keyView(base, { state: 'running', seconds: 75 }, 'moon').time, '1:15');
});

const MIN = 60_000;

test('readingsOf: Claude numbers from 10 minutes old are grey, and a window that started again since shows a dash', () => {
  const pcNow = 5_000_000_000_000;   // the PC's clock, from the store's offset
  const at = (updatedAtMs, windows) => ({ fetchedAtMs: pcNow, providers: [{ id: 'claude', updatedAtMs, groups: [{ windows }] }] });
  const window = { usedPercent: 43, resetsAtMs: pcNow + 3_600_000 };
  const fresh = readingsOf(null, at(pcNow - MIN, [window]), ['usage'], { pcNow });
  assert.deepEqual(fresh[0], { label: 'Claude', text: '43%', percent: 43, ai: true, old: false });
  const old = readingsOf(null, at(pcNow - 12 * MIN, [window]), ['usage'], { pcNow });
  assert.deepEqual(old[0], { label: 'Claude', text: '43%', percent: 43, ai: true, old: true });
  const again = readingsOf(null, at(pcNow - 5 * MIN, [{ usedPercent: 43, resetsAtMs: pcNow - 2 * MIN }]), ['usage'], { pcNow });
  assert.deepEqual(again[0], { label: 'Claude', text: '–', percent: 0, ai: true, old: false });
});

test('the list of the sets of buttons calls them decks', () => {
  assert.deepEqual(model.LIST_WORDS, { title: 'Decks', all: 'All decks' });
});

test('a run a person stopped is not a failure: Stopped for a moment, then at rest', () => {
  const m = createRunMemory();
  m.update([], 0, 0);
  m.update([run('r', 'a', RUNNING)], 100, 0);
  assert.equal(m.going('a'), true);
  m.update([run('r', 'a', FAILED, { stopped: true, error: 'Stopped' })], 2000, 0);
  assert.equal(m.going('a'), false);
  assert.deepEqual(m.look('a', 2100), { state: 'stopped', seconds: 0, word: 'Stopped' });
  assert.equal(m.failedAt('a'), 0);
  assert.equal(m.holds('a'), false);
  assert.equal(m.next(2100), 1500);
  assert.deepEqual(m.look('a', 3600), { state: 'ready', seconds: 0, word: '' });
  assert.deepEqual(keyView({ name: 'a' }, m.look('a', 2100), 'star'), { name: 'a', state: 'ready', icon: 'star', word: 'Stopped', say: 'Stopped' });
});

test('a stop is not told with the vibration of an end: the hold had its own', () => {
  const m = createRunMemory();
  m.update([], 0, 0);
  m.started('r');
  m.update([run('r', 'a', FAILED, { stopped: true })], 10, 0);
  assert.deepEqual(m.events(), []);
});

test('a tap on a running script that can be stopped says how to stop it', () => {
  assert.equal(model.pressPlan({ isSwitch: false, stoppable: true, going: true, holds: true }), 'hint');
});

test('a tap on a running script that cannot be stopped does nothing', () => {
  assert.equal(model.pressPlan({ isSwitch: false, stoppable: false, going: true, holds: true }), 'none');
  assert.equal(model.pressPlan({ isSwitch: false, stoppable: true, going: false, holds: true }), 'none');
});

test('a tap on a button that is idle is sent', () => {
  assert.equal(model.pressPlan({ isSwitch: false, stoppable: true, going: false, holds: false }), 'send');
});

test('a switch tap is always sent, even while its script for on still runs', () => {
  assert.equal(model.pressPlan({ isSwitch: true, stoppable: true, going: true, holds: true }), 'send');
  assert.equal(model.pressPlan({ isSwitch: true, stoppable: false, going: false, holds: true }), 'send');
});
