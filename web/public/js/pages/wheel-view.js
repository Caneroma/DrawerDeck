// The volume thumbwheel: a horizontal drag surface. Ridges are drawn on a canvas from the value, so
// they move with the finger and with the PC's own changes. Pointer Events with pointer capture, so a
// drag from anywhere on the wheel counts. Momentum and the rubber band follow WheelMath. The pure
// rules are in wheel-math.js and wheel-gesture.js; this file only handles the DOM.
import {
  WHEEL, clampPercent, dragTo, ridgeOffsetDp, tickFor, ridgeEmphasis, momentumPercentAt, momentumSettled,
  momentumExcessDp, rubberBandTravelDp, describeVolume, velocityFromSamples,
} from './wheel-math.js';
import { WheelGesture, RateGate } from './wheel-gesture.js';
import { DragThrottle } from './media-format.js';

const SEND_PER_SECOND = 15;
const LIGHT_TICK_GAP_MS = 40;
const STILL_RELEASE_MS = 80;
const RUBBER_MS = 300;
const KEY_STEP = 5;
const RIDGE_MAX_ALPHA = 0.32;
const EDGE_FADE = 0.22;

/**
 * Builds the wheel. Callbacks: `onChange(fraction)` (0 to 1, at most 15 times a second plus the final
 * value), `onFinished()` when a gesture ends, and `onUnmute()` once per gesture that moves the wheel
 * while muted. `haptic('light' | 'firm')` is optional. Returns { node, setState, destroy }.
 */
export function createVolumeWheel({ onChange, onFinished, onUnmute, haptic = () => {}, reduceMotion = () => false, doc = globalThis.document, win = globalThis.window }) {
  const node = doc.createElement('div');
  node.className = 'wheel';
  node.setAttribute('role', 'slider');
  node.setAttribute('aria-label', 'Volume');
  node.setAttribute('aria-valuemin', '0');
  node.setAttribute('aria-valuemax', '100');
  const canvas = doc.createElement('canvas');
  canvas.className = 'wheel-canvas';
  canvas.setAttribute('aria-hidden', 'true');
  node.appendChild(canvas);

  const gesture = new WheelGesture();
  const sendGate = new DragThrottle(1000 / SEND_PER_SECOND);
  const tickGate = new RateGate(LIGHT_TICK_GAP_MS);
  const raf = (fn) => win.requestAnimationFrame(fn);
  const caf = (id) => win.cancelAnimationFrame(id);
  const now = () => win.performance.now();

  let state = { percent: 0, muted: false, enabled: false };
  let external = 0;
  let live = 0;
  let interacting = false;
  let pressed = false;
  let moved = false;
  let activePointer = null;
  let samples = [];
  let lastX = 0;
  let lastMoveAt = 0;
  let heldPercent = 0;
  let coastFrame = null;
  let rubberFrame = null;
  let rubberDp = 0;
  let drawFrame = null;

  const shown = () => (interacting ? live : external);

  function scheduleDraw() {
    if (drawFrame !== null) return;
    drawFrame = raf(() => {
      drawFrame = null;
      draw();
    });
  }

  function draw() {
    const width = node.clientWidth;
    const height = node.clientHeight;
    if (width === 0 || height === 0) return;
    const dpr = win.devicePixelRatio || 1;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(height * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(height * dpr);
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    const styles = win.getComputedStyle(node);
    const colour = (name, fallback) => styles.getPropertyValue(name).trim() || fallback;
    const text = colour('--text', '#F3F1E8');
    const raised = colour('--raised', '#1C1D19');
    const accent = colour('--accent', '#DAFA9C');
    const base = state.muted && !interacting ? heldPercent : shown();
    const offset = ridgeOffsetDp(base) + rubberDp;
    const centre = width / 2;
    const spacing = WHEEL.RIDGE_SPACING_DP;
    const inset = 12;
    const first = Math.ceil((-centre - offset) / spacing);
    const last = Math.floor((width - centre - offset) / spacing);
    ctx.strokeStyle = text;
    ctx.lineCap = 'round';
    for (let index = first; index <= last; index += 1) {
      const x = centre + offset + index * spacing;
      const strength = ridgeEmphasis(x - centre, centre);
      ctx.globalAlpha = RIDGE_MAX_ALPHA * strength;
      ctx.lineWidth = 1 + 1.5 * strength;
      ctx.beginPath();
      ctx.moveTo(x, inset);
      ctx.lineTo(x, height - inset);
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    // Soft ends: the raised fill fades in from both edges, for the cylinder look.
    const fade = ctx.createLinearGradient(0, 0, width, 0);
    fade.addColorStop(0, raised);
    fade.addColorStop(EDGE_FADE, withAlpha(raised, 0));
    fade.addColorStop(1 - EDGE_FADE, withAlpha(raised, 0));
    fade.addColorStop(1, raised);
    ctx.fillStyle = fade;
    ctx.fillRect(0, 0, width, height);
    ctx.strokeStyle = accent;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(centre, inset);
    ctx.lineTo(centre, height - inset);
    ctx.stroke();
  }

  function render() {
    const value = Math.round(shown());
    node.setAttribute('aria-valuenow', String(value));
    node.setAttribute('aria-valuetext', `${describeVolume(shown()).replace('Volume, ', '')}${state.muted ? ', muted' : ''}`);
    node.setAttribute('aria-disabled', state.enabled ? 'false' : 'true');
    node.tabIndex = state.enabled ? 0 : -1;
    node.classList.toggle('is-disabled', !state.enabled);
    node.classList.toggle('is-muted', state.muted);
    node.classList.toggle('is-pressed', pressed && state.enabled);
    scheduleDraw();
  }

  function setLive(next, at) {
    const previous = live;
    live = next;
    const tick = tickFor(previous, next);
    if (tick === 'firm') haptic('firm');
    else if (tick === 'light' && tickGate.tryPass(at)) haptic('light');
    const send = sendGate.onDrag(next, at);
    if (send !== null) onChange(send / 100);
    render();
  }

  function endInteraction() {
    const wasMoved = moved;
    interacting = false;
    moved = false;
    gesture.onEnd();
    if (wasMoved) onChange(sendGate.onRelease(live) / 100);
    onFinished();
    render();
  }

  function cancelCoast() {
    if (coastFrame !== null) caf(coastFrame);
    coastFrame = null;
  }

  function startRubber(excess) {
    if (rubberFrame !== null) caf(rubberFrame);
    rubberFrame = null;
    if (reduceMotion() || excess === 0) {
      rubberDp = 0;
      return;
    }
    const travel = rubberBandTravelDp(excess);
    rubberDp = travel;
    const started = now();
    const step = () => {
      const progress = Math.min(1, (now() - started) / RUBBER_MS);
      rubberDp = travel * (1 - progress) * (1 - progress);
      render();
      rubberFrame = progress < 1 ? raf(step) : null;
    };
    rubberFrame = raf(step);
  }

  function startCoast(start, velocity) {
    const origin = now();
    const frame = (at) => {
      coastFrame = null;
      const elapsed = Math.max(0, (at - origin) / 1000);
      const raw = momentumPercentAt(start, velocity, elapsed);
      if (raw < 0 || raw > 100) {
        setLive(clampPercent(raw), at);
        startRubber(momentumExcessDp(start, velocity));
        endInteraction();
        return;
      }
      if (momentumSettled(velocity, elapsed)) {
        endInteraction();
        return;
      }
      setLive(raw, at);
      coastFrame = raf(frame);
    };
    coastFrame = raf(frame);
  }

  function release(velocity) {
    if (reduceMotion() || Math.abs(velocity) < WHEEL.MIN_MOMENTUM_DP_PER_S) {
      endInteraction();
    } else {
      startCoast(live, velocity);
    }
  }

  function onDown(event) {
    if (!state.enabled || event.button > 0) return;
    const wasCoasting = coastFrame !== null;
    cancelCoast();
    gesture.onEnd();
    node.setPointerCapture?.(event.pointerId);
    activePointer = event.pointerId;
    if (!interacting) live = external;
    interacting = true;
    pressed = true;
    moved = wasCoasting;
    samples = [{ x: event.clientX, t: event.timeStamp }];
    lastX = event.clientX;
    lastMoveAt = event.timeStamp;
    render();
  }

  function onMove(event) {
    if (event.pointerId !== activePointer) return;
    const dx = event.clientX - lastX;
    lastX = event.clientX;
    samples.push({ x: event.clientX, t: event.timeStamp });
    if (samples.length > 12) samples.shift();
    if (dx === 0) return;
    moved = true;
    lastMoveAt = event.timeStamp;
    for (const command of gesture.onMove(state.muted)) {
      if (command === 'unmute') onUnmute();
    }
    setLive(dragTo(live, dx), event.timeStamp);
  }

  function onUp(event) {
    if (event.pointerId !== activePointer) return;
    activePointer = null;
    pressed = false;
    if (moved) {
      // A finger that stopped before it lifted does not fling.
      const still = event.timeStamp - lastMoveAt > STILL_RELEASE_MS;
      release(still ? 0 : velocityFromSamples(samples, event.timeStamp));
    } else {
      interacting = false;
      render();
    }
  }

  function stepBy(delta) {
    if (!state.enabled) return;
    const target = clampPercent(shown() + delta);
    for (const command of gesture.onMove(state.muted)) {
      if (command === 'unmute') onUnmute();
    }
    live = target;
    onChange(target / 100);
    onFinished();
    gesture.onEnd();
    external = target;
    render();
  }

  function onKey(event) {
    const keys = {
      ArrowLeft: () => stepBy(-KEY_STEP),
      ArrowDown: () => stepBy(-KEY_STEP),
      ArrowRight: () => stepBy(KEY_STEP),
      ArrowUp: () => stepBy(KEY_STEP),
      Home: () => stepBy(-100),
      End: () => stepBy(100),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    action();
  }

  node.addEventListener('pointerdown', onDown);
  node.addEventListener('pointermove', onMove);
  node.addEventListener('pointerup', onUp);
  node.addEventListener('pointercancel', onUp);
  node.addEventListener('keydown', onKey);

  const resize = typeof win.ResizeObserver === 'function' ? new win.ResizeObserver(() => scheduleDraw()) : null;
  resize?.observe(node);

  return {
    node,
    setState(next) {
      const muted = next.muted === true;
      if (muted && !state.muted) heldPercent = clampPercent(next.percent);
      state = { percent: next.percent, muted, enabled: next.enabled === true };
      external = clampPercent(next.percent);
      render();
    },
    destroy() {
      cancelCoast();
      if (rubberFrame !== null) caf(rubberFrame);
      if (drawFrame !== null) caf(drawFrame);
      resize?.disconnect();
    },
  };
}

// Turns an rgb() or #hex colour into the same colour with the given alpha, for the edge fade.
function withAlpha(colour, alpha) {
  const hex = /^#([0-9a-f]{6})$/i.exec(colour);
  if (hex) {
    const value = parseInt(hex[1], 16);
    return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
  }
  const rgb = /^rgba?\(([^)]+)\)$/i.exec(colour);
  if (rgb) {
    const parts = rgb[1].split(',').slice(0, 3).map((part) => part.trim());
    return `rgba(${parts.join(', ')}, ${alpha})`;
  }
  return colour;
}
