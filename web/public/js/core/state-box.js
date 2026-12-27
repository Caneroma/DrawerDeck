// A small observable holding one immutable state object. Every change makes a new object.
// Listeners run in a microtask, so several changes in one turn cause one notification.

function shallowEqual(a, b) {
  const keys = Object.keys(a);
  if (keys.length !== Object.keys(b).length) return false;
  return keys.every((key) => Object.prototype.hasOwnProperty.call(b, key) && Object.is(a[key], b[key]));
}

export function createStateBox(initial) {
  let state = Object.freeze({ ...initial });
  const listeners = new Set();
  let scheduled = false;

  function notify() {
    scheduled = false;
    const snapshot = state;
    for (const listener of [...listeners]) {
      try {
        listener(snapshot);
      } catch {
        // One failing subscriber must not stop the others.
      }
    }
  }

  return {
    get: () => state,
    /** Merges `patch` into the state. Unchanged values do not notify. */
    set(patch) {
      const next = Object.freeze({ ...state, ...patch });
      if (shallowEqual(next, state)) return;
      state = next;
      if (!scheduled) {
        scheduled = true;
        queueMicrotask(notify);
      }
    },
    /** Merges `patch` without telling the listeners: for a value that is read on a timer, not painted from the news. The next
     *  change that does notify carries it. */
    quiet(patch) {
      state = Object.freeze({ ...state, ...patch });
    },
    /** Calls `listener(state)` after each batch of changes. Returns the unsubscribe function. */
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}
