// What stands on a small tile (a 1x1 key on a phone): how many lines its name takes, and how the words of a name are
// put on those lines. A tile of 66 px and more has two lines; under that one. A name that takes two lines has its words
// split as many as fit on the first line and all the rest on the second, the second cut with "…" when too long (a word
// too long for the tile is cut, never broken). Pure: tested in web/test/deck/small-tiles.test.js.

/** How many lines the name of a 1x1 tile of `tile` px has: 2 from 66 px, else 1. */
export function linesFor(tile) {
  return tile >= 66 ? 2 : 1;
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

// the sizes a name may step down to, px
const STEPS = [12, 11, 10.5, 10];

/**
 * The size of a 1x1 name and its lines, so that no word is cut inside: `widths`, `space` and `dots` (the width of "…") are
 * measured at `size` px. Returns { size, rows: [{ ids, cut }] }: the biggest of `size` and the smaller steps at which every
 * line fits; else the smallest step, a line too long giving up whole words from its end (`cut`: it ends in "…"). A single
 * word too long even there stays, and CSS cuts it.
 */
export function fitRows(widths, { space, dots, room, lines, size }) {
  let at, k, rows;
  for (at of [size, ...STEPS.filter((step) => step < size)]) {
    k = at / size;
    rows = splitLines(widths.map((w) => w * k), { space: space * k, room, lines });
    const long = (ids) => ids.reduce((sum, i) => sum + widths[i] * k, (ids.length - 1) * space * k);
    if (rows.every((ids) => long(ids) <= room)) return { size: at, rows: rows.map((ids) => ({ ids, cut: false })) };
  }
  return {
    size: at,
    rows: rows.map((ids) => {
      let n = ids.length, used = ids.reduce((sum, i) => sum + widths[i] * k, (n - 1) * space * k);
      if (used <= room) return { ids, cut: false };
      while (n > 1 && used + dots * k > room) { n -= 1; used -= widths[ids[n]] * k + space * k; }
      return { ids: ids.slice(0, n), cut: n < ids.length };
    }),
  };
}

/**
 * What a 1x1 key shows of its name and its state. `state` is 'none' (nothing under the name), 'lamp' (On or Off alone) or
 * 'word' (any other word, or a time). On a tile under 100 px (a phone's): a lamp may give way to a second line of name,
 * since the lamp says it; a word never does, so its name has one line and the word stands under it. On a tile of 100 px
 * and more two lines and the state are kept when `fits` (they fit the tile), else one line of name, with the state.
 */
export function nameLayout({ tile, state, fits }) {
  const small = tile < 100;
  if (small) {
    if (state === 'none') return { lines: linesFor(tile), state: false };
    if (state === 'lamp') return linesFor(tile) === 2 ? { lines: 2, state: false } : { lines: 1, state: true };
    return { lines: 1, state: true };
  }
  if (state === 'none') return { lines: fits ? 2 : 1, state: false };
  return { lines: fits ? 2 : 1, state: true };
}

/** The state of a key: 'none', 'lamp' (only On or Off) or 'word' (any other word, or a time). */
export function stateKind({ word = '', time = '' }) {
  if (!word && !time) return 'none';
  if (!time && (word === 'On' || word === 'Off')) return 'lamp';
  return 'word';
}
