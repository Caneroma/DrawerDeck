// Gesture state for the volume wheel. Pure, so the once-per-gesture unmute and the haptic rate
// limit are tested in web/test/pages/wheel-math.test.js. Port of WheelGesture and RateGate.

/**
 * Decides what one wheel gesture sends. A gesture that moves the wheel while muted sends one
 * unmute, through the same path as the mute button, before its first volume update. The wheel
 * never mutes by itself. onEnd starts the next gesture, which may unmute again.
 */
export class WheelGesture {
  constructor() {
    this.unmuteSent = false;
  }

  /** Commands for a move of the wheel, given whether the page is muted when it happens. */
  onMove(muted) {
    if (muted && !this.unmuteSent) {
      this.unmuteSent = true;
      return ['unmute'];
    }
    return [];
  }

  onEnd() {
    this.unmuteSent = false;
  }
}

/** Lets one event through per interval. Used for haptic ticks. */
export class RateGate {
  constructor(intervalMs) {
    this.intervalMs = intervalMs;
    this.lastPassMs = null;
  }

  tryPass(nowMs) {
    if (this.lastPassMs !== null && nowMs - this.lastPassMs < this.intervalMs) return false;
    this.lastPassMs = nowMs;
    return true;
  }
}
