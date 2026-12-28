// The Voice tile's faces as far as Node can check them: a face's element stays while talk and mute change (the same picture
// element, no flicker), a picture goes in at once when its URL is known, and each picture is asked once. A small fake DOM stands
// in for the page; the tile is the real one (deck/voice-tile.js).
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
    this.tabIndex = -1;
    this.style = { setProperty: (k, v) => { this.style[k] = String(v); } };
    this.children = [];
    this.parent = null;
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
  adopt(kid) {
    if (typeof kid === 'string') return;
    if (kid.parent && kid.parent !== this) kid.parent.children = kid.parent.children.filter((c) => c !== kid);
    kid.parent = this;
  }
  append(...kids) { kids.forEach((k) => { this.adopt(k); this.children.push(k); }); }
  prepend(...kids) { kids.forEach((k) => this.adopt(k)); this.children.unshift(...kids); }
  replaceChildren(...kids) { kids.forEach((k) => this.adopt(k)); this.children = [...kids]; }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = null; }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  removeAttribute(k) { delete this.attrs[k]; }
  addEventListener(type, fn) { (this.listeners[type] ??= []).push(fn); }
  setPointerCapture() {}
  getBoundingClientRect() { return { left: 0, top: 0, right: 100, bottom: 100, width: 100, height: 100 }; }
  find(cls) { return [this, ...this.children.filter((k) => typeof k !== 'string').flatMap((k) => k.find(cls))].filter((el) => el.cls.has(cls)); }
  querySelector(sel) { return this.find(sel.slice(1))[0] ?? null; }
}
const fakeDocument = { createElement: (tag) => new FakeEl(tag), querySelectorAll: () => [], hidden: false, activeElement: null };

const realDocument = globalThis.document;
const realCreate = URL.createObjectURL, realRevoke = URL.revokeObjectURL;
let createVoiceTile, asked;
// the URLs of the pictures are kept by the module for the whole run: each test uses pictures of its own
const flush = async () => { for (let i = 0; i < 5; i++) await Promise.resolve(); };
const person = (name, extra = {}) => ({ name, talks: false, muted: false, me: false, picture: '', ...extra });
const voice = (people) => ({ state: 'VOICE_STATE_IN_CHANNEL', channel: 'Gaming', server: 'Night Owls', sinceMs: 0, people, muted: false, deafened: false, channels: [] });

beforeEach(async () => {
  globalThis.document = fakeDocument;
  let n = 0;
  URL.createObjectURL = () => `blob:picture-${++n}`;
  URL.revokeObjectURL = () => {};
  asked = [];
  ({ createVoiceTile } = await import('../../public/js/deck/voice-tile.js'));
});
afterEach(() => {
  globalThis.document = realDocument;
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
});

const onPicture = (picture) => { asked.push(picture); return Promise.resolve({ mime: 'image/png', data: new Uint8Array([137, 80, 78, 71]) }); };
const faceOf = (el, name) => el.find('vface').find((f) => f.attrs['aria-label']?.startsWith(name));

test("a face keeps its picture element while it talks and is muted, and a picture is asked once", async () => {
  const tile = createVoiceTile({ kind: 'tile', onPicture });
  tile.paint({ voice: voice([person('Mira', { picture: 'pic-mira' }), person('Alex')]), pcNow: 0, online: true });
  await flush();
  const face = faceOf(tile.el, 'Mira');
  const img = face.querySelector('.vpic');
  assert.ok(img, 'the picture is in the face');
  assert.equal(faceOf(tile.el, 'Alex').querySelector('.vpic'), null, 'a person without a picture keeps the letter');

  tile.paint({ voice: voice([person('Mira', { picture: 'pic-mira', talks: true }), person('Alex')]), pcNow: 0, online: true });
  await flush();
  assert.equal(faceOf(tile.el, 'Mira'), face, 'the same face element');
  assert.equal(faceOf(tile.el, 'Mira').querySelector('.vpic'), img, 'the same picture element');
  assert.equal(face.classList.contains('talk'), true);

  tile.paint({ voice: voice([person('Mira', { picture: 'pic-mira', muted: true }), person('Alex')]), pcNow: 0, online: true });
  await flush();
  assert.equal(faceOf(tile.el, 'Mira').querySelector('.vpic'), img, 'still the same picture after a mute');
  assert.ok(face.querySelector('.mb'), 'the mute mark is there');
  assert.equal(face.classList.contains('talk'), false);
  assert.deepEqual(asked, ['pic-mira'], 'asked once');
});

test("a face built when its picture is known puts the picture in at once", async () => {
  const tile = createVoiceTile({ kind: 'tile', onPicture });
  tile.paint({ voice: voice([person('Mira', { picture: 'pic-two' })]), pcNow: 0, online: true });
  await flush();
  tile.paint({ voice: voice([person('Mira', { picture: 'pic-two' }), person('Sam', { picture: 'pic-two' })]), pcNow: 0, online: true });
  assert.ok(faceOf(tile.el, 'Sam').querySelector('.vpic'), 'no waiting for the store');
  assert.deepEqual(asked, ['pic-two']);
});

test('how many faces fit a tile: 5 places at 316 px (4 faces and "+N"), all nine on a 672 px row, the sizes by the height under the head', async () => {
  const { faceRoom } = await import('../../public/js/deck/voice-tile.js');
  assert.deepEqual(faceRoom({ width: 316, height: 100, count: 9 }), { size: 52, names: true, solo: false, shown: 4, rest: 5 });
  assert.deepEqual(faceRoom({ width: 672, height: 100, count: 9, big: 64 }), { size: 64, names: true, solo: false, shown: 9, rest: 0 });
  assert.equal(faceRoom({ width: 316, height: 100, count: 9, big: 52 }).shown, 4);
  assert.deepEqual(faceRoom({ width: 316, height: 60, count: 9 }), { size: 40, names: false, solo: false, shown: 5, rest: 4 });
  assert.equal(faceRoom({ width: 316, height: 30, count: 3 }).size, 24, 'at least 24 px');
  assert.equal(faceRoom({ width: 316, height: 40, count: 3 }).size, 31, 'the room less 9 px for the ring');
  assert.deepEqual(faceRoom({ width: 316, height: 100, count: 1 }), { size: 52, names: false, solo: true, shown: 1, rest: 0 });
  assert.equal(faceRoom({ width: 0, height: 100, count: 9 }).shown, 9, 'no width yet: every face shows');
});

test('the keys of a tile in a channel are words-less, with their words as labels, and a muted key is dark with a crossed picture', async () => {
  const tile = createVoiceTile({ kind: 'tile', onPicture });
  tile.paint({ voice: voice([person('Mira')]), pcNow: 0, online: true });
  const mic = tile.el.find('mute')[0], deaf = tile.el.find('deaf')[0];
  assert.equal(mic.attrs['aria-label'], 'Mute, Mic on');
  assert.equal(deaf.attrs['aria-label'], 'Deafen, Sound on');
  assert.equal(mic.classList.contains('mut'), false);
  tile.paint({ voice: { ...voice([person('Mira')]), muted: true, deafened: true }, pcNow: 0, online: true });
  assert.equal(mic.attrs['aria-label'], 'Mute, Muted');
  assert.equal(deaf.attrs['aria-label'], 'Deafen, Deafened');
  assert.equal(mic.classList.contains('mut'), true);
  assert.equal(deaf.classList.contains('mut'), true);
  assert.equal(mic.dataset.c, 'slate', 'dark, never the coral of Leave');
  assert.equal(tile.el.find('leave')[0].attrs['aria-label'], 'Leave');
});
