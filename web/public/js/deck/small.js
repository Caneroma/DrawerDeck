// What stands on a 1x1 key: its name on up to two lines, the words put on those lines, and the steps the picture, the name
// and the packed layout of a phone take when the two lines and the state do not fit. A 1x1 key always shows picture, name and state (a phone's lamp
// says On or Off too). The name is never smaller than its size, except on a tablet's tile; a word that still does not fit
// is cut with "…". Pure: tested in web/test/deck/small-tiles.test.js.

/** The steps a 1x1 key's picture takes down from its own size, px (its own is 22, 20, 18 or 16 by the width of its tile). */
export const PICTURE_STEPS = [18, 16];
/** The steps a tablet's 1x1 name takes down from its own size, px. A phone's name keeps its size. */
export const NAME_STEPS = [16, 14];
/** The picture of a phone's 1x1 key packed (client.css, .key.packed): 16 px, and its names, px, tried in this order. */
export const PACKED_PICTURE = 16;
export const PACKED_NAMES = [13, 12, 11.5];
/** Two names smaller still, tried after 11.5 px only when a single word is too wide for its line (packedAfter). */
export const PACKED_LAST_NAMES = [11, 10.5];

/**
 * The steps a 1x1 key takes, in the order they are tried: { pic, name, packed }. The picture steps come first; a tablet's
 * name steps follow. A phone then takes the packed layout with its names (a name is never bigger than its own size); only
 * when that does not fit either is a word cut with "…" (packedAfter may add two smaller names first).
 */
export function smallSteps({ pic0, name0, tablet }) {
  const pics = [pic0, ...(pic0 <= 22 ? PICTURE_STEPS.filter((s) => s < pic0) : [])];
  const plain = pics.map((pic) => ({ pic, name: name0, packed: false }));
  if (tablet) return [...plain, ...NAME_STEPS.filter((s) => s < name0).map((name) => ({ pic: pics.at(-1), name, packed: false }))];
  return [...plain, ...PACKED_NAMES.filter((s) => s <= name0).map((name) => ({ pic: PACKED_PICTURE, name, packed: true }))];
}

/**
 * The steps a packed key tries after `step` when it did not fit: at 11.5 px, and only when `fit.long` (a single word is wider
 * than its line), 11 and 10.5 px. A line or the height that does not fit is no reason: the word is cut at 11.5 instead.
 */
export function packedAfter(step, fit) {
  if (!step.packed || step.name !== PACKED_NAMES.at(-1) || !fit.long) return [];
  return PACKED_LAST_NAMES.map((name) => ({ pic: PACKED_PICTURE, name, packed: true }));
}

/** Whether a word is wider than the room of its line: it stands on its line whole or not at all. */
export function anyLongWord(widths, room) {
  return widths.some((w) => w > room);
}

/**
 * The words of a name on its lines, as indexes into `widths` (the width of each word, `space` the width of a space, `room`
 * the width of the line, `lines` how many there may be). The last line takes all the words that are left.
 */
export function splitLines(widths, { space, room, lines }) {
  const rows = [];
  let row = [], used = 0;
  widths.forEach((w, i) => {
    const grown = row.length ? used + space + w : w;
    if (row.length && grown > room && rows.length + 1 < lines) {
      rows.push(row);
      row = [i];
      used = w;
    } else {
      row.push(i);
      used = grown;
    }
  });
  if (row.length) rows.push(row);
  return rows;
}

/**
 * The lines of a name at the size its widths are measured at. Returns { whole, rows: [{ ids, cut }] }: `whole` is true when
 * every word fits its line; `cut` is true for a line that gives up its last words, which then ends in "…" (`dots` is the
 * width of "…"). A single word too long for the line stays whole in `ids`, and CSS cuts it, but `whole` is false.
 */
export function fitRows(widths, { space, dots, room, lines }) {
  let whole = true;
  const rows = splitLines(widths, { space, room, lines }).map((ids) => {
    let n = ids.length, used = ids.reduce((sum, i) => sum + widths[i], (n - 1) * space);
    if (used > room) whole = false;
    while (used > room && n > 1 && used + dots > room) { n -= 1; used -= widths[ids[n]] + space; }
    return { ids: ids.slice(0, n), cut: n < ids.length };
  });
  return { whole: whole && rows.every((row) => !row.cut), rows };
}

/** The state of a key: 'none', 'lamp' (only On or Off) or 'word' (any other word, or a time). */
export function stateKind({ word = '', time = '' }) {
  if (!word && !time) return 'none';
  if (!time && (word === 'On' || word === 'Off')) return 'lamp';
  return 'word';
}
