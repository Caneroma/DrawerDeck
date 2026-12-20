// Sends touchpad movement at most once per animation frame. Moves and scrolls that arrive in the
// same frame are summed, so the rate is capped (about 60 a second) without losing distance. A
// button press flushes the pending movement first, so a click never overtakes the move before it.
import { MAX_MOVE, MAX_SCROLL } from './gestures-accumulator.js';
import { SEND_FRAME_FALLBACK_MS } from './gestures-constants.js';

export function pointerMoveEvent(dx, dy) {
  return { pointerMove: { dx, dy } };
}

export function pointerScrollEvent(dx, dy) {
  return { pointerScroll: { dx, dy } };
}

/** button: a MOUSE_BUTTON_* wire name. */
export function pointerButtonEvent(button, pressed) {
  return { pointerButton: { button, pressed } };
}

const defaultSchedule = (fn) => {
  if (typeof globalThis.requestAnimationFrame === 'function') globalThis.requestAnimationFrame(() => fn());
  else setTimeout(fn, SEND_FRAME_FALLBACK_MS);
};

const clamp = (value, limit) => Math.max(-limit, Math.min(limit, value));

export function createPointerSender({ send, schedule = defaultSchedule }) {
  let moveX = 0;
  let moveY = 0;
  let scrollX = 0;
  let scrollY = 0;
  let queued = false;

  function flush() {
    queued = false;
    if (moveX !== 0 || moveY !== 0) send(pointerMoveEvent(moveX, moveY));
    if (scrollX !== 0 || scrollY !== 0) send(pointerScrollEvent(scrollX, scrollY));
    moveX = 0;
    moveY = 0;
    scrollX = 0;
    scrollY = 0;
  }

  function queue() {
    if (queued) return;
    queued = true;
    schedule(flush);
  }

  return {
    move(dx, dy) {
      moveX = clamp(moveX + dx, MAX_MOVE);
      moveY = clamp(moveY + dy, MAX_MOVE);
      queue();
    },
    scroll(dx, dy) {
      scrollX = clamp(scrollX + dx, MAX_SCROLL);
      scrollY = clamp(scrollY + dy, MAX_SCROLL);
      queue();
    },
    /** Sends pending movement now. */
    flush,
    /** Sends pending movement, then the button event, in that order. */
    button(button, pressed) {
      flush();
      send(pointerButtonEvent(button, pressed));
    },
    /** Drops pending movement, for a disconnect or a cancelled gesture. */
    discard() {
      moveX = 0;
      moveY = 0;
      scrollX = 0;
      scrollY = 0;
    },
  };
}
