// The app shell: navigation, the connection banner, the page host, toasts and the Settings sheet.
// It routes by hash, lazily loads each page module through pages/index.js and mounts it with a ctx.
// Pages never touch the shell: they receive `ctx` (see pages/index.js for the contract).
import { el } from './dom.js';
import { parseRoute, routeHash } from './router.js';
import { navMode, renderNav } from './nav.js';
import { statusFor, bannerFor, pagesFromLayout } from './status.js';
import { createToaster } from './toast.js';
import { openSheet } from './sheet.js';
import { buildSettings } from './settings.js';
import { buildPairing } from './pairing.js';
import { bindFullscreenButton, fullscreenCapability } from './fullscreen.js';
import { card, button, iconButton, toggle, stateView } from './components.js';
import { equalHeightRows } from './grid.js';
import { attachPullToRefresh } from './pull.js';
import { press } from './press.js';
import { iconElement } from './icons-dom.js';
import { copy, t } from './copy.js';
import { pageTitle, loadPage } from '../pages/index.js';

export function mountShell({ root, store, win = globalThis.window, doc = globalThis.document }) {
  const heading = el('h1', { className: 'visually-hidden', attrs: { id: 'page-heading', tabindex: '-1' } });
  const pageHost = el('div', { className: 'page-host', attrs: { id: 'page-host' } });
  const bannerText = el('span', { className: 'banner-text' });
  const banner = el('button', { className: 'banner', attrs: { type: 'button', hidden: true } },
    el('span', { className: 'status-dot status-dot--warn', attrs: { 'aria-hidden': 'true' } }), bannerText);
  const bannerDot = banner.querySelector('.status-dot');
  banner.addEventListener('click', () => { win.location.hash = routeHash('settings'); });
  const main = el('main', { className: 'content', attrs: { id: 'content' } }, heading, pageHost, banner);
  const nav = el('nav', { className: 'nav', attrs: { 'aria-label': copy.app.name } });
  const toastRegion = el('div', { className: 'toasts', attrs: { 'aria-live': 'polite' } });
  const app = el('div', { className: 'app', attrs: { 'data-nav': 'bottom' } }, nav, main, toastRegion);
  root.replaceChildren(app);

  const toaster = createToaster(toastRegion);
  const fsNode = el('button', { className: 'icon-btn fs-btn', attrs: { type: 'button', id: 'fullscreen-toggle', hidden: true } },
    iconElement('enter_full'), iconElement('exit_full'));
  press(fsNode);
  const fullscreen = bindFullscreenButton(fsNode, doc);
  const fsSupported = fullscreenCapability(doc).supported;

  const ui = {
    el, card, button, iconButton, toggle, stateView, equalHeightRows, attachPullToRefresh, press,
    icon: iconElement,
    toast: (message, kind) => toaster.show(message, kind),
    openSheet,
  };

  let activePage = null;
  let mounted = null;
  let pageToken = 0;
  let pairingView = null;
  let settingsSheet = null;
  let lastRouteKey = null;
  let lastNavKey = '';

  function setNavMode() {
    app.dataset.nav = navMode({ width: win.innerWidth, height: win.innerHeight });
  }

  function ctxFor(id) {
    return { store, ui, copy, t, pageId: id, title: pageTitle(id), navigate: (page) => { win.location.hash = routeHash(page); } };
  }

  function unmountPage() {
    if (mounted) mounted.handle?.unmount?.();
    mounted = null;
    pageHost.replaceChildren();
  }

  async function showPage(id) {
    if (activePage !== id) {
      activePage = id;
      renderChrome(store.getState());
    }
    if (mounted && mounted.id === id) return;
    const token = ++pageToken;
    unmountPage();
    heading.textContent = pageTitle(id);
    const container = el('div', { className: 'page', attrs: { 'data-page': id } });
    pageHost.replaceChildren(container);
    let module;
    try {
      module = await loadPage(id);
    } catch {
      if (token === pageToken) container.append(stateView({ title: copy.state.errorTitle, body: copy.state.errorBody }));
      return;
    }
    if (token !== pageToken) return;
    const handle = module.mount(container, ctxFor(id));
    mounted = { id, handle, container };
  }

  function enterPairing() {
    if (pairingView) return;
    unmountPage();
    pairingView = buildPairing({ store });
    pageHost.replaceChildren(pairingView.node);
    heading.textContent = copy.pair.title;
  }

  function leavePairing() {
    if (!pairingView) return;
    pairingView.destroy();
    pairingView = null;
    pageHost.replaceChildren();
  }

  function openSettings() {
    if (settingsSheet) return;
    const built = buildSettings({
      store,
      fullscreen: {
        supported: fsSupported,
        active: Boolean(doc.fullscreenElement || doc.webkitFullscreenElement),
        toggle: () => fsNode.click(),
      },
      onForgotten: () => closeSettings(),
    });
    built.update(store.getState());
    built.loadVersion();
    const unsubscribe = store.subscribe(() => built.update(store.getState()));
    settingsSheet = openSheet({
      title: copy.settings.title,
      content: built.node,
      closeLabel: copy.settings.close,
      onClose: () => {
        unsubscribe();
        settingsSheet = null;
        if (win.location.hash === routeHash('settings')) win.location.hash = routeHash(activePage ?? pagesFromLayout(store.getState().layout)[0] ?? 'usage');
      },
    });
  }

  function closeSettings() {
    settingsSheet?.close();
  }

  function route() {
    const state = store.getState();
    if (!state.deviceId) {
      closeSettings();
      enterPairing();
      return;
    }
    leavePairing();
    const ids = pagesFromLayout(state.layout);
    const routed = parseRoute(win.location.hash, ids);
    if (routed.kind === 'pair') return;
    if (routed.kind === 'settings') {
      openSettings();
      const back = activePage ?? ids[0];
      if (back) showPage(back);
      return;
    }
    closeSettings();
    if (routed.kind === 'none') {
      unmountPage();
      pageHost.replaceChildren(stateView({ title: copy.state.emptyTitle, body: copy.page.notReady }));
      return;
    }
    showPage(routed.page);
    if (win.location.hash !== routeHash(routed.page)) win.history.replaceState(null, '', routeHash(routed.page));
  }

  // The nav is rebuilt only when what it shows changes. Rebuilding on every store update would
  // drop keyboard focus and re-create nodes for every usage tick.
  function renderChrome(state) {
    const paired = Boolean(state.deviceId);
    app.classList.toggle('is-pairing', !paired);
    const ids = paired ? pagesFromLayout(state.layout) : [];
    const status = paired ? statusFor(state) : null;
    const navKey = [paired, ids.join(','), status?.level ?? '', activePage, Boolean(settingsSheet), fsSupported].join('|');
    if (navKey !== lastNavKey) {
      lastNavKey = navKey;
      const pages = ids.map((id) => ({ id, title: pageTitle(id) }));
      renderNav(nav, { pages, activePage, status, settingsOpen: Boolean(settingsSheet), fullscreenNode: fsSupported ? fsNode : null });
    }
    const message = bannerFor(state);
    banner.hidden = !message;
    bannerText.textContent = message ?? '';
    bannerDot.className = `status-dot ${state.connection === 'offline' ? 'status-dot--off' : 'status-dot--warn'}`;
    return { paired, ids };
  }

  function onStoreChange() {
    const chrome = renderChrome(store.getState());
    const key = `${chrome.paired}|${chrome.ids.join(',')}`;
    if (key !== lastRouteKey) {
      lastRouteKey = key;
      route();
    }
  }

  setNavMode();
  win.addEventListener('resize', setNavMode);
  win.addEventListener('hashchange', route);
  store.subscribe(onStoreChange);
  onStoreChange();
  fullscreen.refresh();
  return {
    destroy() {
      unmountPage();
      leavePairing();
      closeSettings();
    },
  };
}
