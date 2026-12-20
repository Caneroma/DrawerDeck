import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fitNavLabel, navMode, railScrollHints, revealOffset } from '../../public/js/ui/nav.js';

test('phones in portrait get the bottom bar', () => {
  assert.equal(navMode({ width: 390, height: 844 }), 'bottom');
  assert.equal(navMode({ width: 360, height: 640 }), 'bottom');
});

test('landscape gets the rail, even on a short phone', () => {
  assert.equal(navMode({ width: 844, height: 390 }), 'rail');
  assert.equal(navMode({ width: 568, height: 320 }), 'rail');
});

test('widths above 700 px get the rail in portrait too', () => {
  assert.equal(navMode({ width: 820, height: 1180 }), 'rail');
  assert.equal(navMode({ width: 700, height: 1000 }), 'bottom');
  assert.equal(navMode({ width: 701, height: 1000 }), 'rail');
});

test('the active label keeps its full title when the slot is wide enough', () => {
  assert.equal(fitNavLabel('Keyboard', 100), 'Keyboard');
  assert.equal(fitNavLabel('Usage', 40), 'Usage');
});

test('a long default title falls back to its short name, never a clipped word', () => {
  assert.equal(fitNavLabel('Keyboard', 40), 'Keys');
  assert.equal(fitNavLabel('Touchpad', 40), 'Touch');
});

test('a title without a short name keeps the full title when nothing fits', () => {
  assert.equal(fitNavLabel('Macros', 10), 'Macros');
});

test('when nothing fits, a titled page with a short name uses the short name', () => {
  assert.equal(fitNavLabel('Keyboard', 5), 'Keys');
});

test('the scroll offset reveals an item that sits past the visible edge', () => {
  // A 60 px item at 300 px in a 200 px row scrolled to 0: scroll so its end is at the edge.
  assert.equal(revealOffset({ itemLeft: 300, itemWidth: 60, viewWidth: 200, scrollLeft: 0 }), 160);
  // An item before the visible start moves to the start.
  assert.equal(revealOffset({ itemLeft: 10, itemWidth: 60, viewWidth: 200, scrollLeft: 120 }), 10);
});

test('the scroll offset stays put when the item is already visible', () => {
  assert.equal(revealOffset({ itemLeft: 50, itemWidth: 60, viewWidth: 200, scrollLeft: 0 }), 0);
  assert.equal(revealOffset({ itemLeft: 150, itemWidth: 40, viewWidth: 200, scrollLeft: 0 }), 0);
});

test('the rail shows a fade only on the side the page list can still scroll to', () => {
  // A 300 px list in a 240 px view can scroll 60 px in total.
  assert.deepEqual(railScrollHints({ scrollTop: 0, scrollHeight: 300, clientHeight: 240 }), { above: false, below: true });
  assert.deepEqual(railScrollHints({ scrollTop: 30, scrollHeight: 300, clientHeight: 240 }), { above: true, below: true });
  assert.deepEqual(railScrollHints({ scrollTop: 60, scrollHeight: 300, clientHeight: 240 }), { above: true, below: false });
});

test('sub-pixel rounding at either end does not show a fade', () => {
  assert.deepEqual(railScrollHints({ scrollTop: 59.5, scrollHeight: 300, clientHeight: 240.5 }), { above: true, below: false });
  assert.deepEqual(railScrollHints({ scrollTop: 59.6, scrollHeight: 300, clientHeight: 240 }), { above: true, below: false });
});

test('a list that fits shows no fade at all', () => {
  assert.deepEqual(railScrollHints({ scrollTop: 0, scrollHeight: 240, clientHeight: 240 }), { above: false, below: false });
});
