// A button's own picture from the PC (GetMacroIcon, for a macro with an icon hash): asked once for each hash, kept as an
// object URL, the old URL let go when the hash changes. Nothing is asked while the PC is away; a failed request is asked
// again after RETRY_MS. Used by the deck's keys, level cards and game tiles (deck/deck.js). Tested in
// web/test/deck/art-model.test.js.

export const RETRY_MS = 60_000;

/**
 * `fetchIcon(id, hash)` gives { mime, data } or null; `toUrl(icon)` makes the URL; `release(url)` lets it go; `online()` says
 * whether the PC is there; `paint()` is called when a picture arrives. Returns `artOf(macro)`: the URL to show, or null
 * (the caller shows its stand-in until the picture is there).
 */
export function createArtCache({ fetchIcon, toUrl, release, online = () => true, paint = () => {}, now = () => Date.now() }) {
  const held = new Map();   // macro id -> { hash, url, pending, failedAt }
  return function artOf(macro) {
    if (!macro?.iconHash) return null;
    const { id, iconHash: hash } = macro;
    const hit = held.get(id);
    if (hit?.hash === hash) {
      if (hit.url) return hit.url;
      if (hit.pending || now() - hit.failedAt < RETRY_MS) return null;
    }
    if (!online()) return null;
    if (hit?.url) release(hit.url);
    const entry = { hash, url: null, pending: true, failedAt: 0 };
    held.set(id, entry);
    new Promise((resolve) => resolve(fetchIcon(id, hash)))
      .catch(() => null)
      .then((icon) => {
        if (held.get(id) !== entry) return;   // another hash came meanwhile: this picture is not for the button any more
        entry.pending = false;
        if (!icon?.data) { entry.failedAt = now(); return; }
        entry.url = toUrl(icon);
        paint();
      });
    return null;
  };
}

/** Whether a key or a level card of a macro takes its own picture from the PC: an icon hash, and no icon of its own (the PC's
 *  icon wins there). A game's tile takes its picture whatever its icon is (deck.js). */
export function wantsArt(macro) {
  return Boolean(macro?.iconHash) && !String(macro.icon ?? '').trim();
}

/**
 * The picture a key shows in its icon place, when it is the button's own: only where the view shows the button's picture
 * (`picture`, pictureFor(macro)), not a warning, a crossed picture (slash) or a steps line's picture (`stepsState` not 'none').
 */
export function keyArtOf(artOf, macro, view, picture, stepsState = 'none') {
  if (!wantsArt(macro) || stepsState !== 'none' || view.slash || view.icon !== picture) return null;
  return artOf(macro);
}
