// The System page: CPU with a 60 sample sparkline, GPU, Memory, Disk space (one summary with a
// Volumes drop-down), Network, and an Other sensors card for the rest. Cards in one row share a
// height. The page watches the system stream only while it is mounted.
import { el } from '../ui/dom.js';
import { equalHeightRows } from '../ui/grid.js';
import { buildSystemModel, primarySpans } from './system-model.js';
import { fillRows, usageColumns } from './usage-layout.js';
import { applyLive, ensureStylesheet, focusedSlot, restoreSlotFocus } from './usage-dom.js';
import { pushSample, drawSparkline } from './system-chart.js';
import { sectionCardNode, otherCardNode } from './system-cards.js';
import { systemText } from './system-text.js';
import { powerCardNode } from './system-power.js';

const STYLESHEET = 'css/pages/system.css';
// Meters, status dots and the expandable pattern live in usage.css; the System page shares them.
const SHARED_STYLESHEET = 'css/pages/usage.css';
const TICK_MS = 1000;

export function mount(container, ctx) {
  const { store, ui } = ctx;
  ensureStylesheet(STYLESHEET);
  ensureStylesheet(SHARED_STYLESHEET);
  store.watch('system');

  const root = el('div', { className: 'sys-page' });
  const content = el('div', { className: 'sys-content' });
  const power = powerCardNode(ui, store);
  root.append(content, power.node);
  container.append(root);

  let structure = null;
  let sectionItems = [];
  let otherNode = null;
  let rowsHost = null;
  let columns = 0;
  let canvas = null;
  let history = [];
  let lastTimestamp = null;
  let sectionsModel = null;
  const expanded = { disk: { open: false }, other: { open: false } };
  // The disclosure state lives here, not in the DOM, so a rebuild keeps each card's open or closed state.

  function currentView() {
    const state = store.getState();
    if (!state.system) {
      return { kind: state.watchErrors?.system ? 'error' : 'waiting', ready: state.connection === 'ready', state };
    }
    return { kind: 'ready', state, model: buildSystemModel(state.system) };
  }

  function layout() {
    if (!rowsHost) return;
    const width = Math.max(1, columns);
    for (const item of sectionItems) item.element.style.gridColumn = '';
    const spans = primarySpans(sectionsModel.sections.map((section) => section.section), width);
    const primary = sectionItems.map((item, i) => ({ ...item, span: spans[i] }));
    const other = otherNode ? [{ element: otherNode, span: width }] : [];
    rowsHost.replaceChildren(...equalHeightRows(fillRows([...primary, ...other], width), width));
  }

  function syncColumns() {
    const next = usageColumns(root.clientWidth, { landscape: globalThis.innerWidth > globalThis.innerHeight });
    if (next !== columns) {
      columns = next;
      layout();
    }
    drawChart();
  }

  function build(view) {
    const focus = focusedSlot(root);
    content.replaceChildren();
    canvas = null;
    sectionItems = [];
    otherNode = null;
    rowsHost = null;
    if (view.kind !== 'ready') {
      content.append(stateFor(ui, view));
      sectionsModel = null;
      return;
    }
    const model = view.model;
    sectionsModel = model;
    const hasTemp = model.hasTemperatureSensors;
    sectionItems = model.sections.map((section) => ({
      element: sectionCardNode(ui, section, expanded.disk, hasTemp),
      span: 1,
    }));
    if (model.sections.some((section) => section.id === 'cpu')) {
      canvas = sectionItems.find((item) => item.element.getAttribute('data-section') === 'cpu')?.element.querySelector('canvas') ?? null;
    }
    otherNode = model.other.length > 0 ? otherCardNode(ui, model.other, expanded.other) : null;
    rowsHost = el('div', { className: 'sys-grid' });
    content.append(rowsHost);
    layout();
    restoreSlotFocus(root, focus);
    drawChart();
  }

  function stateFor(ui, view) {
    if (view.kind === 'error') return ui.stateView({ title: systemText.errorTitle, body: systemText.errorBody });
    return ui.stateView({ title: systemText.waitingTitle, body: view.ready ? systemText.waitingBody : systemText.waitingConnection });
  }

  function drawChart() {
    if (!canvas || !canvas.isConnected) return;
    const style = globalThis.getComputedStyle?.(canvas);
    drawSparkline(canvas, history, {
      ink: style?.getPropertyValue('--text').trim() || undefined,
      baseline: style?.getPropertyValue('--hairline-strong').trim() || undefined,
    });
  }

  function render() {
    const view = currentView();
    const snapshot = view.state.system;
    if (snapshot && snapshot.timestampMs !== lastTimestamp) {
      lastTimestamp = snapshot.timestampMs;
      history = pushSample(history, snapshot.cpuUsagePercent);
      drawChart();
    }
    const next = view.kind === 'ready' ? view.model.structure : JSON.stringify({ kind: view.kind, ready: view.ready });
    if (next !== structure) {
      structure = next;
      build(view);
    }
    if (view.kind === 'ready') applyLive(root, view.model.values);
    power.update(view.state);
    syncColumns();
  }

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
      store.unwatch('system');
    },
  };
}
