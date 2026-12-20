// Pure layout rules for the card pages (Usage and System). The equal-height row helper in
// ui/grid.js does the DOM; these functions decide how many columns there are and how wide each
// card is, so that no row is left with an empty cell.
import { planCardRows } from '../ui/grid.js';

export const CARD_MIN_PX = 300;
export const CARD_GAP_PX = 12;
export const GUTTER_PX = 20;
const MAX_COLUMNS = 3;

// Columns that fit the content width. Each card is at least `minCardPx` wide and cards are
// separated by the row gap. Landscape keeps at least two columns so paired cards sit side by side.
export function usageColumns(contentWidthPx, { landscape = false, minCardPx = CARD_MIN_PX } = {}) {
  const width = Number(contentWidthPx) || 0;
  const fitted = Math.floor((width + CARD_GAP_PX) / (minCardPx + CARD_GAP_PX));
  const clamped = Math.min(MAX_COLUMNS, Math.max(1, fitted));
  return landscape ? Math.max(2, clamped) : clamped;
}

// The width of the content inside a page, given the page's full width and its side gutters.
export function contentWidth(pageWidthPx) {
  return Math.max(0, (Number(pageWidthPx) || 0) - 2 * GUTTER_PX);
}

// Gives the last card of an incomplete row the cells it has room for. A row of one card spans the
// full width, and a row of two in three columns gives its second card two cells. Cards keep their
// own span when they already fill the row. Returns new items; the input is not changed.
export function fillRows(items, columns) {
  const width = Math.max(1, Math.floor(columns) || 1);
  const sized = items.map((item) => ({ ...item, span: Math.min(width, Math.max(1, item.span ?? 1)) }));
  const rows = planCardRows(sized, width);
  const filled = [];
  for (const row of rows) {
    const used = row.reduce((sum, item) => sum + item.span, 0);
    const spare = width - used;
    row.forEach((item, index) => {
      const isLast = index === row.length - 1;
      filled.push(spare > 0 && isLast ? { ...item, span: item.span + spare } : item);
    });
  }
  return filled;
}
