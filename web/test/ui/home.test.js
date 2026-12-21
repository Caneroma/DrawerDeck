import { test } from 'node:test';
import assert from 'node:assert/strict';
import { copy, t } from '../../public/js/ui/copy.js';
import { el } from '../../public/js/ui/dom.js';
import { button, stateView } from '../../public/js/ui/components.js';
import { press } from '../../public/js/ui/press.js';
import { homeGroups, groupHeader } from '../../public/js/core/home-model.js';
import { DEFAULT_LAYOUT } from '../../public/js/core/layout.js';
import { sampleMacros, sampleMedia, sampleState, sampleSystem } from '../../public/js/core/mock-data.js';
import { mountHome, buildGroupHeader } from '../../public/js/ui/home.js';
import { mountShell } from '../../public/js/ui/shell.js';
import { parseRoute } from '../../public/js/ui/router.js';

function classListOf(node) {
  return String(node.className || '').split(/\s+/).filter(Boolean);
}

function fakeNode(tag) {
  const listeners = new Map();
  const node = {
    tagName: String(tag).toUpperCase(),
    className: '',
    children: [],
    attributes: {},
    style: {
      properties: {},
      setProperty(name, value) { this.properties[name] = String(value); },
      removeProperty(name) { delete this.properties[name]; },
    },
    hidden: false,
    disabled: false,
    textContent: '',
    value: '',
    dataset: {},
    classList: {
      add(...names) {
        const set = new Set(classListOf(node));
        names.forEach((name) => set.add(name));
        node.className = [...set].join(' ');
      },
      remove(...names) {
        const set = new Set(classListOf(node));
        names.forEach((name) => set.delete(name));
        node.className = [...set].join(' ');
      },
      toggle(name, force) {
        const has = classListOf(node).includes(name);
        const next = force === undefined ? !has : Boolean(force);
        if (next) this.add(name);
        else this.remove(name);
        return next;
      },
      contains(name) { return classListOf(node).includes(name); },
    },
    setAttribute(name, value) {
      node.attributes[name] = String(value);
      if (name === 'hidden') node.hidden = true;
      if (name.startsWith('data-')) node.dataset[name.slice(5)] = String(value);
    },
    getAttribute(name) {
      return Object.prototype.hasOwnProperty.call(node.attributes, name) ? node.attributes[name] : null;
    },
    removeAttribute(name) {
      delete node.attributes[name];
      if (name === 'hidden') node.hidden = false;
    },
    appendChild(child) {
      if (child && typeof child === 'object') {
        node.children.push(child);
        child.parentNode = node;
      }
      return child;
    },
    append(...items) {
      for (const item of items) {
        if (typeof item === 'string' || typeof item === 'number') {
          node.children.push({ nodeType: 3, textContent: String(item), children: [] });
        } else if (item) {
          node.appendChild(item);
        }
      }
    },
    replaceChildren(...items) {
      node.children = [];
      node.append(...items);
    },
    remove() {
      if (node.parentNode) node.parentNode.children = node.parentNode.children.filter((child) => child !== node);
      node.parentNode = null;
    },
    addEventListener(type, handler) {
      if (!listeners.has(type)) listeners.set(type, new Set());
      listeners.get(type).add(handler);
    },
    removeEventListener(type, handler) {
      listeners.get(type)?.delete(handler);
    },
    click() {
      for (const handler of listeners.get('click') ?? []) {
        handler({ preventDefault() {}, stopPropagation() {}, target: node });
      }
    },
    focus() {},
    setPointerCapture() {},
  };
  return node;
}

function fakeDocument() {
  const doc = {
    fullscreenEnabled: false,
    head: fakeNode('head'),
    body: fakeNode('body'),
    documentElement: fakeNode('html'),
    createElement: (tag) => fakeNode(tag),
    createElementNS: (_namespace, tag) => fakeNode(tag),
    createTextNode: (text) => ({ nodeType: 3, textContent: String(text), children: [] }),
    addEventListener() {},
    removeEventListener() {},
    querySelector: () => null,
  };
  return doc;
}

function withFakeDocument(t) {
  const previous = globalThis.document;
  const doc = fakeDocument();
  globalThis.document = doc;
  t.after(() => {
    if (previous === undefined) delete globalThis.document;
    else globalThis.document = previous;
  });
  return doc;
}

function walk(node, out = []) {
  if (!node || typeof node !== 'object') return out;
  out.push(node);
  for (const child of node.children ?? []) walk(child, out);
  return out;
}

function byClass(root, className) {
  return walk(root).filter((node) => classListOf(node).includes(className));
}

function oneByClass(root, className) {
  return byClass(root, className)[0] ?? null;
}

function textOf(node) {
  if (!node) return '';
  return walk(node).map((item) => (typeof item === 'object' ? item.textContent || '' : String(item))).join(' ');
}

function createTestStore(state) {
  let current = { ...state };
  const listeners = new Set();
  const calls = [];
  const watchCounts = new Map();
  return {
    calls,
    getState: () => current,
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    setState(patch) {
      current = { ...current, ...patch };
      for (const listener of [...listeners]) listener(current);
    },
    watch(stream) {
      calls.push(['watch', stream]);
      watchCounts.set(stream, (watchCounts.get(stream) ?? 0) + 1);
    },
    unwatch(stream) {
      calls.push(['unwatch', stream]);
      const count = (watchCounts.get(stream) ?? 0) - 1;
      if (count > 0) watchCounts.set(stream, count);
      else watchCounts.delete(stream);
    },
    runMacro(id, confirmed) {
      calls.push(['runMacro', id, confirmed]);
      return Promise.resolve({ ok: true, message: null, runId: `run-${id}` });
    },
    mediaControl(request) {
      calls.push(['mediaControl', request]);
      return Promise.resolve({ ok: true, message: null });
    },
    async getMacroIcon() {
      return null;
    },
    watchCounts,
  };
}

function createUi() {
  const toasts = [];
  const sheets = [];
  return {
    toasts,
    sheets,
    button: (options) => button(options),
    stateView: (options) => stateView(options),
    press: (node) => press(node),
    openSheet: (options) => {
      const record = { ...options, closed: false };
      sheets.push(record);
      return { close() { record.closed = true; } };
    },
    toast: (message, kind) => toasts.push({ message, kind }),
  };
}

async function flush() {
  await Promise.resolve();
  await Promise.resolve();
}

function mountView({ state = sampleState(1000), ui = createUi(), fullscreenNode = null, navigate = () => {} } = {}) {
  const container = globalThis.document.createElement('main');
  const store = createTestStore(state);
  const view = mountHome(container, { store, ui, copy, t, fullscreenNode, navigate });
  return { container, store, ui, view };
}

test('the old bottom bar and rail helpers are gone', async () => {
  await assert.rejects(import('../../public/js/ui/nav.js'));
});

test('the home route mounts the home view and canonicalises the hash', (t) => {
  const doc = withFakeDocument(t);
  const root = doc.createElement('div');
  const store = createTestStore({ ...sampleState(1000), layout: DEFAULT_LAYOUT });
  let currentHash = '';
  const win = {
    innerWidth: 390,
    innerHeight: 844,
    location: {
      get hash() { return currentHash; },
      set hash(value) { currentHash = value; },
    },
    history: {
      replaceState(_state, _title, url) { currentHash = url; },
    },
    addEventListener() {},
    removeEventListener() {},
  };
  const shell = mountShell({ root, store, win, doc });
  assert.ok(oneByClass(root, 'home-page'), 'home rendered for #/');
  assert.equal(currentHash, '#/');
  assert.deepEqual(store.calls.filter(([name]) => name === 'watch').map(([, stream]) => stream), ['system', 'macros', 'media']);
  shell.destroy();
  assert.equal(store.watchCounts.size, 0);
});

test('home watches the system, macros and media streams and releases them on unmount', (t) => {
  withFakeDocument(t);
  const { container, store, view } = mountView();
  assert.deepEqual(store.calls.filter(([name]) => name === 'watch').map(([, stream]) => stream), ['system', 'macros', 'media']);
  assert.equal(store.watchCounts.get('system'), 1);
  assert.equal(store.watchCounts.get('macros'), 1);
  assert.equal(store.watchCounts.get('media'), 1);
  view.unmount();
  assert.deepEqual(store.calls.filter(([name]) => name === 'unwatch').map(([, stream]) => stream), ['system', 'macros', 'media']);
  assert.equal(store.watchCounts.size, 0);
  assert.deepEqual(container.children, []);
});

test('home header shows the PC name, connection state and the full screen button', (t) => {
  const doc = withFakeDocument(t);
  const fullscreenNode = doc.createElement('button');
  fullscreenNode.className = 'icon-btn fs-btn';
  fullscreenNode.setAttribute('id', 'fullscreen-toggle');
  const { container } = mountView({ fullscreenNode });
  const header = oneByClass(container, 'home-header');
  assert.ok(header, 'header rendered');
  assert.equal(oneByClass(header, 'home-pc').textContent, 'Studio PC');
  const status = oneByClass(header, 'home-status');
  assert.ok(textOf(status).includes('Connected, 23 ms'));
  assert.ok(byClass(status, 'status-dot--live').length === 1);
  assert.equal(fullscreenNode.parentNode, header);
});

test('home cards follow the group order and the settings row opens settings', (t) => {
  withFakeDocument(t);
  const { container } = mountView();
  assert.deepEqual(byClass(container, 'home-card').map((node) => node.getAttribute('data-group')), ['monitor', 'buttons', 'media', 'input']);
  const row = oneByClass(container, 'home-settings-row');
  assert.ok(row, 'settings row rendered');
  assert.equal(row.getAttribute('href'), '#/settings');
  const text = textOf(row);
  assert.ok(text.includes('Settings'));
  assert.ok(text.includes('theme, haptics, updates'));
});

test('home cards follow the PC layout and hide disabled groups', (t) => {
  withFakeDocument(t);
  const layout = [
    { id: 'media', enabled: true },
    { id: 'usage', enabled: false },
    { id: 'system', enabled: true },
    { id: 'macros', enabled: false },
    { id: 'keyboard', enabled: true },
    { id: 'touchpad', enabled: false },
  ];
  const { container, store } = mountView({ state: { ...sampleState(1000), layout } });
  assert.deepEqual(byClass(container, 'home-card').map((node) => node.getAttribute('data-group')), ['media', 'monitor', 'input']);
  store.setState({ layout: DEFAULT_LAYOUT });
  assert.deepEqual(byClass(container, 'home-card').map((node) => node.getAttribute('data-group')), ['monitor', 'buttons', 'media', 'input']);
});

test('the monitor card shows dashes before the first snapshot and updates live', (t) => {
  withFakeDocument(t);
  const { container, store } = mountView({ state: { ...sampleState(1000), system: null } });
  const monitor = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'monitor');
  const values = () => byClass(monitor, 'home-chip-value').map((node) => node.textContent);
  assert.deepEqual(values(), ['--', '--']);
  store.setState({ system: sampleSystem(2000) });
  assert.deepEqual(values(), ['23%', '54.0 °C']);
});

test('buttons card runs macros and asks before confirm macros', async (t) => {
  withFakeDocument(t);
  const { container, store, ui } = mountView();
  const card = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'buttons');
  assert.ok(textOf(card).includes('4 macros'));
  const keys = byClass(card, 'home-key');
  assert.equal(keys.length, 4);
  assert.deepEqual(keys.map((node) => node.getAttribute('aria-label')), ['Lock PC', 'Restart, asks for confirmation', 'Open docs', 'Standup']);
  const confirmDot = (key) => oneByClass(key, 'home-key-dot');
  assert.equal(confirmDot(keys[0]).hidden, true);
  assert.equal(confirmDot(keys[1]).hidden, false);

  keys[2].click();
  await flush();
  assert.ok(store.calls.some(([name, id, confirmed]) => name === 'runMacro' && id === 'open-docs' && confirmed === false));

  keys[1].click();
  await flush();
  assert.equal(ui.sheets.length, 1);
  assert.equal(ui.sheets[0].title, 'Run Restart?');
  assert.ok(textOf(ui.sheets[0].content).includes('Restarts the PC'));
  const runButton = walk(ui.sheets[0].content).find((node) => classListOf(node).includes('btn') && node.textContent === 'Run');
  assert.ok(runButton, 'confirm Run button');
  runButton.click();
  await flush();
  assert.equal(ui.sheets[0].closed, true);
  assert.ok(store.calls.some(([name, id, confirmed]) => name === 'runMacro' && id === 'restart' && confirmed === true));
});

test('buttons card shows the count caption hidden at zero and keeps only four keys', (t) => {
  withFakeDocument(t);
  const many = Array.from({ length: 6 }, (_, index) => ({ id: `m${index}`, label: `Macro ${index}`, group: '', icon: 'M' }));
  const { container, store } = mountView({ state: { ...sampleState(1000), macros: { macros: many, runs: [] } } });
  const card = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'buttons');
  assert.ok(textOf(card).includes('6 macros'));
  assert.equal(byClass(card, 'home-key').length, 4);
  store.setState({ macros: { macros: [], runs: [] } });
  const caption = oneByClass(card, 'home-card-caption');
  assert.equal(caption.hidden, true);
  assert.equal(byClass(card, 'home-key').length, 0);
});

test('media card shows the track and sends transport actions with the media page rules', async (t) => {
  withFakeDocument(t);
  const { container, store } = mountView();
  const card = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'media');
  assert.equal(oneByClass(card, 'home-media-caption').textContent, 'Night Drive');
  const previous = oneByClass(card, 'home-media-previous');
  const play = oneByClass(card, 'home-media-play');
  const next = oneByClass(card, 'home-media-next');
  assert.equal(previous.disabled, false);
  assert.equal(next.disabled, false);
  assert.equal(play.disabled, false);
  assert.equal(play.getAttribute('aria-label'), 'Pause');

  play.click();
  next.click();
  previous.click();
  await flush();
  assert.deepEqual(store.calls.filter(([name]) => name === 'mediaControl').map(([, request]) => request.action), [
    'MEDIA_ACTION_PAUSE',
    'MEDIA_ACTION_NEXT',
    'MEDIA_ACTION_PREVIOUS',
  ]);

  store.setState({ media: { ...sampleMedia(1000), state: 'PLAYBACK_STATE_PAUSED' } });
  assert.equal(play.getAttribute('aria-label'), 'Play');
  play.click();
  await flush();
  assert.equal(store.calls.at(-1)[1].action, 'MEDIA_ACTION_PLAY');

  store.setState({ media: null });
  assert.equal(oneByClass(card, 'home-media-caption').textContent, 'Nothing playing');
  assert.equal(previous.disabled, true);
  assert.equal(play.disabled, true);
  assert.equal(next.disabled, true);
});

test('media card play/pause flips immediately and resets on the next media snapshot', async (t) => {
  withFakeDocument(t);
  const { container, store } = mountView();
  const card = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'media');
  const play = oneByClass(card, 'home-media-play');
  assert.equal(play.getAttribute('aria-label'), 'Pause');

  play.click();
  assert.equal(play.getAttribute('aria-label'), 'Play');
  play.click();
  assert.equal(play.getAttribute('aria-label'), 'Pause');
  await flush();
  assert.deepEqual(store.calls.filter(([name]) => name === 'mediaControl').map(([, request]) => request.action), [
    'MEDIA_ACTION_PAUSE',
    'MEDIA_ACTION_PLAY',
  ]);

  store.setState({ media: { ...sampleMedia(2000), state: 'PLAYBACK_STATE_PAUSED' }, mediaReceivedAtMs: 2000 });
  assert.equal(play.getAttribute('aria-label'), 'Play');
});

test('input card chips open the input group with that segment selected', (t) => {
  withFakeDocument(t);
  const { container } = mountView();
  const card = byClass(container, 'home-card').find((node) => node.getAttribute('data-group') === 'input');
  const chips = byClass(card, 'home-input-chip');
  assert.deepEqual(chips.map((node) => textOf(node).trim()), ['Keyboard', 'Touchpad']);
  assert.deepEqual(chips.map((node) => node.getAttribute('href')), ['#/keyboard', '#/touchpad']);
});

test('with no enabled pages home shows the empty state with an open settings action', (t) => {
  withFakeDocument(t);
  const navigations = [];
  const layout = DEFAULT_LAYOUT.map((page) => ({ ...page, enabled: false }));
  const { container } = mountView({ state: { ...sampleState(1000), layout }, navigate: (name) => navigations.push(name) });
  assert.equal(byClass(container, 'home-card').length, 0);
  assert.equal(oneByClass(container, 'home-settings-row').hidden, true);
  const state = oneByClass(container, 'state');
  assert.ok(state, 'empty state rendered');
  assert.ok(textOf(state).includes(copy.state.emptyTitle));
  const action = walk(state).find((node) => classListOf(node).includes('btn'));
  assert.ok(action, 'open settings action');
  action.click();
  assert.deepEqual(navigations, ['settings']);
});

test('group header shows a back link and segments for two-page groups', (t) => {
  withFakeDocument(t);
  const groups = homeGroups(DEFAULT_LAYOUT);
  const header = buildGroupHeader({ groups, pageId: 'system' });
  assert.equal(oneByClass(header, 'group-title').textContent, 'Monitor');
  const back = oneByClass(header, 'group-back');
  assert.equal(back.getAttribute('href'), '#/');
  assert.equal(back.getAttribute('aria-label'), 'Back');
  const segments = byClass(header, 'group-segment');
  assert.deepEqual(segments.map((node) => node.textContent), ['Usage', 'System']);
  assert.deepEqual(segments.map((node) => node.getAttribute('href')), ['#/usage', '#/system']);
  assert.equal(segments[0].getAttribute('aria-current'), null);
  assert.equal(segments[1].getAttribute('aria-current'), 'page');

  // Back, title, segments and the page's actions slot share one row: no second row under the header.
  const row = oneByClass(header, 'group-header-top');
  assert.deepEqual(row.children.map((node) => classListOf(node)[0]), ['group-back', 'group-title', 'group-segments', 'group-actions']);
  assert.equal(header.children.length, 1);

  const target = parseRoute(segments[1].getAttribute('href'), ['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad']);
  assert.deepEqual(target, { kind: 'page', page: 'system' });
});

test('single-page groups open with the page title and no segment switcher', (t) => {
  withFakeDocument(t);
  const groups = homeGroups(DEFAULT_LAYOUT);
  const macros = buildGroupHeader({ groups, pageId: 'macros' });
  assert.equal(oneByClass(macros, 'group-title').textContent, 'Macros');
  assert.equal(oneByClass(macros, 'group-segments'), null);
  assert.equal(byClass(macros, 'group-segment').length, 0);
  // The actions slot is present on every group header, empty until a page mounts into it.
  const slot = oneByClass(macros, 'group-actions');
  assert.equal(slot.getAttribute('data-slot'), 'header-actions');
  assert.equal(slot.children.length, 0);

  const input = buildGroupHeader({ groups, pageId: 'touchpad' });
  assert.equal(oneByClass(input, 'group-title').textContent, 'Input');
  const segments = byClass(input, 'group-segment');
  assert.deepEqual(segments.map((node) => node.textContent), ['Keyboard', 'Touchpad']);
  assert.equal(segments[1].getAttribute('aria-current'), 'page');
});

test('groupHeader names pages without groups as null', () => {
  const groups = homeGroups(DEFAULT_LAYOUT);
  assert.equal(groupHeader(groups, 'media').title, null);
  assert.equal(groupHeader(groups, 'media').showSegments, false);
});
