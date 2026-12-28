// The tile of a connection as far as Node can check it without a page: the 1 by 1 order (the value, the name, the line) and the
// 2 by 1 order (the picture and the name, the value, the line, the meter); the colour of each tone and its outline; the words of
// "Off on this device", "From 14:02" and "No value yet"; a tile with rows is a button with an arrow, and a tap opens its sheet,
// while a tile without rows is not pressed at all; the words that count on are painted again. A small fake DOM and a fake clock
// stand in for the page; the tile is the real one (deck/conn-tile.js).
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
  // as the DOM does: an element that is put in another place leaves the place it was in
  adopt(kid) {
    if (typeof kid === 'string') return;
    if (kid.parent && kid.parent !== this) kid.parent.children = kid.parent.children.filter((c) => c !== kid);
    kid.parent = this;
  }
  append(...kids) { kids.forEach((k) => { this.adopt(k); this.children.push(k); }); }
  replaceChildren(...kids) { kids.forEach((k) => this.adopt(k)); this.children = [...kids]; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  removeAttribute(k) { delete this.attrs[k]; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  setPointerCapture() {}
  getBoundingClientRect() { return { left: 0, top: 0, right: 100, bottom: 100, width: 100, height: 100 }; }
  get clientWidth() { return 0; }
  find(cls) { return [this, ...this.children.filter((k) => typeof k !== 'string').flatMap((k) => k.find(cls))].filter((el) => el.cls.has(cls)); }
  all() { return [this, ...this.children.filter((k) => typeof k !== 'string').flatMap((k) => k.all())]; }
  // the direct children that are elements, by their class
  kids() { return this.children.filter((k) => typeof k !== 'string'); }
}
const fakeDocument = { createElement: (tag) => new FakeEl(tag), querySelectorAll: () => [], hidden: false, activeElement: null };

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
const PC = 1_800_000_000_000;
const minutes = (n) => n * 60_000;
let clock, createConnTile;

beforeEach(async () => {
  globalThis.document = fakeDocument;
  clock = fakeClock();
  ({ createConnTile } = await import('../../public/js/deck/conn-tile.js'));
});
afterEach(() => {
  Object.assign(globalThis, realTimers);
  globalThis.document = realDocument;
});

const text = (el) => el.textContent;
const names = (el) => el.kids().map((k) => [...k.cls][0]);
// the tile as the deck paints it, and a fresh reading each time
function tile() {
  const onOpen = [];
  const t = createConnTile({ id: 'tile-pulls', onOpen: (id) => onOpen.push(id) });
  const paint = (next) => t.paint({ name: 'Pull requests', picture: 'git-pull-request', pcNow: PC, online: true, wide: false, ...next });
  return { t, el: t.el, paint, onOpen };
}
const ROWS = [{ title: 'owner/notes #3', line: 'Checks pass', tone: 'INFO_TONE_GOOD' }];

test('one by one: the value first, then the name and the line; the picture small in the top right corner', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '1 failed', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_FAILED', atMs: PC } });
  const cap = el.find('cap')[0];
  assert.deepEqual(names(cap), ['row0', 'tn', 'tl', 'tmeter', 'arr'], 'the value and the picture in one row, then the name, the line, the meter, the arrow');
  assert.deepEqual(names(el.find('row0')[0]), ['tv', 'ic'], 'the value first, the picture after it: they never overlap');
  assert.equal(el.classList.contains('wide'), false);
  assert.equal(text(el.find('tv')[0]), '3');
  assert.equal(text(el.find('tn')[0]), 'Pull requests');
  assert.equal(text(el.find('tl')[0]), '1 failed');
});

test('two by one: the picture and the name at the top, then the value, the line and the meter', () => {
  const { el, paint } = tile();
  paint({ wide: true, info: { value: 'Building, 2 of 5', line: '', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_RUNNING', meter: 0.4, atMs: PC } });
  const cap = el.find('cap')[0];
  assert.deepEqual(names(cap), ['row1', 'tv', 'tl', 'tmeter', 'arr'], 'the line is there, empty and hidden');
  assert.equal(el.find('tl')[0].hidden, true);
  assert.equal(el.classList.contains('wide'), true);
  const row1 = el.find('row1')[0];
  assert.deepEqual(names(row1), ['ic', 'tn']);
  assert.equal(el.find('tmeter')[0].style['--v'], '0.4');
});

test('the one by one tile keeps its order when it is painted again and again', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  paint({ info: { value: '4', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.deepEqual(names(el.find('cap')[0]), ['row0', 'tn', 'tl', 'tmeter', 'arr']);
  assert.equal(text(el.find('tv')[0]), '4');
});

test('the picture is the one the tile was given, in the colour of its tone; none is the soft colour', () => {
  const { el, paint } = tile();
  paint({ picture: 'rocket-launch', info: { value: '0.3.0', line: '', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_GOOD', atMs: PC } });
  assert.equal(el.find('ic')[0].dataset.n, 'rocket-launch');
  assert.equal(el.style['--b'], '#4FD69A');
  assert.equal(el.dataset.tone, 'good');
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.style['--b'], '#A3B0CB');
  assert.equal(el.dataset.tone, '');
});

test('waits: amber picture, an amber outline, and the line in amber; the words say it too', () => {
  const { el, paint } = tile();
  paint({ info: { value: '2', line: 'Waits for your approval', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_WAITS', atMs: PC } });
  assert.equal(el.style['--b'], '#FFBE55');
  assert.equal(el.classList.contains('waits'), true);
  assert.equal(el.classList.contains('failed'), false);
  assert.equal(text(el.find('tl')[0]), 'Waits for your approval');
});

test('failed: coral picture, a coral outline', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '1 failed', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_FAILED', atMs: PC } });
  assert.equal(el.style['--b'], '#FF7A66');
  assert.equal(el.classList.contains('failed'), true);
  assert.equal(el.classList.contains('waits'), false);
});

test('running: the ordinary look with the meter, which is cyan in the stylesheet', () => {
  const { el, paint } = tile();
  paint({ info: { value: '0.3.0', line: 'Building, 2 of 5', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_RUNNING', meter: 0.4, atMs: PC } });
  assert.equal(el.style['--b'], '#A3B0CB');
  assert.equal(el.classList.contains('waits') || el.classList.contains('failed'), false);
  assert.equal(el.find('tmeter')[0].hidden, false);
});

test('no meter when the PC sends none: it is left out', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.find('tmeter')[0].hidden, true);
});

test('a warning without a tone is amber, as it is today', () => {
  const { el, paint } = tile();
  paint({ info: { value: '94%', line: 'Almost full', warn: true, kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.classList.contains('waits'), true);
});

test('Off on this device: no value, the words say it, and the name is dimmed', () => {
  const { el, paint } = tile();
  paint({ info: { value: '', line: 'Off on this device', kind: 'INFO_KIND_OLD', atMs: 0 } });
  assert.equal(el.dataset.s, 'off');
  assert.equal(el.find('tv')[0].hidden, true);
  assert.equal(text(el.find('tl')[0]), 'Off on this device');
});

test('From 14:02: the old reading stays and is dimmed', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: 'From 14:02', kind: 'INFO_KIND_OLD', atMs: PC - minutes(90) } });
  assert.equal(el.dataset.s, 'old');
  assert.equal(text(el.find('tv')[0]), '3');
  assert.equal(text(el.find('tl')[0]), 'From 14:02');
});

test('Sign in on the PC: no value, the line says what to do, dimmed', () => {
  const { el, paint } = tile();
  paint({ info: { value: '', line: 'Sign in on the PC', kind: 'INFO_KIND_NO_ANSWER', atMs: PC } });
  assert.equal(el.dataset.s, 'old');
  assert.equal(el.find('tv')[0].hidden, true);
  assert.equal(text(el.find('tl')[0]), 'Sign in on the PC');
});

test('no reading yet: a dash and "No value yet"', () => {
  const { el, paint } = tile();
  paint({ info: undefined });
  assert.equal(text(el.find('tv')[0]), '—');
  assert.equal(text(el.find('tl')[0]), 'No value yet');
});

test('a value of more than 11 letters is set smaller', () => {
  const { el, paint } = tile();
  paint({ info: { value: 'Fix the login page', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.classList.contains('long'), true);
});

test('the PC away: the tile is flat and says so to the screen reader in its words', () => {
  const { el, paint } = tile();
  paint({ online: false, info: { value: '2', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.classList.contains('offline'), true);
});

test('a tile with rows is a button: an arrow, a focus, and a tap opens its sheet', () => {
  const { el, paint, onOpen } = tile();
  paint({ info: { value: '3', line: '1 failed', kind: 'INFO_KIND_OK', rows: ROWS, rowsTitle: 'Pull requests', opens: true, atMs: PC } });
  assert.equal(el.attrs.role, 'button');
  assert.equal(el.attrs.tabindex, '0');
  assert.equal(el.find('arr')[0].hidden, false);
  assert.equal(el.classList.contains('rows'), true);
  el.listeners.click?.forEach((fn) => fn({ detail: 0 }));
  assert.deepEqual(onOpen, ['tile-pulls']);
  assert.match(el.attrs['aria-label'], /Opens a list/);
});

test('a tile without rows is not pressed at all: no arrow, no focus, no tap', () => {
  const { el, paint, onOpen } = tile();
  paint({ info: { value: '2', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.attrs.role, undefined);
  assert.equal(el.attrs.tabindex, undefined);
  assert.equal(el.find('arr')[0].hidden, true);
  assert.equal(el.listeners.pointerdown, undefined, 'no press');
  assert.equal(el.listeners.click, undefined, 'no tap');
  assert.deepEqual(onOpen, []);
});

test('a tile that had rows and has none now is no button any more', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', rows: ROWS, atMs: PC } });
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', rows: [], atMs: PC } });
  assert.equal(el.attrs.role, undefined);
  assert.equal(el.attrs.tabindex, undefined);
  assert.equal(el.find('arr')[0].hidden, true);
});

test('the words for a screen reader: the name, the value and the line', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '1 failed', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.attrs['aria-label'], 'Pull requests, 3, 1 failed');
});

test('a line that says how long ago counts on: the tile is painted again every 15 seconds, and halt stops it', () => {
  const { t, el, paint } = tile();
  paint({ info: { value: '3', line: 'From 2 min ago', kind: 'INFO_KIND_OK', atMs: PC - minutes(2) } });
  assert.equal(text(el.find('tl')[0]), 'From 2 min ago');
  assert.equal(clock.pending(), 1, 'one ticker');
  t.halt();
  assert.equal(clock.pending(), 0);
});

test('a plain line does not start the ticker', () => {
  const { t, paint } = tile();
  paint({ info: { value: '3', line: '1 failed', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(clock.pending(), 0);
  t.halt();
});

test('paint returns the view the tile shows, so that its sheet can follow it', () => {
  const { t } = tile();
  const v = t.paint({ name: 'Pull requests', picture: 'git-pull-request', pcNow: PC, online: true, info: { value: '3', line: '', kind: 'INFO_KIND_OK', rows: ROWS, atMs: PC } });
  assert.equal(v.rows.length, 1);
  assert.equal(v.state, 'ok');
});

test('a value longer than two characters is marked, so that it is set smaller: "2 new" is, "3" is not', () => {
  const { el, paint } = tile();
  paint({ info: { value: '3', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.classList.contains('vlong'), false);
  paint({ info: { value: '2 new', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.classList.contains('vlong'), true);
  paint({ info: { value: '', line: 'Off on this device', kind: 'INFO_KIND_OLD', atMs: 0 } });
  assert.equal(el.classList.contains('vlong'), false, 'no value, no mark');
});

test('the picture is in one place only: a 2 by 1 tile has it in its name\'s row, and a 1 by 1 tile in its value\'s row', () => {
  const { el, paint } = tile();
  paint({ wide: true, info: { value: '0.3.0', line: '', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_RUNNING', atMs: PC } });
  assert.equal(el.find('ic').length, 1, 'one picture');
  assert.deepEqual(names(el.find('row1')[0]), ['ic', 'tn']);
  paint({ wide: false, info: { value: '3', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.equal(el.find('ic').length, 1, 'still one picture');
  assert.deepEqual(names(el.find('row0')[0]), ['tv', 'ic']);
  paint({ wide: true, info: { value: '0.3.0', line: '', kind: 'INFO_KIND_OK', atMs: PC } });
  assert.deepEqual(names(el.find('row1')[0]), ['ic', 'tn'], 'back to two by one: the picture is in the name\'s row again');
});
