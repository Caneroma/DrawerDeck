// Pure maths for the volume thumbwheel. Values are volume in percentage points (0 to 100).
// Drag, travel and velocity are in CSS px (1 px is 1 dp), and velocity is px per second.
// Port of the Android WheelMath object. Tested in web/test/pages/wheel-math.test.js.

export const WHEEL = Object.freeze({
  /** Volume points moved per px of horizontal drag. A full range is about 333 px. */
  PERCENT_PER_DP: 0.30,
  /** Ridge spacing along the wheel, in px. */
  RIDGE_SPACING_DP: 8,
  /** Deceleration rate per millisecond, as UIScrollView uses. */
  DECELERATION_RATE: 0.998,
  /** Most ridge travel past an end during the rubber band. */
  RUBBER_BAND_MAX_DP: 12,
  /** Volume points between light ticks. */
  HAPTIC_STEP_PERCENT: 2,
  /** A release slower than this stops at once, with no momentum. */
  MIN_MOMENTUM_DP_PER_S: 50,
  /** Momentum counts as stopped once less than this much travel is left. */
  SETTLE_DP: 0.1,
  /** Ridges at the far ends keep this share of their centre strength. */
  RIDGE_EDGE_EMPHASIS: 0.2,
});

const FULL_PERCENT = 100;
const RUBBER_SLOPE = 0.55;
const PROJECTION_BASE_MS = 1000;
const PROJECTION_FACTOR = WHEEL.DECELERATION_RATE / (1 - WHEEL.DECELERATION_RATE);
// The velocity falls by the deceleration rate each millisecond, so it decays this fast per second.
const DECAY_PER_SECOND = -Math.log(WHEEL.DECELERATION_RATE) * 1000;

export function clampPercent(value) {
  return Number.isNaN(value) ? 0 : Math.min(FULL_PERCENT, Math.max(0, value));
}

export function dragDeltaPercent(dragPx) {
  return dragPx * WHEEL.PERCENT_PER_DP;
}

/** The volume after a drag of `dragPx` from `current`, clamped. */
export function dragTo(current, dragPx) {
  return clampPercent(current + dragDeltaPercent(dragPx));
}

/** Ridge offset in px for a volume, so the ridges move exactly with the value. */
export function ridgeOffsetDp(percent) {
  return percent / WHEEL.PERCENT_PER_DP;
}

/** Distance a release at `velocity` px per second carries, in px. */
export function projectionDp(velocity) {
  return (velocity / PROJECTION_BASE_MS) * PROJECTION_FACTOR;
}

export function projectionPercent(velocity) {
  return projectionDp(velocity) * WHEEL.PERCENT_PER_DP;
}

/** Where momentum comes to rest, clamped to the range. */
export function momentumStopPercent(startPercent, velocity) {
  return clampPercent(startPercent + projectionPercent(velocity));
}

/** How far past an end the momentum would carry the wheel, in px. Zero when it stops inside. */
export function momentumExcessDp(startPercent, velocity) {
  const raw = startPercent + projectionPercent(velocity);
  if (raw > FULL_PERCENT) return (raw - FULL_PERCENT) / WHEEL.PERCENT_PER_DP;
  if (raw < 0) return raw / WHEEL.PERCENT_PER_DP;
  return 0;
}

/** The unclamped volume `elapsedSeconds` into the momentum. */
export function momentumPercentAt(startPercent, velocity, elapsedSeconds) {
  return startPercent + projectionPercent(velocity) * (1 - Math.exp(-DECAY_PER_SECOND * elapsedSeconds));
}

/** True once the momentum has less than SETTLE_DP of travel left. */
export function momentumSettled(velocity, elapsedSeconds) {
  return Math.abs(projectionDp(velocity)) * Math.exp(-DECAY_PER_SECOND * elapsedSeconds) < WHEEL.SETTLE_DP;
}

/** Ridge travel past an end for an `excessDp` beyond it. Resists from the start, never passes the max. */
export function rubberBandTravelDp(excessDp) {
  const size = Math.abs(excessDp);
  const magnitude = WHEEL.RUBBER_BAND_MAX_DP * (1 - 1 / ((size * RUBBER_SLOPE) / WHEEL.RUBBER_BAND_MAX_DP + 1));
  return Math.sign(excessDp) * magnitude;
}

/** Volume points crossed from `from` to `to`: positive going up, negative going down. */
export function stepsCrossed(from, to, step = WHEEL.HAPTIC_STEP_PERCENT) {
  return Math.floor(to / step) - Math.floor(from / step);
}

/** Firm at either end, light on a step, none otherwise. A fast jump across steps is one tick. */
export function tickFor(from, to) {
  if ((from > 0 && to <= 0) || (from < FULL_PERCENT && to >= FULL_PERCENT)) return 'firm';
  if (stepsCrossed(from, to) !== 0) return 'light';
  return 'none';
}

/** Ridge strength from 1 at the centre to RIDGE_EDGE_EMPHASIS at the half width. */
export function ridgeEmphasis(distanceFromCentrePx, halfWidthPx) {
  if (halfWidthPx <= 0) return 1;
  const t = Math.min(1, Math.max(0, Math.abs(distanceFromCentrePx) / halfWidthPx));
  return 1 - (1 - WHEEL.RIDGE_EDGE_EMPHASIS) * t * t;
}

/** Screen reader text for the wheel, for example "Volume, 49 percent". */
export function describeVolume(percent) {
  return `Volume, ${Math.round(clampPercent(percent))} percent`;
}

/**
 * Release velocity in px per second from pointer samples `{ x, t }` (t in ms). Only samples in the
 * last `windowMs` count, so a finger that paused before lifting gives a velocity near zero.
 */
export function velocityFromSamples(samples, nowMs, windowMs = 100) {
  const recent = samples.filter((sample) => nowMs - sample.t <= windowMs);
  if (recent.length < 2) return 0;
  const first = recent[0];
  const last = recent[recent.length - 1];
  const span = last.t - first.t;
  if (span <= 0) return 0;
  return ((last.x - first.x) / span) * 1000;
}
