import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mock } from 'node:test';
import { press, cancelPress } from '../../public/js/look/core.js';

// a key of 100 by 80 at the top left, with what press() asks of it
function key() {
  const listeners = {}, classes = new Set();
  const el = {
    classList: { add: (c) => classes.add(c), remove: (c) => classes.delete(c), toggle: (c, on) => (on ? classes.add(c) : classes.delete(c)) },
    addEventListener: (type, fn) => { listeners[type] = fn; },
    getAttribute: () => null,
    setPointerCapture: () => {},
    getBoundingClientRect: () => ({ left: 0, top: 0, right: 100, bottom: 80 }),
  };
  const fire = (type, more = {}) => listeners[type]?.({ button: 0, pointerId: 1, pointerType: 'touch', clientX: 50, clientY: 40, preventDefault: () => {}, ...more });
  return { el, fire, down: () => classes.has('down') };
}

// a key that can be held for a stop and one that holds keys, and what happened to them
function rig({ hold = false, keys = false } = {}) {
  const k = key(), log = [];
  press(k.el, {
    tap: () => log.push('tap'),
    hold: hold ? () => () => log.push('held') : undefined,
    keys: keys ? () => { log.push('down'); return () => log.push('up'); } : undefined,
  });
  return { ...k, log };
}

const timed = (name, fn) => test(name, () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try { fn(); } finally { mock.timers.reset(); }
});

timed('a hold of 0.6 s does its thing once, and lifting then is no tap', () => {
  const r = rig({ hold: true });
  r.fire('pointerdown');
  mock.timers.tick(599);
  assert.deepEqual(r.log, []);
  mock.timers.tick(1);
  r.fire('pointerup');
  assert.deepEqual(r.log, ['held']);
});

timed('a shorter press is a tap', () => {
  const r = rig({ hold: true });
  r.fire('pointerdown');
  mock.timers.tick(300);
  r.fire('pointerup');
  mock.timers.tick(1000);
  assert.deepEqual(r.log, ['tap']);
});

timed('sliding away, a cancel or a swipe ends the hold', () => {
  for (const end of [(r) => r.fire('pointermove', { clientX: 130 }), (r) => r.fire('pointermove', { clientX: 68 }), (r) => r.fire('pointercancel'), () => cancelPress()]) {
    const r = rig({ hold: true });
    r.fire('pointerdown');
    end(r);
    mock.timers.tick(1000);
    assert.deepEqual(r.log, []);
  }
});

timed('a button with nothing to hold for is pressed as ever, however long', () => {
  const r = rig();
  r.fire('pointerdown');
  mock.timers.tick(5000);
  r.fire('pointerup');
  assert.deepEqual(r.log, ['tap']);
});

timed('Enter and Space hold like a finger', () => {
  const r = rig({ hold: true });
  r.fire('keydown', { key: 'Enter' });
  r.fire('keydown', { key: 'Enter', repeat: true });
  mock.timers.tick(600);
  r.fire('keyup', { key: 'Enter' });
  assert.deepEqual(r.log, ['held']);
});

timed('keys are down from the touch to the lift, and lifting is no tap', () => {
  const r = rig({ keys: true });
  r.fire('pointerdown');
  assert.deepEqual(r.log, ['down']);
  r.fire('pointermove', { clientX: 60 });
  r.fire('pointerup');
  r.fire('lostpointercapture');
  assert.deepEqual(r.log, ['down', 'up']);
});

timed('keys come up when the finger slides away, also if it comes back', () => {
  const r = rig({ keys: true });
  r.fire('pointerdown');
  r.fire('pointermove', { clientX: 130 });
  assert.deepEqual(r.log, ['down', 'up']);
  assert.equal(r.down(), false);
  r.fire('pointermove', { clientX: 50 });
  r.fire('pointerup');
  assert.deepEqual(r.log, ['down', 'up']);
});

timed('keys come up on a cancel, a swipe, a lost capture and when the keyboard leaves', () => {
  for (const end of [(r) => r.fire('pointercancel'), () => cancelPress(), (r) => r.fire('lostpointercapture')]) {
    const r = rig({ keys: true });
    r.fire('pointerdown');
    end(r);
    assert.deepEqual(r.log, ['down', 'up']);
  }
  const r = rig({ keys: true });
  r.fire('keydown', { key: ' ' });
  r.fire('blur');
  assert.deepEqual(r.log, ['down', 'up']);
});

timed('a swipe lets go of every held key, not only the last pressed', () => {
  const a = rig({ keys: true }), b = rig({ keys: true });
  a.fire('pointerdown');
  b.fire('pointerdown', { pointerId: 2 });
  cancelPress();
  assert.deepEqual([...a.log, ...b.log], ['down', 'up', 'down', 'up']);
});

timed('a screen reader\'s press taps once', () => {
  const r = rig({ keys: true });
  r.fire('click', { detail: 0 });
  assert.deepEqual(r.log, ['tap']);
});

timed('a lift the key does not hear is heard on the window, and only while keys are down', () => {
  const heard = new Map();
  globalThis.addEventListener = (type, fn) => heard.set(type, fn);
  globalThis.removeEventListener = (type, fn) => { if (heard.get(type) === fn) heard.delete(type); };
  try {
    const r = rig({ keys: true });
    r.fire('pointerdown', { pointerId: 4 });
    heard.get('pointerup')({ pointerId: 9 });
    assert.deepEqual(r.log, ['down'], 'another finger');
    heard.get('pointerup')({ pointerId: 4 });
    assert.deepEqual(r.log, ['down', 'up']);
    assert.equal(heard.size, 0);
  } finally {
    delete globalThis.addEventListener;
    delete globalThis.removeEventListener;
  }
});
