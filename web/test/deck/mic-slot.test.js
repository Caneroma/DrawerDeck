// The mic's slot on a key as far as Node can check it: the lamps lit for a level, only the lamps that change are
// written, the tones of the last two, the count of 5 or 10, and the slot hidden or shown. A small fake DOM stands in
// for the page; the slot is the real one (deck/mic-slot.js).
import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';

class FakeEl {
  constructor(tag) {
    this.tagName = String(tag).toUpperCase();
    this.attrs = {};
    this.children = [];
    this.writes = 0;
    this._cls = '';
    this.hidden = false;
  }
  get className() { return this._cls; }
  set className(v) { this.writes += 1; this._cls = String(v); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  append(...kids) { this.children.push(...kids); }
  replaceChildren(...kids) { this.children = [...kids]; }
}

beforeEach(() => {
  globalThis.document = { createElement: (tag) => new FakeEl(tag) };
});
afterEach(() => {
  delete globalThis.document;
});

const { createMicSlot } = await import('../../public/js/deck/mic-slot.js');

const lampsOf = (slot) => slot.el.children.map((l) => l.className);
const writes = (slot) => slot.el.children.reduce((sum, l) => sum + l.writes, 0);

test('the slot is a box of its own, hidden from screen readers, put in the face of the key', () => {
  const cap = new FakeEl('span');
  const slot = createMicSlot(cap);
  assert.deepEqual(cap.children, [slot.el]);
  assert.equal(slot.el.attrs['aria-hidden'], 'true');
  assert.equal(slot.el.children.length, 0, 'no lamps until the first paint');
});

test('lamps are lit for the level: the last two lamps amber when they are lit, the rest dark', () => {
  const slot = createMicSlot(new FakeEl('span'));
  slot.paint(0.5, 5);
  assert.deepEqual(lampsOf(slot), ['on', 'on', 'on', '', '']);
  slot.paint(1, 5);
  assert.deepEqual(lampsOf(slot), ['on', 'on', 'on', 'on hot', 'on hot']);
  slot.paint(0.7, 5);
  assert.deepEqual(lampsOf(slot), ['on', 'on', 'on', 'on hot', ''], 'four lit: the fourth is amber');
  slot.paint(0.05, 5);
  assert.deepEqual(lampsOf(slot), ['', '', '', '', '']);
});

test('a wide key has ten lamps, and a paint of the same level writes no lamp again', () => {
  const slot = createMicSlot(new FakeEl('span'));
  slot.paint(0.9, 10);
  assert.equal(slot.el.children.length, 10);
  assert.deepEqual(lampsOf(slot).slice(7), ['on', 'on hot', '']);
  const before = writes(slot);
  slot.paint(0.9, 10);
  assert.equal(writes(slot), before, 'nothing changed: nothing is written');
  slot.paint(0.5, 10);
  assert.ok(writes(slot) > before, 'a lamp that changed is written');
});

test('the slot says how many lamps it has, for the look of the small ones', () => {
  const slot = createMicSlot(new FakeEl('span'));
  slot.paint(0.5, 3);
  assert.equal(slot.el.attrs['data-lamps'], '3');
  slot.paint(0.5, 5);
  assert.equal(slot.el.attrs['data-lamps'], '5');
});

test('muted: every lamp dark; the slot is shown or hidden as asked', () => {
  const slot = createMicSlot(new FakeEl('span'));
  slot.paint(0.9, 5);
  slot.paint(0, 5);
  assert.deepEqual(lampsOf(slot), ['', '', '', '', '']);
  slot.show(false);
  assert.equal(slot.el.hidden, true);
  slot.show(true);
  assert.equal(slot.el.hidden, false);
});
