// The pictures a key can show that are not in the page set (icons.js). Each one is asked of the PC once, from its own
// small SVG file, and kept. A name the PC does not have shows a star. While a picture is on its way, or when the
// connection failed, the name shows instead, and the PC is not asked again until retry() (when the PC is back).

import { ICONS } from './icons.js';

const PENDING = 'pending';
const FAILED = 'failed';
const MISSING = 'missing';
const NAME = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const WHOLE = /^<svg [^<>]*>((?:<path d="[^"<>]*"\/>)+)<\/svg>$/;
const ELEMENT = /<path d="([^"<>]*)"\/>/g;
const PATH_DATA = /^[MmLlHhVvCcSsQqTtAaZzEe0-9 .,+-]+$/;

/** The file of a picture on the PC: `name.svg`, or `name.outline.svg` for `name:o`. Null for a text that is not a name. */
export function fileOf(name) {
  const outline = name.endsWith(':o');
  const base = outline ? name.slice(0, -2) : name;
  if (!NAME.test(base)) return null;
  return outline ? `${base}.outline.svg` : `${base}.svg`;
}

/** The path elements of a picture file, or null unless the file is one SVG of path data and nothing else. */
export function pathsOf(text) {
  const whole = WHOLE.exec(String(text));
  if (!whole) return null;
  for (const [, d] of whole[1].matchAll(ELEMENT)) {
    if (!PATH_DATA.test(d)) return null;
  }
  return whole[1];
}

const defaultRequest = (file) => fetch(`/pictures/${file}`, { cache: 'no-store', credentials: 'same-origin' });

/**
 * `request(file)` resolves to a response (status, ok, text()); `arrived(name)` is told when a picture is kept
 * or found missing, so that the page can draw it.
 */
export function createPictures({ request = defaultRequest, arrived = () => {} } = {}) {
  const state = new Map();    // name -> PENDING, FAILED, MISSING or the path elements

  /** The path elements to draw `name` with: null while it is not here yet (draw the name instead). */
  function markupOf(name) {
    if (Object.hasOwn(ICONS, name)) return ICONS[name];
    const file = fileOf(name);
    if (!file) return ICONS.star;
    if (!state.has(name)) {
      state.set(name, PENDING);
      load(name, file);
    }
    const got = state.get(name);
    if (got === PENDING || got === FAILED) return null;
    return got === MISSING ? ICONS.star : got;
  }

  async function load(name, file) {
    try {
      const response = await request(file);
      if (response.status === 404) {
        state.set(name, MISSING);
      } else if (!response.ok) {
        state.set(name, FAILED);
        return;
      } else {
        const paths = pathsOf(await response.text());
        if (paths === null) {
          state.set(name, FAILED);
          return;
        }
        state.set(name, paths);
      }
    } catch {
      state.set(name, FAILED);
      return;
    }
    arrived(name);
  }

  /** Forgets the pictures whose request failed, so the next draw asks for them again. */
  function retry() {
    for (const [name, got] of state) {
      if (got === FAILED) state.delete(name);
    }
  }

  return { markupOf, retry };
}
