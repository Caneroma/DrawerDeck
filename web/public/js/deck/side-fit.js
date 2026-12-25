// The tablet column's AI limits box is shown whole or not at all. Pure: the column measures its parts and asks this.
// Tested in web/test/deck/side-fit.test.js.

/**
 * Whether the limits box fits in `room` px: its vertical padding (`pad`, both sides together), its heading (`head`), and
 * its first two lines with the gap before each (`gap`). A box with fewer lines needs only those. `rows` are the heights of
 * its lines in order.
 */
export function limitsFit({ room, pad, head, rows, gap }) {
  const shown = rows.slice(0, 2);
  const need = pad + head + shown.reduce((sum, row) => sum + gap + row, 0);
  return need <= room;
}
