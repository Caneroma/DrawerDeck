// The text and image drawn in a macro key. Pure except loadMacroIcon, which takes the store as an
// argument so it can be tested with a fake. Tested in web/test/pages/macros-icon.test.js.

const MIN_ICON_PX = 10;

/**
 * Text drawn in a key. The PC's symbol is used as written. When it is blank, the first letter of the
 * label is used, then the first letter of the id, then a question mark.
 */
export function macroIconText(icon, label, id) {
  const trimmed = typeof icon === 'string' ? icon.trim() : '';
  if (trimmed) return trimmed;
  return firstLetter(label) ?? firstLetter(id) ?? '?';
}

/** Symbol size in px for a key of `keySizePx`. One symbol fills about 42 percent of the key. */
export function macroIconSizePx(text, keySizePx) {
  const length = [...text].length;
  const fraction = length <= 1 ? 0.42 : length === 2 ? 0.34 : length === 3 ? 0.28 : 0.22;
  return Math.max(MIN_ICON_PX, Math.round(keySizePx * fraction));
}

/** True when the PC has an icon image for this macro. Nothing is requested until it does. */
export function macroIconHasImage(macro) {
  return typeof macro?.iconHash === 'string' && macro.iconHash.trim() !== '';
}

/**
 * The icon image for a macro, from the store, or null. Null means the key shows its symbol. A failed
 * request also gives null, so a key never breaks.
 */
export async function loadMacroIcon(store, macro) {
  if (!macroIconHasImage(macro)) return null;
  try {
    return (await store.getMacroIcon(macro.id, macro.iconHash)) ?? null;
  } catch {
    return null;
  }
}

function firstLetter(text) {
  const trimmed = typeof text === 'string' ? text.trim() : '';
  if (!trimmed) return null;
  const first = [...trimmed][0];
  return first.toUpperCase();
}
