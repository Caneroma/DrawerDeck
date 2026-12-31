// The line over the foot of the deck that says why a press failed, as far as Node can check it without a page: it comes for
// the press that failed and stays 8 s; a tap elsewhere or the next press takes it away; a tap on it opens the sheet with the
// fault's words and "Try again" (one press); a button of steps never shows it; a pressed key under it moves the line up.
// A small fake DOM and a fake clock stand in for the page; the module is the real one (deck/fail-line.js).
import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { FakeEl, fakeDocument, fakeClock } from '../fake-dom.js';

const realTimers = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout };
const realDocument = globalThis.document;
let clock, createFailLine, page, root, pressed, sheets, buttons, steps, rects;

beforeEach(async () => {
  globalThis.document = fakeDocument;
  clock = fakeClock();
  globalThis.setTimeout = clock.setTimeout;
  globalThis.clearTimeout = clock.clearTimeout;
  ({ createFailLine } = await import('../../public/js/deck/fail-line.js'));
  page = new FakeEl('section');
  root = new FakeEl('div');
  pressed = [];
  sheets = [];
  buttons = [];
  steps = new Set();
  rects = {};
});
afterEach(() => {
  Object.assign(globalThis, realTimers);
  globalThis.document = realDocument;
});

const fault = (extra = {}) => ({ did: 'did not open', word: 'Not found', line: 'The file is not where it was.', text: 'The file it opens is not where it was.', todo: 'Choose the file again.', ...extra });
function line(extra = {}) {
  const f = createFailLine({
    page, root, keyOf: (id) => (rects[id] ? { getBoundingClientRect: () => rects[id] } : undefined), labelOf: (id) => ({ cl: 'Start Claude' })[id],
    hasSteps: (id) => steps.has(id), again: (id) => pressed.push(id),
    sheetOf: (r, title, body) => { sheets.push({ title, body }); return () => { sheets.push({ shut: true }); }; },
    buttonOf: (opts) => { buttons.push(opts); return opts; }, ...extra,
  });
  return f;
}

test('the line is put in the page as a status region, and it is hidden until a press fails', () => {
  const f = line();
  const region = page.children.find((c) => c instanceof FakeEl && c.getAttribute('role') === 'status');
  assert.ok(region, 'a status region in the page');
  assert.ok(region.children.includes(f.failEl));
  assert.equal(f.failEl.hidden, true);
});

test('a failed press shows its line: the button name and what the PC said', () => {
  const f = line();
  f.show('cl', fault());
  assert.equal(f.failEl.hidden, false);
  assert.equal(f.failEl.querySelector('.words').textContent, 'Start Claude The file is not where it was.');
});

test('the line stays 8 s, and goes at 8 s', () => {
  const f = line();
  f.show('cl', fault());
  clock.advance(7999);
  assert.equal(f.failEl.hidden, false);
  clock.advance(1);
  assert.equal(f.failEl.hidden, true);
});

test('a tap elsewhere takes the line away, a tap on the line does not', () => {
  const f = line();
  f.show('cl', fault());
  root.dispatch('pointerdown', { target: page });
  assert.equal(f.failEl.hidden, true, 'a tap on the deck takes it away');
  f.show('cl', fault());
  root.dispatch('pointerdown', { target: f.failEl });
  assert.equal(f.failEl.hidden, false, 'a tap on the line leaves it');
});

test('the next press takes the line away', () => {
  const f = line();
  f.show('cl', fault());
  f.hide();
  assert.equal(f.failEl.hidden, true);
});

test('a new line keeps its own 8 s: the old line\'s timer does not take it early', () => {
  const f = line();
  f.show('cl', fault());
  clock.advance(5000);
  f.show('cl', fault());
  clock.advance(3000);
  assert.equal(f.failEl.hidden, false);
  clock.advance(5000);
  assert.equal(f.failEl.hidden, true);
});

test('a tap on the line opens its sheet with the title "did not open", the fault\'s text and what to do', () => {
  const f = line();
  f.show('cl', fault());
  f.failEl.dispatch('click');
  assert.equal(sheets[0].title, 'Start Claude did not open');
  assert.equal(sheets[0].body.querySelector('.t-do').textContent.includes('Choose the file again.'), true);
});

test('a line with nothing to tap opens no sheet', () => {
  const f = line();
  f.failEl.dispatch('click');
  assert.equal(sheets.length, 0);
});

test('Try again in the sheet presses the button once and shuts the sheet', () => {
  const f = line();
  f.show('cl', fault());
  f.failEl.dispatch('click');
  const again = buttons.find((b) => b.label === 'Try again');
  assert.ok(again, 'a Try again button');
  again.tap();
  assert.deepEqual(pressed, ['cl']);
  assert.deepEqual(sheets.at(-1), { shut: true });
});

test('the sheet of a timed-out run says "did not finish"', () => {
  const f = line();
  f.show('cl', fault({ did: 'did not finish' }));
  f.failEl.dispatch('click');
  assert.equal(sheets[0].title, 'Start Claude did not finish');
});

test('a button of steps never shows the line: it keeps its own sheet', () => {
  steps.add('cl');
  const f = line();
  f.show('cl', fault());
  assert.equal(f.failEl.hidden, true);
});

test('a pressed key under the line moves the line to the top of the deck; any other key leaves it at the foot', () => {
  const f = line();
  rects.cl = { top: 400, bottom: 480, left: 20, right: 100 };
  f.failEl.rect = { top: 430, bottom: 490, left: 12, right: 380 };
  f.show('cl', fault());
  assert.equal(f.failEl.classList.contains('up'), true);
  rects.cl = { top: 100, bottom: 180, left: 20, right: 100 };
  f.show('cl', fault());
  assert.equal(f.failEl.classList.contains('up'), false);
});
