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

const DOT = { live: 'status-dot--live', warn: 'status-dot--warn', off: 'status-dot--off' };

// pages: [{ id, title }] in the PC's order. Rebuilds the children of `nav`.
// status: { level, label } once paired, or null before pairing (no dot is shown then).
export function renderNav(nav, { pages, activePage, status, settingsOpen = false, fullscreenNode = null }) {
  const scroller = el('div', { className: 'nav-pages' }, pages.map((page) => pageLink(page, page.id === activePage)));
  const settings = el('a', {
    className: `nav-item nav-settings${settingsOpen ? ' is-current' : ''}`,
    attrs: { href: routeHash('settings'), 'aria-label': status ? t('nav.settingsWithStatus', { status: status.label }) : t('nav.settings'), 'aria-current': settingsOpen ? 'page' : null },
  },
  el('span', { className: 'nav-icon' }, iconElement('settings'), status ? el('span', { className: `status-dot ${DOT[status.level] ?? DOT.off}`, attrs: { 'aria-hidden': 'true' } }) : null),
  el('span', { className: 'nav-label', text: t('nav.settings') }));
  const pinned = el('div', { className: 'nav-pinned' }, fullscreenNode, settings);
  const brand = el('img', { className: 'nav-brand', attrs: { src: 'icons/open-deck-64.png', alt: '', width: 40, height: 40 } });
  nav.replaceChildren(brand, scroller, pinned);
  return nav;
}

function pageLink(page, active) {
  return el('a', {
    className: 'nav-item',
    attrs: { href: routeHash(page.id), 'aria-label': page.title, 'aria-current': active ? 'page' : null },
  },
  el('span', { className: 'nav-icon' }, iconElement(page.id)),
  el('span', { className: 'nav-label', text: page.title }));
}
