// The Macros page controller. It watches the macro stream while the page is open, runs macros through
// the store, asks before a macro marked confirm, and keeps the run notice and result toast in step with
// the PC. Pure rules are in macros-*.js; the grid is in macros-view.js. Mount contract: see pages/index.js.
import { macrosPageState } from './macros-sections.js';
import { observeRuns, trackRun, outcomeOf, NOTICE_MS, FEEDBACK_MS } from './macros-runs.js';
import { macroRunToast, confirmBody, MACROS_COPY } from './macros-copy.js';
import { macroIconHasImage, loadMacroIcon } from './macros-icon.js';
import { createMacroView } from './macros-view.js';

const DUPLICATE_TAP_MS = 600;

export function mount(container, ctx) {
  const { store, ui } = ctx;
  ensureStylesheet(container.ownerDocument ?? document);
  store.watch('macros');

  const view = createMacroView({ onPress: (id) => press(id) });
  const slot = document.createElement('div');
  slot.className = 'macro-state-slot';
  const root = document.createElement('div');
  root.className = 'macros-page';
  root.append(slot, view.node);
  container.replaceChildren(root);

  let seen = null;
  let tracked = null;
  let wake = null;
  let connection = null;
  let catalog = null;
  const lastTap = new Map();
  // Object URLs for site icons, by macro id, and the icon hash each one was asked for.
  const iconUrls = new Map();
  const iconHashes = new Map();
  let mounted = true;

  function press(id) {
    const state = store.getState();
    const macro = state.macros?.macros.find((item) => item.id === id);
    if (!macro || state.connection !== 'ready') return;
    const now = Date.now();
    if (lastTap.has(id) && now - lastTap.get(id) < DUPLICATE_TAP_MS) return;
    lastTap.set(id, now);
    if (macro.confirm) {
      openConfirm(macro);
    } else {
      run(macro, false);
    }
  }

  function openConfirm(macro) {
    const label = macro.label || macro.id;
    const body = document.createElement('div');
    body.className = 'macro-confirm';
    const text = document.createElement('p');
    text.className = 'macro-confirm-text';
    text.textContent = confirmBody(macro.description);
    const actions = document.createElement('div');
    actions.className = 'macro-confirm-actions';
    const cancel = ui.button({ label: MACROS_COPY.confirmCancel, tone: 'quiet', onClick: () => sheet.close() });
    const go = ui.button({
      label: MACROS_COPY.confirmRun,
      tone: 'accent',
      onClick: () => {
        sheet.close();
        run(macro, true);
      },
    });
    actions.append(cancel, go);
    body.append(text, actions);
    const sheet = ui.openSheet({ title: MACROS_COPY.confirmTitle.replace('{label}', label), content: body, closeLabel: MACROS_COPY.confirmCancel });
  }

  async function run(macro, confirmed) {
    const triggeredAtMs = Date.now();
    const result = await store.runMacro(macro.id, confirmed);
    if (!result.ok) {
      ui.toast(result.message || MACROS_COPY.startFailed, 'error');
      return;
    }
    tracked = { runId: result.runId ?? '', macroId: macro.id, label: macro.label || macro.id, triggeredAtMs };
    render(true);
  }

  function render(force = false) {
    const state = store.getState();
    if (!force && state.macros === catalog && state.connection === connection) return;
    connection = state.connection;
    catalog = state.macros;
    const now = Date.now();
    const pageState = macrosPageState(catalog);
    if (pageState !== 'grid') {
      showState(pageState);
      return;
    }
    slot.replaceChildren();
    slot.hidden = true;
    view.node.hidden = false;
    const runs = catalog.runs ?? [];
    seen = observeRuns(seen ?? {}, runs, now, seen === null);
    let notice = null;
    if (tracked) {
      const result = trackRun(tracked, runs, now);
      if (result.status === 'finished') {
        const toast = macroRunToast(tracked.label, outcomeOf(result.run));
        ui.toast(toast.message, toast.kind);
        tracked = null;
      } else if (result.status === 'expired') {
        tracked = null;
      } else {
        notice = tracked.label;
      }
    }
    syncIcons(catalog.macros);
    view.update({
      macros: catalog.macros,
      runs,
      seen,
      now,
      ready: connection === 'ready',
      iconUrls,
      notice,
      // The width the grid can use, and the window height for orientation and tablet size. The page's
      // own height is only its content height, so it cannot tell landscape from portrait.
      measureWidth: container.clientWidth,
      measureHeight: globalThis.innerHeight,
    });
    scheduleWake(notice !== null, view.hasFeedbackOpen(runs, seen, now));
  }

  function scheduleWake(noticeOpen, feedbackOpen) {
    if (wake !== null) clearTimeout(wake);
    wake = null;
    if (noticeOpen || feedbackOpen) {
      wake = setTimeout(() => render(true), Math.max(NOTICE_MS, FEEDBACK_MS) + 50);
    }
  }

  function showState(pageState) {
    view.node.hidden = true;
    const copy = pageState === 'loading' ? MACROS_COPY.loading : MACROS_COPY.empty;
    slot.hidden = false;
    slot.replaceChildren(ui.stateView({ title: copy.title, body: copy.body }));
  }

  // Asks for each icon once per hash. A key whose icon went away drops its image.
  function syncIcons(macros) {
    const ids = new Set(macros.map((macro) => macro.id));
    for (const macro of macros) {
      if (!macroIconHasImage(macro)) {
        dropIcon(macro.id);
      } else if (iconHashes.get(macro.id) !== macro.iconHash) {
        requestIcon(macro);
      }
    }
    for (const id of [...iconHashes.keys()]) {
      if (!ids.has(id)) dropIcon(id);
    }
  }

  function requestIcon(macro) {
    iconHashes.set(macro.id, macro.iconHash);
    loadMacroIcon(store, macro).then((icon) => {
      // A late answer is dropped when the page has gone or the icon has changed since the request.
      if (!mounted || iconHashes.get(macro.id) !== macro.iconHash) return;
      if (!icon || typeof URL.createObjectURL !== 'function') return;
      dropIcon(macro.id, false);
      iconUrls.set(macro.id, URL.createObjectURL(new Blob([icon.data], { type: icon.mime })));
      render(true);
    });
  }

  function dropIcon(id, forget = true) {
    const url = iconUrls.get(id);
    if (url) URL.revokeObjectURL?.(url);
    iconUrls.delete(id);
    if (forget) iconHashes.delete(id);
  }

  const unsubscribe = store.subscribe(() => render());
  // The grid depends on the size it is given, so it is measured again whenever the page changes size.
  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(() => render(true)) : null;
  resize?.observe(container);
  render(true);

  return {
    unmount() {
      unsubscribe();
      resize?.disconnect();
      if (wake !== null) clearTimeout(wake);
      view.destroy();
      mounted = false;
      for (const id of [...iconUrls.keys()]) dropIcon(id);
      iconHashes.clear();
      store.unwatch('macros');
      container.replaceChildren();
    },
  };
}

function ensureStylesheet(doc) {
  if (doc.querySelector('link[data-page-css="macros"]')) return;
  const link = doc.createElement('link');
  link.rel = 'stylesheet';
  link.href = new URL('../../css/pages/macros.css', import.meta.url).href;
  link.dataset.pageCss = 'macros';
  doc.head.appendChild(link);
}
