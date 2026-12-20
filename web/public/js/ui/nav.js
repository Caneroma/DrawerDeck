// Navigation. The placement rule is pure (navMode, tested in test/ui/nav.test.js). The renderer
// builds the page links, the pinned Settings link with its connection dot, and the full screen
// button into the nav element. The shell chooses where the nav sits with the data-nav attribute.
import { el } from './dom.js';
import { iconElement } from './icons-dom.js';
import { routeHash } from './router.js';
import { t } from './copy.js';

export const RAIL_MIN_WIDTH_PX = 701;

export function navMode({ width, height }) {
  if (width >= RAIL_MIN_WIDTH_PX) return 'rail';
  if (width > height) return 'rail';
  return 'bottom';
}

// Which fades the rail shows: one above when the page list is scrolled down, one below while more
// pages are under the bottom edge. Sub-pixel rounding is ignored. Pure, so it is tested.
export function railScrollHints({ scrollTop, scrollHeight, clientHeight }) {
  const slack = 1;
  return {
    above: scrollTop > slack,
    below: scrollTop + clientHeight < scrollHeight - slack,
  };
}

// Short names for the default page titles, used only when the full title does not fit the
// slot under the selected tab. Same idea as TabLabelFit.kt on Android.
export const NAV_SHORT_TITLES = Object.freeze({ Keyboard: 'Keys', Touchpad: 'Touch' });

// Conservative advance per character, in em, for the nav label font.
const NAV_LABEL_CHAR_EM = 0.6;

// The scroll offset that brings an item into a scrolling row. Pure, so it is tested.
export function revealOffset({ itemLeft, itemWidth, viewWidth, scrollLeft }) {
  if (itemLeft < scrollLeft) return itemLeft;
  if (itemLeft + itemWidth > scrollLeft + viewWidth) return itemLeft + itemWidth - viewWidth;
  return scrollLeft;
}

// The label for the selected page in a slot [slotWidthPx] wide: the full title when it fits,
// else the short name when it fits, else the short name or the full title (never a cut word).
export function fitNavLabel(title, slotWidthPx, fontPx = 12) {
  const short = NAV_SHORT_TITLES[title];
  const fits = (text) => text.length * NAV_LABEL_CHAR_EM * fontPx <= slotWidthPx;
  if (fits(title)) return title;
  if (short && fits(short)) return short;
  return short ?? title;
}

const DOT = { live: 'status-dot--live', warn: 'status-dot--warn', off: 'status-dot--off' };

// pages: [{ id, title }] in the PC's order. Rebuilds the children of `nav`.
// status: { level, label } once paired, or null before pairing (no dot is shown then).
export function renderNav(nav, { pages, activePage, status, settingsOpen = false, fullscreenNode = null }) {
  const scroller = el('div', { className: 'nav-pages' }, pages.map((page) => pageLink(page, page.id === activePage)));
  watchRailHints(scroller);
  const settings = el('a', {
    className: `nav-item nav-settings${settingsOpen ? ' is-current' : ''}`,
    attrs: { href: routeHash('settings'), 'aria-label': status ? t('nav.settingsWithStatus', { status: status.label }) : t('nav.settings'), 'aria-current': settingsOpen ? 'page' : null },
  },
  el('span', { className: 'nav-icon' }, iconElement('settings'), status ? el('span', { className: `status-dot ${DOT[status.level] ?? DOT.off}`, attrs: { 'aria-hidden': 'true' } }) : null),
  el('span', { className: 'nav-label', text: t('nav.settings') }));
  const pinned = el('div', { className: 'nav-pinned' }, fullscreenNode, settings);
  const brand = el('img', { className: 'nav-brand', attrs: { src: 'icons/open-deck-64.png', alt: '', width: 40, height: 40 } });
  nav.replaceChildren(brand, scroller, pinned);
  fitActiveLabel(nav, scroller, pages, activePage);
  return nav;
}

// In the bottom bar only the selected page shows its label, in a slot about one tab wide. The
// label shortens there so it is not cut off, and the selected page is scrolled into view, since
// the row of pages scrolls when the phone is narrow.
function fitActiveLabel(nav, scroller, pages, activePage) {
  const page = pages.find((item) => item.id === activePage);
  const link = scroller.querySelector('[aria-current="page"]');
  const label = link?.querySelector('.nav-label');
  const bottom = nav.closest('[data-nav]')?.dataset.nav === 'bottom';
  if (!page || !label || !bottom || scroller.clientWidth === 0) return;
  label.textContent = fitNavLabel(page.title, scroller.clientWidth / pages.length);
  // Reveal only when the page changes, so a user's own scroll of the row is not undone by a re-render.
  if (revealedPage === activePage) return;
  revealedPage = activePage;
  const box = link.getBoundingClientRect();
  const itemLeft = box.left - scroller.getBoundingClientRect().left + scroller.scrollLeft;
  scroller.scrollLeft = revealOffset({
    itemLeft, itemWidth: box.width, viewWidth: scroller.clientWidth, scrollLeft: scroller.scrollLeft,
  });
}

let revealedPage = null;

// The rail's page list marks its fades with data-more-above and data-more-below (see base.css).
// The list is rebuilt on each render, so the newest list is the one the resize listener updates.
let railList = null;
let railListWatched = false;

function updateRailHints(list) {
  const hints = railScrollHints({ scrollTop: list.scrollTop, scrollHeight: list.scrollHeight, clientHeight: list.clientHeight });
  list.toggleAttribute('data-more-above', hints.above);
  list.toggleAttribute('data-more-below', hints.below);
}

function watchRailHints(list) {
  railList = list;
  list.addEventListener('scroll', () => updateRailHints(list), { passive: true });
  if (!railListWatched && typeof window !== 'undefined') {
    railListWatched = true;
    window.addEventListener('resize', () => { if (railList) updateRailHints(railList); });
  }
  // The list is laid out once it is in the page; check then, and again on the next frame.
  requestAnimationFrame(() => updateRailHints(list));
}

function pageLink(page, active) {
  return el('a', {
    className: 'nav-item',
    attrs: { href: routeHash(page.id), 'aria-label': page.title, 'aria-current': active ? 'page' : null },
  },
  el('span', { className: 'nav-icon' }, iconElement(page.id)),
  el('span', { className: 'nav-label', text: page.title }));
}
