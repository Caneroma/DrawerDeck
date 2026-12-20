// Colour theme choice. The id is stored in localStorage and applied to <html data-theme>
// before the first paint by boot.js, which uses the same storage key.
import { PALETTES, DEFAULT_THEME_ID } from './palettes.js';

export const THEME_STORAGE_KEY = 'open-deck-web.theme';

export function resolveThemeId(raw) {
  return PALETTES.some((p) => p.id === raw) ? raw : DEFAULT_THEME_ID;
}

export function paletteFor(id) {
  return PALETTES.find((p) => p.id === resolveThemeId(id));
}

export function readStoredTheme(storage = globalThis.localStorage) {
  try {
    return resolveThemeId(storage.getItem(THEME_STORAGE_KEY));
  } catch {
    return DEFAULT_THEME_ID;
  }
}

export function applyTheme(id, { root = globalThis.document?.documentElement, storage = globalThis.localStorage } = {}) {
  const resolved = resolveThemeId(id);
  if (root) root.dataset.theme = resolved;
  try {
    storage.setItem(THEME_STORAGE_KEY, resolved);
  } catch {
    // Storage can be unavailable (private browsing). The theme still applies for this visit.
  }
  return resolved;
}
