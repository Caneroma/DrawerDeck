/**
 * What a tap on an app's info tile does: a button with rows opens its sheet, and only the action of one without rows is
 * run (a dimmed or offline button does neither). Pure: deck.js does what this names.
 */
export function tapKindOf(v, online) {
  if (!v) return 'none';
  if (v.rows) return v.info?.dimmed || !online ? 'none' : 'sheet';
  return v.acts ? 'act' : 'none';
}
