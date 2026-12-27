// Requests in flight: each gets an id, waits for the Response with that id, and gives up after a
// timeout. Every promise resolves; failures come back as `{ ok: false, code, message, retryable }`.

import { requestErrorText } from "./messages.js";

export function failure(code, retryable = true) {
  return { ok: false, code, message: requestErrorText(code), retryable };
}

/**
 * `encode(id, body)` returns the frame bytes (it may throw). `send(bytes)` returns false when the
 * socket cannot take the frame.
 */
export function createRequestTracker({ clock, timeoutMs, encode, send }) {
  const pending = new Map();
  let nextId = 1;

  return {
    request(body, { timeoutMs: limitMs = timeoutMs } = {}) {
      const id = nextId;
      nextId += 1;
      let bytes;
      try {
        bytes = encode(id, body);
      } catch {
        return Promise.resolve(failure("INTERNAL", false));
      }
      return new Promise((resolve) => {
        const timer = clock.setTimeout(() => {
          if (pending.delete(id)) resolve(failure("TIMEOUT"));
        }, limitMs);
        pending.set(id, { resolve, timer });
        if (!send(bytes)) {
          clock.clearTimeout(timer);
          pending.delete(id);
          resolve(failure("NOT_CONNECTED"));
        }
      });
    },
    /** Settles the request a Response answers. Responses for unknown ids are ignored. */
    resolve(response) {
      const entry = pending.get(response.id);
      if (!entry) return;
      pending.delete(response.id);
      clock.clearTimeout(entry.timer);
      if (response.ok) {
        entry.resolve({ ok: true, response });
        return;
      }
      const code = response.error?.code || "INTERNAL";
      entry.resolve({
        ok: false,
        code,
        message: requestErrorText(code, response.error?.message),
        retryable: Boolean(response.error?.retryable),
      });
    },
    /** Fails every request in flight with `code`. */
    failAll(code) {
      const waiting = [...pending.values()];
      pending.clear();
      for (const entry of waiting) {
        clock.clearTimeout(entry.timer);
        entry.resolve(failure(code));
      }
    },
  };
}
