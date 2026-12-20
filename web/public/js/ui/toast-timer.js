// Pure countdown for toasts. Visible time stops while a toast is paused (hover or focus),
// and no toast lives past TOAST_CAP_MS of wall time, so a toast can never stick.
// Times are plain milliseconds from any clock the caller chooses.

export const TOAST_DURATION_MS = Object.freeze({ info: 3000, error: 6000 });
export const TOAST_CAP_MS = 10000;

export function createToastTimer({ kind = 'info', now }) {
  const baseMs = TOAST_DURATION_MS[kind] ?? TOAST_DURATION_MS.info;
  const createdAt = now;
  let pausedTotal = 0;
  let pausedAt = null;

  function visibleMs(at) {
    const ongoing = pausedAt === null ? 0 : at - pausedAt;
    return Math.max(0, at - createdAt - pausedTotal - ongoing);
  }

  return {
    pause(at) {
      if (pausedAt === null) pausedAt = at;
    },
    resume(at) {
      if (pausedAt !== null) {
        pausedTotal += at - pausedAt;
        pausedAt = null;
      }
    },
    isExpired(at) {
      return at - createdAt >= TOAST_CAP_MS || visibleMs(at) >= baseMs;
    },
    remainingMs(at) {
      const byVisible = baseMs - visibleMs(at);
      const byCap = TOAST_CAP_MS - (at - createdAt);
      return Math.max(0, Math.min(byVisible, byCap));
    },
  };
}
