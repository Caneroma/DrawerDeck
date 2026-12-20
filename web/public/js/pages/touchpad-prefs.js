// Touchpad preferences kept in this browser: pointer sensitivity and natural scroll. The Settings
// rows and the touchpad page share one store, so a change made in Settings applies at once.
import { browserStorage } from '../core/persist.js';
import { DEFAULT_SENSITIVITY, clampSensitivity } from './gestures-constants.js';

export const PREFS_KEY = 'open-deck.touchpad';

export function sanitizePrefs(raw) {
  const source = raw && typeof raw === 'object' ? raw : {};
  const sensitivity = Number.isFinite(source.sensitivity)
    ? clampSensitivity(Math.round(source.sensitivity * 10) / 10)
    : DEFAULT_SENSITIVITY;
  return {
    sensitivity,
    naturalScroll: typeof source.naturalScroll === 'boolean' ? source.naturalScroll : true,
  };
}

export function readPrefs(storage) {
  try {
    const raw = storage.getItem(PREFS_KEY);
    return sanitizePrefs(raw === null ? null : JSON.parse(raw));
  } catch {
    return sanitizePrefs(null);
  }
}

export function writePrefs(storage, prefs) {
  try {
    storage.setItem(PREFS_KEY, JSON.stringify(sanitizePrefs(prefs)));
  } catch {
    // Storage blocked: the setting lasts for this visit only.
  }
}

export function createPrefs(storage = browserStorage()) {
  let current = readPrefs(storage);
  const listeners = new Set();
  return {
    get: () => current,
    set(patch) {
      current = sanitizePrefs({ ...current, ...patch });
      writePrefs(storage, current);
      for (const listener of listeners) listener(current);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

/** The one preferences store the page and the Settings rows share. */
export const touchpadPrefs = createPrefs();
