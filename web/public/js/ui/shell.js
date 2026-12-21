// The app shell: the connection banner, the content host, toasts, the pairing landing and the
// Settings sheet. It routes by hash: Home at #/, pages full screen at #/<page>, Settings at
// #/settings. Pages never touch the shell: they receive `ctx` (see pages/index.js).
import { el } from './dom.js';
import { parseRoute, routeHash } from './router.js';
import { bannerFor, pagesFromLayout } from './status.js';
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
import { homeGroups, groupHeader } from '../core/home-model.js';
import { mountHome, buildGroupHeader } from './home.js';

export function mountShell({ root, store, win = globalThis.window, doc = globalThis.document }) {
  const heading = el('h1', { className: 'visually-hidden', attrs: { id: 'page-heading', tabindex: '-1' } });
  const pageHost = el('div', { className: 'page-host', attrs: { id: 'page-host' } });
  const bannerText = el('span', { className: 'banner-text' });
  const bannerDot = el('span', { className: 'status-dot status-dot--warn', attrs: { 'aria-hidden': 'true' } });
  const banner = el('button', { className: 'banner', attrs: { type: 'button', hidden: true } }, bannerDot, bannerText);
  banner.addEventListener('click', () => { win.location.hash = routeHash('settings'); });
  const main = el('main', { className: 'content', attrs: { id: 'content' } }, heading, pageHost, banner);
  const toastRegion = el('div', { className: 'toasts', attrs: { 'aria-live': 'polite' } });
  const app = el('div', { className: 'app' }, main, toastRegion);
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

  const navigate = (name) => { win.location.hash = routeHash(name); };
  let home = null;
  let mounted = null;
  let pageToken = 0;
  let pairingView = null;
  let settingsSheet = null;
  let lastRouteKey = null;

  function ctxFor(id, headerActions) {
    return { store, ui, copy, t, pageId: id, title: pageTitle(id), navigate, headerActions };
  }

  function unmountPage() {
    pageToken += 1;
    if (mounted) mounted.handle?.unmount?.();
    mounted?.headerActions?.replaceChildren();
    mounted = null;
    pageHost.replaceChildren();
  }

  function unmountHome() {
    if (!home) return;
    home.unmount?.();
    home = null;
  }

  function showHome() {
    if (home) return;
    unmountPage();
    heading.textContent = copy.home.title;
    home = mountHome(pageHost, {
      store,
      ui,
      copy,
      t,
      fullscreenNode: fsSupported ? fsNode : null,
      navigate,
    });
  }

  function groupKeyFor(layout) {
    return homeGroups(layout).map((group) => `${group.id}:${group.pages.join(',')}`).join('|');
  }

  async function showPage(id) {
    const state = store.getState();
    const groups = homeGroups(state.layout);
    const groupKey = groupKeyFor(state.layout);
    if (mounted && mounted.id === id && mounted.groupKey === groupKey) return;
    unmountHome();
    unmountPage();
    const token = pageToken;
    heading.textContent = groupHeader(groups, id)?.title ?? pageTitle(id);
    const header = buildGroupHeader({ groups, pageId: id });
    const headerActions = header?.querySelector('.group-actions') ?? null;
    const container = el('div', { className: 'page', attrs: { 'data-page': id } });
    pageHost.replaceChildren(...(header ? [header, container] : [container]));
    let module;
    try {
      module = await loadPage(id);
    } catch {
      if (token === pageToken) container.append(stateView({ title: copy.state.errorTitle, body: copy.state.errorBody }));
      return;
    }
    if (token !== pageToken) return;
    const handle = module.mount(container, ctxFor(id, headerActions));
    mounted = { id, handle, container, groupKey, headerActions };
  }

  function enterPairing() {
    if (pairingView) return;
    unmountHome();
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
        if (win.location.hash === routeHash('settings')) win.location.hash = routeHash('');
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
      showHome();
      return;
    }
    closeSettings();
    if (routed.kind === 'home') {
      showHome();
      if (win.location.hash !== routeHash('')) win.history.replaceState(null, '', routeHash(''));
      return;
    }
    showPage(routed.page);
    if (win.location.hash !== routeHash(routed.page)) win.history.replaceState(null, '', routeHash(routed.page));
  }

  // The pairing class and the connection banner follow the store. The home and page views
  // subscribe on their own, so chrome is not rebuilt for every usage tick.
  function renderChrome(state) {
    const paired = Boolean(state.deviceId);
    app.classList.toggle('is-pairing', !paired);
    const ids = paired ? pagesFromLayout(state.layout) : [];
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

  win.addEventListener('hashchange', route);
  store.subscribe(onStoreChange);
  onStoreChange();
  fullscreen.refresh();
  return {
    destroy() {
      win.removeEventListener?.('hashchange', route);
      unmountHome();
      unmountPage();
      leavePairing();
      closeSettings();
    },
  };
}
