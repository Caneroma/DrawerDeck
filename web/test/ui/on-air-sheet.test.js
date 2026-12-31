// The On air sheet as far as Node can check it without a page: when the PC cannot see the mic or the camera and nothing else is
// on air, the sheet says so in its words and shows no rows; with the mic on, the rows stand and the camera is "cannot tell".
// A small fake DOM stands in for the page; the sheet is the real one (ui/on-air-sheet.js), its own sheet is replaced.
import { test, beforeEach, afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { fakeDocument } from '../fake-dom.js';

const realDocument = globalThis.document;
let openOnAirSheet, root, sheets;

beforeEach(async () => {
  globalThis.document = fakeDocument;
  ({ openOnAirSheet } = await import('../../public/js/ui/on-air-sheet.js'));
  root = { querySelectorAll: () => [], append() {} };
  sheets = [];
});
afterEach(() => { globalThis.document = realDocument; });

// a store with the PC's state: `onAir` is what the PC sends, `connection` ready
function store(onAir) {
  const subs = new Set();
  return {
    getState: () => ({ connection: 'ready', onAir, scopes: [], pcClockOffsetMs: 0 }),
    subscribe: (fn) => { subs.add(fn); return () => subs.delete(fn); },
    muteMic: async () => ({ ok: true }),
  };
}

function open(onAir) {
  openOnAirSheet({ root, store: store(onAir), sheetOf: (r, title, body) => { sheets.push({ title, body }); return () => {}; } });
  return sheets[0].body;
}
const find = (el, cls) => (el.cls.has(cls) ? el : [...el.children].filter((c) => typeof c === 'object').map((c) => find(c, cls)).find(Boolean) ?? null);
const titleOf = (body) => find(body, 'ssheet').children.find((c) => c.tagName === 'H2').textContent;

test('the PC cannot see the mic and the camera, nothing else is on air: "Mic and camera", the words, and no rows', () => {
  const body = open({ mic: [], camera: [], micMuted: false, micUnknown: true, cameraUnknown: true });
  assert.equal(titleOf(body), 'Mic and camera');
  const rows = find(body, 'oa-rows'), unseen = find(body, 't-sheet');
  assert.equal(rows.hidden, true);
  assert.equal(unseen.hidden, false);
  assert.match(unseen.textContent, /Your PC does not tell DrawerDeck which programs use them right now/);
  assert.equal(find(body, 'oa-mute').hidden, true, 'no mute key when nothing of the mic is on air');
});

test('the mic is on and the camera the PC cannot see: the rows stand, with "Camera: cannot tell", and the words are left out', () => {
  const body = open({ mic: [{ program: 'OBS', sinceMs: 0 }], camera: [], micMuted: false, micUnknown: false, cameraUnknown: true });
  assert.equal(titleOf(body), 'On air');
  assert.equal(find(body, 'oa-rows').hidden, false);
  assert.equal(find(body, 't-sheet').hidden, true);
  assert.match(find(body, 'oa-rows').textContent, /cannot tell/);
});
