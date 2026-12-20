// Pure rules for the Media page: time text, position estimates, seek and volume maths, and the
// send throttle. No DOM, so every rule is covered by web/test/pages/media-format.test.js.
// Port of the Android MediaFormat rules.

/** Seek step for the back and forward buttons. */
export const MEDIA_SKIP_MS = 10_000;

/** `m:ss`, or `h:mm:ss` from one hour up. Negative input reads as zero. */
export function formatMediaTime(ms) {
  const total = Math.floor(Math.max(0, Number(ms) || 0) / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const seconds = total % 60;
  const ss = String(seconds).padStart(2, '0');
  return hours > 0 ? `${hours}:${String(minutes).padStart(2, '0')}:${ss}` : `${minutes}:${ss}`;
}

/** The time left, as `-m:ss`, or `Live` when the length is unknown. */
export function remainingLabel(positionMs, durationMs) {
  if (!(durationMs > 0)) return 'Live';
  return `-${formatMediaTime(Math.max(0, durationMs - Math.max(0, positionMs)))}`;
}

/**
 * Position to show now. The snapshot position was read on the PC. While playing, the time that
 * passed on this device since the snapshot arrived is added, so the two clocks are never compared.
 * A known length caps the estimate.
 */
export function mediaPositionMs({ positionMs, playing, durationMs, receivedAtMs, nowMs }) {
  const base = Math.max(0, Number(positionMs) || 0);
  const estimate = playing ? base + Math.max(0, nowMs - receivedAtMs) : base;
  return durationMs > 0 ? Math.min(estimate, durationMs) : estimate;
}

/** Seek bar fill for a position. Unknown length gives 0. */
export function seekFraction(positionMs, durationMs) {
  if (!(durationMs > 0)) return 0;
  return Math.min(1, Math.max(0, positionMs / durationMs));
}

/** The position for a seek bar fraction, clamped to the track. */
export function seekPositionFor(fraction, durationMs) {
  if (!(durationMs > 0) || Number.isNaN(fraction)) return 0;
  return Math.round(Math.min(1, Math.max(0, fraction)) * durationMs);
}

/** `42%` for a 0 to 1 volume. */
export function formatVolumePercent(volume) {
  const clamped = Number.isNaN(volume) ? 0 : Math.min(1, Math.max(0, volume));
  return `${Math.round(clamped * 100)}%`;
}

/** Repeat button cycle: off, all, track, off. */
export function nextRepeatMode(current) {
  if (current === 'REPEAT_MODE_ALL') return 'REPEAT_MODE_TRACK';
  if (current === 'REPEAT_MODE_TRACK') return 'REPEAT_MODE_OFF';
  return 'REPEAT_MODE_ALL';
}

/**
 * Limits sends during a drag to one per interval. A value inside the interval is dropped. The
 * release always sends the final value, so the PC ends on the value the finger stopped at.
 */
export class DragThrottle {
  constructor(intervalMs) {
    this.intervalMs = intervalMs;
    this.lastSentAt = null;
  }

  onDrag(volume, nowMs) {
    if (this.lastSentAt !== null && nowMs - this.lastSentAt < this.intervalMs) return null;
    this.lastSentAt = nowMs;
    return volume;
  }

  onRelease(volume) {
    this.lastSentAt = null;
    return volume;
  }
}
