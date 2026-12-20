// The page layout the PC chooses. The phone shows the pages in this order and skips disabled ones.

export const PAGE_IDS = Object.freeze(["usage", "system", "macros", "media", "keyboard", "touchpad"]);

export const DEFAULT_LAYOUT = Object.freeze(
  PAGE_IDS.map((id) => Object.freeze({ id, enabled: true })),
);

/** How long a ready connection may go without a HostConfig before the default layout is used. */
export const LAYOUT_FALLBACK_MS = 3000;

/**
 * Turns the pages of a HostConfig into `[{ id, enabled }]`. Unknown ids are dropped, repeated ids
 * keep their first place, and known pages the PC did not list are appended enabled (as the host
 * does). An empty list gives the default layout.
 */
export function layoutFromPages(pages) {
  const seen = new Set();
  const layout = [];
  for (const page of Array.isArray(pages) ? pages : []) {
    if (!PAGE_IDS.includes(page?.id) || seen.has(page.id)) continue;
    seen.add(page.id);
    layout.push({ id: page.id, enabled: page.enabled === true });
  }
  for (const id of PAGE_IDS) {
    if (!seen.has(id)) layout.push({ id, enabled: true });
  }
  return layout;
}

/** Pages to show in order, skipping disabled ones. */
export function enabledPages(layout) {
  return (layout ?? DEFAULT_LAYOUT).filter((page) => page.enabled).map((page) => page.id);
}
