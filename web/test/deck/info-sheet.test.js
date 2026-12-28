// The sheet of a connection tile with rows, as far as Node can check it without a page: its title, the rows with the picture of
// each tone, the hint, the blue key "Open on the PC" when the PC can open the page; it follows the tile while it is open, closes
// when the tile is gone or the person closes it, and its key sends OpenInfo once: "Opened on the PC" for 2 seconds, or the PC's
// words for a refusal. A small fake DOM and a fake clock stand in for the page; the sheet is the real one (deck/info-sheet.js).
import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';

class FakeEl {
  constructor(tag) {
    this.tagName = String(tag).toUpperCase();
    this.cls = new Set();
    this.attrs = {};
    this.listeners = {};
    this.dataset = {};
    this.hidden = false;
    this.style = { setProperty: (k, v) => { this.style[k] = String(v); } };
    this.children = [];
    this.classList = {
      add: (...n) => n.forEach((c) => this.cls.add(c)),
      remove: (...n) => n.forEach((c) => this.cls.delete(c)),
      toggle: (c, force) => { const on = force ?? !this.cls.has(c); if (on) this.cls.add(c); else this.cls.delete(c); return on; },
      contains: (c) => this.cls.has(c),
    };
  }
  get className() { return [...this.cls].join(' '); }
  set className(v) { this.cls = new Set(String(v).split(/\s+/).filter(Boolean)); }
  get textContent() { return this.children.map((k) => (typeof k === 'string' ? k : k.textContent)).join(''); }
  set textContent(v) { this.children = [String(v)]; }
  set innerHTML(v) { this.children = []; this.html = v; }
  append(...kids) { kids.forEach((k) => this.children.push(k)); }
  replaceChildren(...kids) { this.children = [...kids]; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  setPointerCapture() {}
  getBoundingClientRect() { return { left: 0, top: 0, right: 100, bottom: 100, width: 100, height: 100 }; }
  get clientWidth() { return 0; }
  // the elements of the tree with a class
  find(cls) { return [this, ...this.children.filter((k) => typeof k !== 'string').flatMap((k) => k.find(cls))].filter((el) => el.cls.has(cls)); }
  all() { return [this, ...this.children.filter((k) => typeof k !== 'string').flatMap((k) => k.all())]; }
  // the direct children that are elements
  kids() { return this.children.filter((k) => typeof k !== 'string'); }
}
const fakeDocument = { createElement: (tag) => new FakeEl(tag), querySelectorAll: () => [], hidden: false, activeElement: null };

// A fake clock: setTimeout and setInterval wait for advance(); pending() counts what is still set.
function fakeClock() {
  let now = 0, seq = 0;
  const queue = new Map();
  const set = (fn, ms = 0, every = 0) => { const id = ++seq; queue.set(id, { at: now + ms, fn, every }); return id; };
  globalThis.setTimeout = (fn, ms) => set(fn, ms, 0);
  globalThis.setInterval = (fn, ms) => set(fn, ms, ms);
  globalThis.clearTimeout = (id) => { queue.delete(id); };
  globalThis.clearInterval = (id) => { queue.delete(id); };
  return {
    pending: () => queue.size,
    advance(ms) {
      const end = now + ms;
      for (;;) {
        let next = null;
        for (const [id, t] of queue) if (t.at <= end && (next === null || t.at < next.t.at)) next = { id, t };
        if (next === null) break;
        now = next.t.at;
        if (next.t.every) next.t.at += next.t.every; else queue.delete(next.id);
        next.t.fn();
      }
      now = end;
    },
  };
}

const realTimers = { setTimeout: globalThis.setTimeout, setInterval: globalThis.setInterval, clearTimeout: globalThis.clearTimeout, clearInterval: globalThis.clearInterval };
const realDocument = globalThis.document;
let clock, openInfoSheet;

beforeEach(async () => {
  globalThis.document = fakeDocument;
  clock = fakeClock();
  ({ openInfoSheet } = await import('../../public/js/deck/info-sheet.js'));
});
afterEach(() => {
  Object.assign(globalThis, realTimers);
  globalThis.document = realDocument;
});

const ROWS = [
  { title: 'owner/notes #3', line: 'Checks pass', tone: 'good' },
  { title: 'owner/web #7', line: '1 check failed', tone: 'failed' },
  { title: 'owner/site #2', line: 'Checks running', tone: 'running' },
];
const cur = (over = {}) => ({ title: 'Pull requests', rows: ROWS, hint: '', opens: true, ...over });
const text = (el) => el.textContent;

// A stand-in for the page's sheet: it keeps the body and the close, as the real one does (look/core.js sheet()).
function fakeShow() {
  const shown = [];
  const show = (root, title, body, { onClose } = {}) => {
    const entry = { root, title, body, closed: false };
    shown.push(entry);
    return () => { if (!entry.closed) { entry.closed = true; onClose?.(); } };
  };
  return { show, shown, last: () => shown[shown.length - 1] };
}

function open({ current = cur, requested = [], result = () => ({ ok: true, code: null, message: null }), onClosed = () => {}, show } = {}) {
  const fake = show ?? fakeShow();
  const sheet = openInfoSheet({
    root: new FakeEl('div'), id: 'tile-pulls', current,
    open: async (id) => { requested.push(id); return result(id); },
    onClosed, show: fake.show,
  });
  return { sheet, fake, requested };
}
const flush = () => new Promise((resolve) => setImmediate(resolve));

test('the sheet has the title, one row for each row the PC sent, with the words of each, and the hint', () => {
  const { fake } = open({ current: () => cur({ hint: 'Approve it on GitHub.' }) });
  const body = fake.last().body;
  assert.equal(fake.last().title, 'Pull requests');
  const rows = body.find('srow');
  assert.equal(rows.length, 3);
  assert.equal(text(rows[0].find('tx')[0]), 'owner/notes #3Checks pass');
  assert.ok(rows[0].cls.has('ok'), 'a good row has the ok look');
  assert.ok(rows[1].cls.has('bad'), 'a failed row has the bad look');
  assert.ok(rows[2].cls.has('run'), 'a running row has the run look');
  const shown = body.find('shint').filter((el) => !el.hidden);
  assert.equal(shown.length, 1);
  assert.equal(text(shown[0]), 'Approve it on GitHub.');
  const kids = body.kids();
  const rowsAt = kids.findIndex((k) => k.className?.includes?.('srows'));
  assert.ok(kids.indexOf(shown[0]) > 0 && kids.indexOf(shown[0]) < rowsAt, 'under the title, above the rows, when the key does not wait for it');
});

test('a hint that belongs to the key stays above the key: when the key opens and a row waits', () => {
  const waiting = [{ title: 'Sign', line: 'Waits for your approval', tone: 'waits' }, { title: 'Check', line: 'Passed', tone: 'good' }];
  const { fake } = open({ current: () => cur({ rows: waiting, hint: 'Approve it on GitHub.', opens: true }) });
  const body = fake.last().body;
  const hint = body.find('keyhint')[0];
  assert.equal(hint.hidden, false);
  assert.equal(text(hint), 'Approve it on GitHub.');
  assert.equal(body.find('shint').filter((el) => !el.hidden).length, 1, 'only one hint is shown');
  assert.ok(body.kids().indexOf(hint) < body.kids().indexOf(body.find('btn')[0]), 'the hint is above the key');
});

test('the rows are their own part between the title and the key, so that the title and the key stay in sight', () => {
  const { fake } = open({ current: () => cur({ rows: Array.from({ length: 10 }, (_, i) => ({ title: `r${i}`, line: 'x', tone: 'good' })), hint: 'Hint', opens: true }) });
  const kids = fake.last().body.kids();
  const rows = kids.find((k) => k.cls.has('srows'));
  assert.ok(rows, 'the list of rows is a part of its own');
  assert.ok(kids.indexOf(kids[0]) === 0 && kids[0].tagName === 'H2', 'the title is first');
  assert.ok(kids.indexOf(rows) > 0 && kids.indexOf(rows) < kids.indexOf(fake.last().body.find('btn')[0]), 'the rows are between the title and the key');
  assert.equal(rows.find('srow').length, 10);
});

test('the rows are not pressable: nothing in the list takes a tap or a focus, only the key', () => {
  const { fake } = open();
  const keys = fake.last().body.all().filter((el) => el.attrs.tabindex === '0' || el.attrs.role === 'button' || el.listeners.pointerdown);
  assert.equal(keys.length, 1, 'the key alone');
  assert.ok(keys[0].cls.has('btn'));
});

test('the key says "Open on the PC" when the PC can open the page', () => {
  const { fake } = open();
  const key = fake.last().body.find('btn')[0];
  assert.equal(key.hidden, false);
  assert.equal(text(key.find('lb')[0]), 'Open on the PC');
});

test('no key when the PC cannot open the page', () => {
  const { fake } = open({ current: () => cur({ opens: false }) });
  assert.equal(fake.last().body.find('btn')[0].hidden, true);
});

test('no rows: no sheet at all', () => {
  const { fake, sheet } = open({ current: () => cur({ rows: [] }) });
  assert.equal(fake.shown.length, 0, 'nothing opens');
  sheet.close();
});

test('it follows the reading while it is open: new rows are drawn, the same rows are not drawn again', () => {
  let state = cur();
  const { sheet, fake } = open({ current: () => state });
  const before = fake.last().body.find('srow')[0];
  sheet.refresh();
  assert.equal(fake.last().body.find('srow')[0], before, 'the same rows keep their elements');
  state = cur({ rows: [{ title: 'owner/new #1', line: 'Passed', tone: 'good' }], rowsTitle: 'Pull requests' });
  sheet.refresh();
  const rows = fake.last().body.find('srow');
  assert.equal(rows.length, 1);
  assert.equal(text(rows[0].find('tx')[0]), 'owner/new #1Passed');
  assert.equal(fake.last().closed, false, 'still open');
});

test('it closes when the tile is gone', () => {
  let state = cur();
  let closed = 0;
  const { sheet, fake } = open({ current: () => state, onClosed: () => { closed += 1; } });
  state = null;
  sheet.refresh();
  assert.equal(fake.last().closed, true);
  assert.equal(closed, 1);
});

test('it closes when the tile has no rows any more', () => {
  let state = cur();
  const { sheet, fake } = open({ current: () => state });
  state = cur({ rows: [] });
  sheet.refresh();
  assert.equal(fake.last().closed, true);
});

test('the person closes it: onClosed runs once, and a later refresh does nothing', () => {
  let closed = 0;
  const { sheet, fake } = open({ onClosed: () => { closed += 1; } });
  fake.last().body.find('btn')[0];
  sheet.close();
  sheet.close();
  sheet.refresh();
  assert.equal(closed, 1);
});

test('the key sends OpenInfo for the tile once, and says "Opened on the PC" for 2 seconds', async () => {
  clock = fakeClock();
  const requested = [];
  const { fake } = open({ requested });
  const key = fake.last().body.find('btn')[0];
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  await flush();
  assert.deepEqual(requested, ['tile-pulls']);
  assert.equal(text(key.find('lb')[0]), 'Opened on the PC');
  clock.advance(1999);
  assert.equal(text(key.find('lb')[0]), 'Opened on the PC');
  clock.advance(1);
  assert.equal(text(key.find('lb')[0]), 'Open on the PC', 'back to the key after 2 seconds');
});

test('a refusal shows the PC\'s words under the key, and the key keeps its name', async () => {
  const requested = [];
  const { fake } = open({ requested, result: () => ({ ok: false, code: 'INVALID_ARGUMENT', message: 'Nothing to open' }) });
  const key = fake.last().body.find('btn')[0];
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  await flush();
  assert.equal(text(key.find('lb')[0]), 'Open on the PC');
  const reason = fake.last().body.find('reason')[0];
  assert.equal(reason.hidden, false);
  assert.equal(text(reason), 'Nothing to open');
});

test('a refusal without words of its own says the page could not open it', async () => {
  const { fake } = open({ result: () => ({ ok: false, code: 'PERMISSION_DENIED', message: null }) });
  const key = fake.last().body.find('btn')[0];
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  await flush();
  assert.equal(text(fake.last().body.find('reason')[0]), 'Could not open it on the PC.');
});

test('a second tap while the PC answers is not sent again', async () => {
  const requested = [];
  const { fake } = open({ requested });
  const key = fake.last().body.find('btn')[0];
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  await flush();
  assert.equal(requested.length, 1);
});

test('the sheet closed before the PC answers: nothing is drawn, and no timer is left', async () => {
  const { sheet, fake } = open({ result: () => ({ ok: true, code: null, message: null }) });
  const key = fake.last().body.find('btn')[0];
  key.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  sheet.close();
  await flush();
  assert.equal(clock.pending(), 0);
  assert.equal(text(key.find('lb')[0]), 'Open on the PC');
});

// A program's list: its rows have a switch; a tap sends the question the person confirmed and the row's offer as they were at the tap.
test('a program row sends the question as confirmed and the offer as tapped, even when the tile changed meanwhile; the sheet stays open', async () => {
  const sent = [];
  let rows = [{ id: 'cache', title: 'cache', line: 'Stopped', tone: 'later', can: 'ROW_CAN_START', ask: 'Start cache?' }];
  const asks = [];
  const fake = fakeShow();
  const sheet = openInfoSheet({
    root: new FakeEl('div'), id: 'web-shop', current: () => ({ title: 'web-shop', rows, opens: false }),
    open: async () => ({ ok: false }),
    runRow: async (rowId, confirmed, asked, offer) => { sent.push([rowId, confirmed, asked, offer]); return { ok: false, message: 'It changed meanwhile. Look again.' }; },
    askFirst: ({ question, action, go }) => asks.push({ question, action, go }),
    onClosed: () => {}, show: fake.show,
  });
  const sw = fake.last().body.find('rsw')[0];
  sw.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  assert.equal(asks.length, 1);
  assert.equal(asks[0].question, 'Start cache?');
  assert.equal(asks[0].action, 'Start');   // the red key says what the tap does, not the row's name
  // the tile changes while the question waits: the row now offers STOP; the sheet follows it and stays open
  rows = [{ id: 'cache', title: 'cache', line: 'Running, 3 h', tone: 'good', can: 'ROW_CAN_STOP', ask: 'Stop cache?' }];
  sheet.refresh();
  assert.equal(fake.last().closed, false);
  // the person confirms the question they saw: the old question and the offer it had are sent
  asks[0].go(sheet);
  await flush();
  assert.deepEqual(sent, [['cache', true, 'Start cache?', 'ROW_CAN_START']]);
  assert.equal(fake.last().closed, false);
  assert.equal(fake.last().body.find('reason')[0].hidden, false);
  assert.equal(text(fake.last().body.find('reason')[0]), 'It changed meanwhile. Look again.');
});
