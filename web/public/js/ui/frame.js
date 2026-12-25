// The tabs of the DrawerDeck frame and which page each one shows. Pure: tested in test/ui/frame.test.js.
// The Deck is always there; the other tabs show the old pages the PC allows, and a tab with none is hidden.

export const TABS = Object.freeze([
  Object.freeze({ id: 'deck', label: 'Deck', icon: 'squares-four', hash: '#/', pages: Object.freeze([]) }),
  Object.freeze({ id: 'music', label: 'Music', icon: 'music-notes', hash: '#/music', pages: Object.freeze(['media']) }),
  Object.freeze({ id: 'touch', label: 'Touchpad', icon: 'cursor-click', hash: '#/touch', pages: Object.freeze(['touchpad', 'keyboard']) }),
  Object.freeze({ id: 'pc', label: 'PC', icon: 'desktop-tower', hash: '#/pc', pages: Object.freeze(['system', 'usage']) }),
]);

const byId = (id) => TABS.find((tab) => tab.id === id);

/** The tab a hash opens. Unknown hashes, settings and an empty hash open the Deck. */
export function tabFromHash(hash) {
  return TABS.find((tab) => tab.hash === hash)?.id ?? 'deck';
}

export function hashFor(tabId) {
  return byId(tabId).hash;
}

/** The pages of a tab that the PC allows, in the tab's order. */
export function pagesOfTab(tabId, allowed) {
  return byId(tabId).pages.filter((id) => allowed.includes(id));
}

export function tabShown(tabId, allowed) {
  return tabId === 'deck' || pagesOfTab(tabId, allowed).length > 0;
}

/** Two pages on one tab: the choice above the page shows. */
export function showsChoice(tabId, allowed) {
  return pagesOfTab(tabId, allowed).length > 1;
}

/** The page a tab shows for a choice (0 is the first page); null for the Deck or a tab with no page. */
export function pageFor(tabId, allowed, choice = 0) {
  const ids = pagesOfTab(tabId, allowed);
  if (ids.length === 0) return null;
  return ids[Math.min(Math.max(choice, 0), ids.length - 1)];
}
