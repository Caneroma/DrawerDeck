// Turns fractional pixel deltas into the whole pointer and wheel steps the wire carries. Remainders
// are kept between calls. Values past the protocol clamp are dropped and reset that axis.
// Port of the Android PointerAccumulator (ui/pages/input/InputHelpers.kt).

export const MAX_MOVE = 1000;
export const MAX_SCROLL = 20;

function clampAxis(total, limit) {
  const raw = Math.trunc(total) + 0; // + 0 turns -0 into 0
  if (raw > limit) return { out: limit, rest: 0 };
  if (raw < -limit) return { out: -limit, rest: 0 };
  return { out: raw, rest: total - raw };
}

export function createAccumulator() {
  let moveX = 0;
  let moveY = 0;
  let scrollX = 0;
  let scrollY = 0;

  return {
    /** Pixel delta in, whole pointer pixels out: [dx, dy]. */
    addMove(dxPx, dyPx) {
      moveX += Number.isFinite(dxPx) ? dxPx : 0;
      moveY += Number.isFinite(dyPx) ? dyPx : 0;
      const x = clampAxis(moveX, MAX_MOVE);
      const y = clampAxis(moveY, MAX_MOVE);
      moveX = x.rest;
      moveY = y.rest;
      return [x.out, y.out];
    },

    /** Pixel delta in, wheel notches out: [dx, dy]. A bad notch size or delta does nothing. */
    addScroll(dxPx, dyPx, notchPx) {
      if (!Number.isFinite(dxPx) || !Number.isFinite(dyPx) || !Number.isFinite(notchPx) || notchPx <= 0) {
        return [0, 0];
      }
      scrollX += dxPx;
      scrollY += dyPx;
      const x = clampNotches(scrollX, notchPx);
      const y = clampNotches(scrollY, notchPx);
      scrollX = x.rest;
      scrollY = y.rest;
      return [x.out, y.out];
    },

    reset() {
      moveX = 0;
      moveY = 0;
      scrollX = 0;
      scrollY = 0;
    },
  };
}

// Content follows the fingers, so the notch count is the negated pixel total.
function clampNotches(pixels, notchPx) {
  const raw = Math.trunc(-(pixels / notchPx)) + 0; // + 0 turns -0 into 0
  if (raw > MAX_SCROLL) return { out: MAX_SCROLL, rest: 0 };
  if (raw < -MAX_SCROLL) return { out: -MAX_SCROLL, rest: 0 };
  return { out: raw, rest: pixels + raw * notchPx };
}
