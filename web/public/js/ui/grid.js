// Equal-height card rows. Each row is its own grid, so the cards in one row always share a
// height, and a row's height is only as tall as its tallest card. Pure planning is separate
// from the DOM helper so the layout rule can be tested without a browser.

export function planCardRows(cards, columns) {
  const width = Math.max(1, Math.floor(columns) || 1);
  const rows = [];
  let current = [];
  let used = 0;
  for (const card of cards) {
    const span = Math.min(width, Math.max(1, card.span ?? 1));
    if (used + span > width && current.length > 0) {
      rows.push(current);
      current = [];
      used = 0;
    }
    current.push(card);
    used += span;
  }
  if (current.length > 0) rows.push(current);
  return rows;
}

export function rowGridStyle(columns) {
  const width = Math.max(1, Math.floor(columns) || 1);
  return {
    gridTemplateColumns: `repeat(${width}, minmax(0, 1fr))`,
    gridAutoRows: '1fr',
    alignItems: 'stretch',
  };
}

// Builds the row elements for `items` (each `{ element, span? }`) in `columns` columns.
// The caller appends the returned rows; CSS in components.css supplies the gap.
export function equalHeightRows(items, columns, doc = globalThis.document) {
  const style = rowGridStyle(columns);
  return planCardRows(items, columns).map((row) => {
    const el = doc.createElement('div');
    el.className = 'card-row';
    el.style.gridTemplateColumns = style.gridTemplateColumns;
    el.style.gridAutoRows = style.gridAutoRows;
    el.style.alignItems = style.alignItems;
    for (const item of row) {
      const span = Math.min(Math.max(1, item.span ?? 1), Math.max(1, Math.floor(columns) || 1));
      if (span > 1) item.element.style.gridColumn = `span ${span}`;
      el.appendChild(item.element);
    }
    return el;
  });
}
