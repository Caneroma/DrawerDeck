// Pure touchpad gesture recogniser. The page feeds it pointer events (down, move, up, cancel with
// a time in ms) and it answers with actions: { kind: 'move', dx, dy } for one finger,
// { kind: 'scroll', dx, dy } in wheel notches for two or more fingers, and { kind: 'tap', fingers }
// when a short touch with little travel ends. Rules follow the Android TouchpadPage.
import { createAccumulator } from './gestures-accumulator.js';
import {
  DEFAULT_SENSITIVITY,
  PALM_CONTACT_PX,
  SCROLL_NOTCH_PX,
  TAP_TIMEOUT_MS,
  TOUCH_SLOP_PX,
  clampSensitivity,
} from './gestures-constants.js';

const DEFAULTS = Object.freeze({
  sensitivity: DEFAULT_SENSITIVITY,
  naturalScroll: true,
  notchPx: SCROLL_NOTCH_PX,
  touchSlopPx: TOUCH_SLOP_PX,
  tapTimeoutMs: TAP_TIMEOUT_MS,
  palmContactPx: PALM_CONTACT_PX,
});

function centroidOf(pointers) {
  let x = 0;
  let y = 0;
  for (const p of pointers.values()) {
    x += p.x;
    y += p.y;
  }
  const n = pointers.size || 1;
  return { x: x / n, y: y / n };
}

function isPalm(event, limit) {
  const width = Number.isFinite(event.width) ? event.width : 0;
  const height = Number.isFinite(event.height) ? event.height : 0;
  return Math.max(width, height) >= limit;
}

export function createGestureRecogniser(options = {}) {
  const config = { ...DEFAULTS, ...options, sensitivity: clampSensitivity(options.sensitivity ?? DEFAULTS.sensitivity) };
  const accumulator = createAccumulator();
  const pointers = new Map();
  const ignored = new Set();
  let gesture = null;

  // Called whenever a finger lands or lifts: the next movement is measured from here, so the
  // pointer does not jump when the finger count changes.
  function rebase() {
    const centroid = centroidOf(pointers);
    gesture.reference = centroid;
    gesture.previous = centroid;
    gesture.key = [...pointers.keys()].sort().join(',');
    gesture.maxPointers = Math.max(gesture.maxPointers, pointers.size);
  }

  function startGesture(t) {
    gesture = { downAt: t, maxPointers: 0, maxDistance: 0, cancelled: false, reference: null, previous: null, key: '' };
  }

  function endGesture(t, actions) {
    const duration = t - gesture.downAt;
    const isTap = !gesture.cancelled
      && duration <= config.tapTimeoutMs
      && gesture.maxDistance <= config.touchSlopPx
      && gesture.maxPointers >= 1
      && gesture.maxPointers <= 2;
    if (isTap) actions.push({ kind: 'tap', fingers: gesture.maxPointers });
    gesture = null;
    accumulator.reset();
  }

  function onDown(event) {
    if (pointers.has(event.id) || ignored.has(event.id)) return;
    if (isPalm(event, config.palmContactPx)) {
      ignored.add(event.id);
      return;
    }
    if (!gesture) startGesture(event.t);
    pointers.set(event.id, { x: event.x, y: event.y });
    rebase();
  }

  function onMove(event, actions) {
    if (!pointers.has(event.id)) return;
    pointers.set(event.id, { x: event.x, y: event.y });
    if (gesture.cancelled) return;
    const key = [...pointers.keys()].sort().join(',');
    if (key !== gesture.key) {
      rebase();
      return;
    }
    const centroid = centroidOf(pointers);
    const delta = { x: centroid.x - gesture.previous.x, y: centroid.y - gesture.previous.y };
    const distance = Math.hypot(centroid.x - gesture.reference.x, centroid.y - gesture.reference.y);
    gesture.maxDistance = Math.max(gesture.maxDistance, distance);
    gesture.previous = centroid;
    if (pointers.size === 1) {
      const [dx, dy] = accumulator.addMove(delta.x * config.sensitivity, delta.y * config.sensitivity);
      if (dx !== 0 || dy !== 0) actions.push({ kind: 'move', dx, dy });
    } else {
      // Natural scroll keeps the finger direction; turning it off flips both axes.
      const sx = config.naturalScroll ? delta.x : -delta.x;
      const sy = config.naturalScroll ? delta.y : -delta.y;
      const [dx, dy] = accumulator.addScroll(sx, sy, config.notchPx);
      if (dx !== 0 || dy !== 0) actions.push({ kind: 'scroll', dx, dy });
    }
  }

  function onRelease(event, actions) {
    ignored.delete(event.id);
    if (!pointers.has(event.id)) return;
    pointers.delete(event.id);
    if (pointers.size === 0) {
      endGesture(event.t, actions);
      return;
    }
    rebase();
  }

  function onCancel(event) {
    ignored.delete(event.id);
    if (!pointers.has(event.id)) return;
    pointers.delete(event.id);
    if (!gesture) return;
    gesture.cancelled = true;
    if (pointers.size === 0) {
      gesture = null;
      accumulator.reset();
      return;
    }
    rebase();
  }

  return {
    /** Feeds one pointer event. Returns the actions it produced (possibly none). */
    handle(event) {
      const actions = [];
      if (event.type === 'down') onDown(event);
      else if (event.type === 'move') onMove(event, actions);
      else if (event.type === 'up') onRelease(event, actions);
      else if (event.type === 'cancel') onCancel(event);
      return actions;
    },
    setOptions(next) {
      if (next.sensitivity !== undefined) config.sensitivity = clampSensitivity(next.sensitivity);
      if (next.naturalScroll !== undefined) config.naturalScroll = Boolean(next.naturalScroll);
    },
    reset() {
      pointers.clear();
      ignored.clear();
      gesture = null;
      accumulator.reset();
    },
  };
}
