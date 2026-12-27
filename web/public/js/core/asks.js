// The AI chats' asks (STREAM_CHAT_ASKS) are watched while the page is seen, by a device with both chat rights, and not while
// the calm clock covers the page: nobody can answer then. Hidden, covered or without the rights, the stream is let go at
// once. The store keeps the list; deck/answer-sheet.js shows it. Tested in web/test/core/asks-feed.test.js.

const RIGHTS = ['SCOPE_CHATS_READ', 'SCOPE_CHATS_ANSWER'];

/** `store` has getState (scopes), subscribe, watch and unwatch; `doc` is the page (visibilityState, visibilitychange). */
export function createAskFeed({ store, doc = globalThis.document }) {
  let on = false;          // the stream is watched now
  let running = false;     // start() was called and stop() was not
  let covered = false;     // the calm clock covers the page
  let unsubscribe = () => {};
  const seen = () => doc.visibilityState !== 'hidden' && !covered;
  const hasRights = () => {
    const scopes = store.getState().scopes ?? [];
    return RIGHTS.every((right) => scopes.includes(right));
  };
  function sync() {
    const want = running && seen() && hasRights();
    if (want === on) return;
    on = want;
    if (on) store.watch('chatAsks');
    else store.unwatch('chatAsks');
  }
  const onVisibility = () => sync();
  return {
    start() {
      if (running) return;
      running = true;
      doc.addEventListener('visibilitychange', onVisibility);
      unsubscribe = store.subscribe(sync);
      sync();
    },
    stop() {
      if (!running) return;
      running = false;
      doc.removeEventListener('visibilitychange', onVisibility);
      unsubscribe();
      unsubscribe = () => {};
      sync();
    },
    /** The calm clock covers the page (true) or is gone (false). */
    setCovered(value) {
      covered = value === true;
      sync();
    },
  };
}
