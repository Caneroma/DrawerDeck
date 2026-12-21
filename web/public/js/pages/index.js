/**
 * Page registry for the web client.
 *
 * CONTRACT (stable: later tasks replace the stub pages without touching the shell)
 *
 *   Each page module exports
 *     mount(container, ctx) -> { unmount() }
 *   `container` is an empty element the shell owns. The page renders into it and must
 *   remove its listeners and store subscriptions in unmount().
 *
 *   ctx = {
 *     store,        the core store: getState(), subscribe(fn) -> unsubscribe, and actions
 *                   (watch, unwatch, refreshUsage, runMacro, mediaControl, setVolume,
 *                   setMute, getMediaArtwork, sendInput, getMacroIcon, ...)
 *     ui,           DOM helpers: el, card, button, iconButton, toggle, stateView,
 *                   equalHeightRows, attachPullToRefresh, press, icon, toast(message, kind),
 *                   openSheet({ title, content, onClose, closeLabel })
 *     copy,         the copy object from ui/copy.js (every sentence the client shows)
 *     t,            t('dotted.key', { name: value }) for strings
 *     pageId,       'usage' | 'system' | 'macros' | 'media' | 'keyboard' | 'touchpad'
 *     title,        the page title, also used by the visually hidden page heading
 *     navigate(id)  moves to another page by hash
 *     headerActions the group header's right aligned actions slot (an element, or null). A page
 *                   that needs a tab row or dropdown mounts it here instead of in its body, and
 *                   clears it in unmount(). The shell also clears it when the page is left.
 *   }
 *
 *   The shell only mounts pages the PC layout enables, in the PC's order.
 *   Pages load lazily: loadPage(id) imports ./<id>.js the first time it is shown.
 */

export const PAGES = Object.freeze([
  Object.freeze({ id: 'usage', title: 'Usage', load: () => import('./usage.js') }),
  Object.freeze({ id: 'system', title: 'System', load: () => import('./system.js') }),
  Object.freeze({ id: 'macros', title: 'Macros', load: () => import('./macros.js') }),
  Object.freeze({ id: 'media', title: 'Media', load: () => import('./media.js') }),
  Object.freeze({ id: 'keyboard', title: 'Keyboard', load: () => import('./keyboard.js') }),
  Object.freeze({ id: 'touchpad', title: 'Touchpad', load: () => import('./touchpad.js') }),
]);

export function pageTitle(id) {
  return PAGES.find((page) => page.id === id)?.title ?? id;
}

export async function loadPage(id) {
  const page = PAGES.find((entry) => entry.id === id);
  if (!page) throw new Error(`unknown page: ${id}`);
  return page.load();
}
