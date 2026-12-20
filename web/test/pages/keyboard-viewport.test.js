// The keyboard page follows the visible area when the on-screen keyboard opens.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { followVisualViewport, visibleHeight } from '../../public/js/pages/keyboard-viewport.js';

test('visibleHeight uses the visual viewport height, rounded', () => {
  assert.equal(visibleHeight({ height: 411.6 }, 844), 412);
});

test('visibleHeight falls back when there is no visual viewport or it is unusable', () => {
  assert.equal(visibleHeight(null, 844), 844);
  assert.equal(visibleHeight({ height: 0 }, 844), 844);
  assert.equal(visibleHeight({ height: Number.NaN }, 844), 844);
  assert.equal(visibleHeight({}, 844), 844);
});

function fakeWindow(viewport) {
  const listeners = {};
  const vv = viewport === null ? undefined : {
    ...viewport,
    addEventListener: (type, fn) => { listeners[type] = fn; },
    removeEventListener: (type) => { delete listeners[type]; },
  };
  return { innerHeight: 844, visualViewport: vv, listeners };
}

test('followVisualViewport reports the height now and on every resize', () => {
  const win = fakeWindow({ height: 844 });
  const heights = [];
  const stop = followVisualViewport(win, (h) => heights.push(h));
  assert.deepEqual(heights, [844]);
  win.visualViewport.height = 400;
  win.listeners.resize();
  assert.deepEqual(heights, [844, 400]);
  stop();
  assert.equal(win.listeners.resize, undefined, 'stop removes the listener');
});

test('followVisualViewport falls back to the window height without a visual viewport', () => {
  const win = fakeWindow(null);
  const heights = [];
  followVisualViewport(win, (h) => heights.push(h));
  assert.deepEqual(heights, [844]);
});
