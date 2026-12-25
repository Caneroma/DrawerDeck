// Where the buttons of a page stand in its grid, without a screen: which of the PC's two arrangements a window uses,
// and the order and places of an arranged page. The PC sends `phonePlace` (3 in a row) and `tabletPlace` (4 in a row)
// only for a page that was arranged by hand. Pure: tested in web/test/deck/grid.test.js.

const COLUMNS = Object.freeze({ phonePlace: 3, tabletPlace: 4 });

/**
 * The arrangement a window of `width` by `height` shows: 'phonePlace', 'tabletPlace' from 600 wide, or null where the
 * page has columns of its own (a phone on its side, a window too narrow for three). The numbers are client.css's.
 */
export function fieldFor(width, height) {
  if (height <= 480 || width < 340) return null;
  return width < 600 ? 'phonePlace' : 'tabletPlace';
}

const reading = (field) => (a, b) =>
  (a[field]?.row ?? 0) - (b[field]?.row ?? 0) || (a[field]?.column ?? 0) - (b[field]?.column ?? 0);

/**
 * How `macros` stand for the arrangement `field`: { macros, columns, places }. `macros` is in the order it is read.
 * `places` (id -> { row, column }, from 0) and `columns` are set only when the page was arranged for this window; else
 * null, and the page fills itself. Where a window has columns of its own an arranged page is read row by row, without
 * its gaps.
 */
export function arrangementOf(macros, field) {
  const has = (name) => macros.some((m) => m[name]);
  if (field && has(field)) {
    const sorted = [...macros].sort(reading(field));
    const places = new Map(sorted.filter((m) => m[field]).map((m) => [m.id, { row: m[field].row ?? 0, column: m[field].column ?? 0 }]));
    return { macros: sorted, columns: COLUMNS[field], places };
  }
  const read = field ? null : ['phonePlace', 'tabletPlace'].find(has);
  return { macros: read ? [...macros].sort(reading(read)) : macros, columns: null, places: null };
}
