// DOM helpers shared by the Usage and System pages. A page builds its structure once, then
// `applyLive` writes the changing values into the nodes that carry a slot name. Slots are the
// keys of a model's `values` map. A node can carry any of these attributes:
//   data-live="key"          text
//   data-live-hidden="key"   hidden (true hides)
//   data-live-level="key"    data-level, read by the stylesheet for colour bands
//   data-live-tone="key"     data-tone, the status dot colour
//   data-live-fill="key"     --fill custom property, a number from 0 to 1 (meters)
//   data-live-label="key"    aria-label and title
//   data-live-disabled="key" disabled (true disables)

export function applyLive(root, values) {
  eachSlot(root, 'live', (node, key) => { node.textContent = String(values[key]); }, values);
  eachSlot(root, 'live-hidden', (node, key) => { node.hidden = Boolean(values[key]); }, values);
  eachSlot(root, 'live-level', (node, key) => { node.dataset.level = String(values[key]); }, values);
  eachSlot(root, 'live-tone', (node, key) => { node.dataset.tone = String(values[key]); }, values);
  eachSlot(root, 'live-fill', (node, key) => { node.style.setProperty('--fill', String(values[key])); }, values);
  eachSlot(root, 'live-label', (node, key) => {
    node.setAttribute('aria-label', String(values[key]));
    node.setAttribute('title', String(values[key]));
  }, values);
  eachSlot(root, 'live-disabled', (node, key) => { node.disabled = Boolean(values[key]); }, values);
}

// Calls write for every node that carries the attribute and whose slot the model supplied.
// A slot the model left out is skipped, so a stale node keeps its last text rather than "undefined".
function eachSlot(root, attribute, write, values) {
  const attr = `data-${attribute}`;
  for (const node of root.querySelectorAll(`[${attr}]`)) {
    const key = node.getAttribute(attr);
    if (key !== null && values && key in values) write(node, key);
  }
}

// Loads a page stylesheet once. The shell's index.html owns the global sheets; each page adds its own.
export function ensureStylesheet(href, doc = globalThis.document) {
  const existing = Array.from(doc.querySelectorAll('link[rel="stylesheet"]')).find((link) => link.getAttribute('href') === href);
  if (existing) return existing;
  const link = doc.createElement('link');
  link.rel = 'stylesheet';
  link.href = href;
  doc.head.append(link);
  return link;
}

// Keeps keyboard focus on the same control (marked data-focus) across a rebuild of the page.
export function focusedSlot(root, doc = globalThis.document) {
  const active = doc.activeElement;
  return active && root.contains(active) ? active.getAttribute('data-focus') : null;
}

export function restoreSlotFocus(root, slot) {
  if (!slot) return;
  for (const node of root.querySelectorAll('[data-focus]')) {
    if (node.getAttribute('data-focus') === slot) {
      node.focus({ preventScroll: true });
      return;
    }
  }
}
