// Pure pull-to-refresh rules. The DOM helper (pull.js) feeds these with touch distances.

export const PULL_THRESHOLD_PX = 72;
export const PULL_MAX_PX = 120;
export const PULL_TIMEOUT_MS = 4000;

// The finger moves the indicator at half speed, never upward, never past the cap.
export function pullDistance(rawDy) {
  if (!(rawDy > 0)) return 0;
  return Math.min(PULL_MAX_PX, rawDy * 0.5);
}

export function shouldRefresh(distance) {
  return distance >= PULL_THRESHOLD_PX;
}

export function pullPhase({ refreshing, elapsedMs }) {
  if (!refreshing) return 'idle';
  return elapsedMs >= PULL_TIMEOUT_MS ? 'done' : 'refreshing';
}
