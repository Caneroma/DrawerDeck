// The touchpad sender merges pointer moves and scrolls to one message per frame and flushes
// before any button, so clicks never overtake the movement that came before them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createPointerSender, pointerButtonEvent, pointerMoveEvent, pointerScrollEvent } from '../../public/js/pages/gestures-send.js';
import { decode, encode } from '../../public/js/core/proto.js';

function harness() {
  const sent = [];
  const frames = [];
  const sender = createPointerSender({
    send: (event) => sent.push(event),
    schedule: (fn) => frames.push(fn),
  });
  const nextFrame = () => {
    const fn = frames.shift();
    if (fn) fn();
  };
  return { sent, frames, sender, nextFrame };
}

test('moves in one frame are merged into one pointer move message', () => {
  const { sent, sender, nextFrame } = harness();
  sender.move(3, 1);
  sender.move(4, -2);
  assert.deepEqual(sent, []);
  nextFrame();
  assert.deepEqual(sent, [pointerMoveEvent(7, -1)]);
});

test('only one frame is scheduled however many events arrive before it runs', () => {
  const { frames, sender } = harness();
  sender.move(1, 0);
  sender.move(1, 0);
  sender.scroll(0, 1);
  assert.equal(frames.length, 1);
});

test('moves and scrolls in one frame are two messages, move first', () => {
  const { sent, sender, nextFrame } = harness();
  sender.scroll(0, -1);
  sender.move(5, 5);
  nextFrame();
  assert.deepEqual(sent, [pointerMoveEvent(5, 5), pointerScrollEvent(0, -1)]);
});

test('a frame with nothing pending sends nothing', () => {
  const { sent, sender, nextFrame } = harness();
  sender.move(0, 0);
  nextFrame();
  assert.deepEqual(sent, []);
});

test('a button flushes pending movement first, then sends the press', () => {
  const { sent, sender } = harness();
  sender.move(2, 0);
  sender.button('MOUSE_BUTTON_LEFT', true);
  sender.button('MOUSE_BUTTON_LEFT', false);
  assert.deepEqual(sent, [
    pointerMoveEvent(2, 0),
    pointerButtonEvent('MOUSE_BUTTON_LEFT', true),
    pointerButtonEvent('MOUSE_BUTTON_LEFT', false),
  ]);
});

test('flush sends pending movement now, and the frame that follows finds nothing', () => {
  const { sent, sender, nextFrame } = harness();
  sender.move(9, 9);
  sender.flush();
  assert.deepEqual(sent, [pointerMoveEvent(9, 9)]);
  nextFrame();
  assert.equal(sent.length, 1);
});

test('summed moves are clamped to the 1000 px protocol limit per message', () => {
  const { sent, sender, nextFrame } = harness();
  sender.move(900, 0);
  sender.move(900, -900);
  nextFrame();
  assert.deepEqual(sent, [pointerMoveEvent(1000, -900)]);
});

test('summed scroll is clamped to 20 notches per message', () => {
  const { sent, sender, nextFrame } = harness();
  sender.scroll(0, 15);
  sender.scroll(0, 15);
  nextFrame();
  assert.deepEqual(sent, [pointerScrollEvent(0, 20)]);
});

test('discard drops pending movement without sending it', () => {
  const { sent, sender, nextFrame } = harness();
  sender.move(4, 4);
  sender.discard();
  nextFrame();
  assert.deepEqual(sent, []);
});

test('the event builders use the wire names of deck.proto', () => {
  assert.deepEqual(pointerMoveEvent(1, -2), { pointerMove: { dx: 1, dy: -2 } });
  assert.deepEqual(pointerScrollEvent(0, 3), { pointerScroll: { dx: 0, dy: 3 } });
  assert.deepEqual(pointerButtonEvent('MOUSE_BUTTON_RIGHT', true), { pointerButton: { button: 'MOUSE_BUTTON_RIGHT', pressed: true } });
});

// While a button is held the sender repeats a move of 0,0 once a second, so the PC can tell a
// finger holding still from a lost connection.
const still = pointerMoveEvent(0, 0);
const stills = (sent) => sent.filter((event) => event.pointerMove).length;

function holding(t) {
  t.mock.timers.enable({ apis: ['setInterval'] });
  return harness();
}

test('a held button repeats a 0,0 move every second', (t) => {
  const { sent, sender } = holding(t);
  sender.button('MOUSE_BUTTON_LEFT', true);
  t.mock.timers.tick(999);
  assert.equal(stills(sent), 0);
  t.mock.timers.tick(1);
  assert.deepEqual(sent.at(-1), still);
  t.mock.timers.tick(2000);
  assert.equal(stills(sent), 3);
});

test('the repeat stops when the last held button is released', (t) => {
  const { sent, sender } = holding(t);
  sender.button('MOUSE_BUTTON_LEFT', true);
  sender.button('MOUSE_BUTTON_RIGHT', true);
  sender.button('MOUSE_BUTTON_RIGHT', false);
  t.mock.timers.tick(1000);
  assert.equal(stills(sent), 1);
  sender.button('MOUSE_BUTTON_LEFT', false);
  t.mock.timers.tick(5000);
  assert.equal(stills(sent), 1);
});

test('discard, for a lost connection, stops the repeat and a new press starts one', (t) => {
  const { sent, sender } = holding(t);
  sender.button('MOUSE_BUTTON_LEFT', true);
  sender.discard();
  t.mock.timers.tick(5000);
  assert.equal(stills(sent), 0);
  sender.button('MOUSE_BUTTON_LEFT', true);
  t.mock.timers.tick(1000);
  assert.equal(stills(sent), 1);
});

test('the 0,0 move reaches the wire as a pointer move', () => {
  const bytes = encode('Envelope', { protocolVersion: 1, input: still });
  assert.deepEqual(decode('Envelope', bytes).input, still);
});
