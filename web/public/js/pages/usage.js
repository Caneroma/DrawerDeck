// The Usage page: one card per provider with its windows, then the Not available rows. Cards in
// one row share a height. The page watches the usage stream only while it is mounted, and a pull
// down (or a tap on a card's refresh icon) asks the PC for fresh readings.
import { el } from '../ui/dom.js';
import { equalHeightRows } from '../ui/grid.js';
import { buildUsageModel } from './usage-model.js';
import { fillRows, usageColumns } from './usage-layout.js';
import { applyLive, ensureStylesheet, focusedSlot, restoreSlotFocus } from './usage-dom.js';
import { compactRowNode, providerCardNode } from './usage-cards.js';
import { refreshTargets } from './usage-format.js';
import { usageText } from './usage-text.js';

const STYLESHEET = 'css/pages/usage.css';
const TICK_MS = 1000;

export function mount(container, ctx) {
  const { store, ui } = ctx;
  ensureStylesheet(STYLESHEET);
  store.watch('usage');

  const root = el('div', { className: 'usage-page' });
  container.append(root);

  let structure = null;
  let cardItems = [];
  let compactItems = [];
  let rowsHost = null;
  let compactHost = null;
  let columns = 0;

  async function refreshCard(id) {
    const result = await store.refreshUsage(id ? [id] : []);
    if (!result.ok && result.message) ui.toast(result.message, 'error');
  }

  async function refreshAll() {
    const ids = refreshTargets(store.getState().usage?.providers ?? []);
    if (ids.length === 0) return;
    const result = await store.refreshUsage(ids);
    if (!result.ok && result.message) ui.toast(result.message, 'error');
  }

  function currentModel() {
    const state = store.getState();
    return buildUsageModel({
      usage: state.usage,
      connection: state.connection,
      locks: state.usageRefreshLocks,
      nowMs: Date.now(),
      watchError: state.watchErrors?.usage ?? null,
    });
  }

  function layout() {
    if (!rowsHost) return;
    const width = Math.max(1, columns);
    for (const item of cardItems) item.element.style.gridColumn = '';
    const spanned = fillRows(cardItems, width);
    rowsHost.replaceChildren(...equalHeightRows(spanned, width));
    compactHost.replaceChildren(...equalHeightRows(compactItems.map((element) => ({ element })), 1));
  }

  function syncColumns() {
    const next = usageColumns(root.clientWidth, { landscape: globalThis.innerWidth > globalThis.innerHeight });
    if (next !== columns) {
      columns = next;
      layout();
    }
  }

  function build(model) {
    const focus = focusedSlot(root);
    structure = model.structure;
    root.replaceChildren();
    if (model.kind !== 'ready') {
      root.append(stateFor(ui, model.kind));
      cardItems = [];
      compactItems = [];
      rowsHost = null;
      return;
    }
    cardItems = model.cards.map((card) => ({ element: providerCardNode(ui, card, refreshCard), span: 1 }));
    compactItems = model.compact.map((item) => compactRowNode(ui, item, refreshCard));
    rowsHost = el('div', { className: 'usage-grid' });
    compactHost = el('div', { className: 'usage-compact-list' });
    root.append(rowsHost, compactHost);
    layout();
    restoreSlotFocus(root, focus);
  }

  function render() {
    const model = currentModel();
    if (model.structure !== structure) build(model);
    if (model.kind === 'ready') applyLive(root, model.values);
    syncColumns();
  }

  const pull = ui.attachPullToRefresh(container.closest('.content') ?? container, { onRefresh: refreshAll });
  const unsubscribe = store.subscribe(render);
  const timer = setInterval(render, TICK_MS);
  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(syncColumns) : null;
  resize?.observe(root);
  globalThis.addEventListener('resize', syncColumns);
  render();

  return {
    unmount() {
      clearInterval(timer);
      unsubscribe();
      resize?.disconnect();
      globalThis.removeEventListener('resize', syncColumns);
      pull.detach();
      store.unwatch('usage');
    },
  };
}

function stateFor(ui, kind) {
  if (kind === 'error') return ui.stateView({ title: usageText.errorTitle, body: usageText.errorBody });
  if (kind === 'noProviders') return ui.stateView({ title: usageText.noProvidersTitle, body: usageText.noProvidersBody });
  return ui.stateView({ title: usageText.emptyTitle, body: usageText.emptyBody });
}
