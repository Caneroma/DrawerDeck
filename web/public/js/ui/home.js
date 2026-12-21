// The grouped remote home and the opened group header.
//
// Home has a header (PC name, connection state, full screen), the group cards in the PC layout
// order (Monitor, Buttons, Media, Input) and the Settings row. Each card carries live values and
// quick actions; its header opens the group full screen. Two-page groups carry a back chevron,
// the group title and a segment switcher on the same row; single-page groups open with the page title only.
// Home watches the system, macros and media streams while it is active. Pure rules live in
// core/home-model.js; DOM here. Tested in web/test/ui/home.test.js.
import { el } from './dom.js';
import { iconElement } from './icons-dom.js';
import { routeHash } from './router.js';
import { copy as defaultCopy } from './copy.js';
import { statusFor } from './status.js';
import {
  homeGroups,
  homeStreams,
  groupHeader,
  monitorCard,
  buttonsCard,
  mediaCard,
} from '../core/home-model.js';
import { pageTitle } from '../pages/index.js';
import { macroIconText, macroIconSizePx, macroIconHasImage, loadMacroIcon } from '../pages/macros-icon.js';
import { macroRunToast, confirmBody, MACROS_COPY } from '../pages/macros-copy.js';
import { outcomeOf, trackRun } from '../pages/macros-runs.js';
import { parseHexColor } from '../pages/macros-format.js';
import { MEDIA_COPY } from '../pages/media-copy.js';

const DOT = { live: 'status-dot--live', warn: 'status-dot--warn', off: 'status-dot--off' };
const DUPLICATE_TAP_MS = 600;
const HOME_KEY_PX = 64;

function defaultNavigate(name) {
  if (globalThis.location) globalThis.location.hash = routeHash(name);
}

// The header shown above an opened group page. `groups` is the result of homeGroups(); pages
// that are not in a shown group (for example while the layout is empty) get no header.
export function buildGroupHeader({ groups, pageId, copy = defaultCopy }) {
  const header = groupHeader(groups, pageId);
  if (!header) return null;
  const title = header.title ?? pageTitle(pageId);
  const back = el('a', {
    className: 'group-back',
    attrs: { href: routeHash(''), 'aria-label': copy.home.back },
  }, iconElement('chevron_left'));
  const segments = header.showSegments
    ? el('nav', { className: 'group-segments', attrs: { 'aria-label': copy.home.pages } },
      header.pages.map((id) => el('a', {
        className: 'group-segment',
        attrs: { href: routeHash(id), 'aria-current': id === pageId ? 'page' : null },
        text: pageTitle(id),
      })))
    : null;
  // The actions slot is filled by the page (see ctx.headerActions in pages/index.js): its tabs or
  // dropdown sit right aligned in this same row, and the page clears the slot when it unmounts.
  const actions = el('div', { className: 'group-actions', attrs: { 'data-slot': 'header-actions' } });
  // One row: back and title on the left, the segment switcher and the page's actions right aligned.
  const top = el('div', { className: 'group-header-top' },
    back,
    el('h2', { className: 'group-title', text: title }),
    segments,
    actions);
  return el('header', { className: 'group-header', attrs: { 'data-group': header.groupId } }, top);
}

function cardHead(title, targetPage) {
  return el('a', {
    className: 'home-card-head',
    attrs: { href: routeHash(targetPage) },
  },
  el('h2', { className: 'home-card-title', text: title }),
  el('span', { className: 'home-card-chevron', attrs: { 'aria-hidden': 'true' } }, iconElement('chevron_right')));
}

function chip(label, valueNode, barNode, extra = null) {
  return el('div', { className: 'home-chip' },
    el('div', { className: 'home-chip-head' },
      el('span', { className: 'home-chip-label', text: label }),
      valueNode,
      extra),
    el('span', { className: 'home-bar', attrs: { 'aria-hidden': 'true' } }, barNode));
}

export function mountHome(container, ctx) {
  const { store, ui, copy = defaultCopy } = ctx;
  const navigate = ctx.navigate ?? defaultNavigate;
  const fullscreenNode = ctx.fullscreenNode ?? null;

  const pcName = el('h2', { className: 'home-pc' });
  const statusDot = el('span', { className: 'status-dot', attrs: { 'aria-hidden': 'true' } });
  const statusLabel = el('span', { className: 'home-status-label' });
  const status = el('span', { className: 'home-status' }, statusDot, statusLabel);
  const header = el('header', { className: 'home-header' },
    el('div', { className: 'home-heading' }, pcName, status),
    fullscreenNode);
  const cardsHost = el('div', { className: 'home-cards' });
  const settingsRow = el('a', {
    className: 'home-settings-row',
    attrs: { href: routeHash('settings') },
  },
  el('span', { className: 'home-settings-icon', attrs: { 'aria-hidden': 'true' } }, iconElement('settings')),
  el('span', { className: 'home-settings-text' },
    el('span', { className: 'row-label', text: copy.home.settings }),
    el('span', { className: 'row-caption home-settings-caption', text: copy.home.settingsCaption })),
  el('span', { className: 'home-card-chevron', attrs: { 'aria-hidden': 'true' } }, iconElement('chevron_right')));
  const root = el('div', { className: 'home-page' }, header, cardsHost, settingsRow);
  container.replaceChildren(root);

  let mounted = true;
  let lastStructureKey = null;
  let cards = null;
  let keysIdsKey = '';
  const macroKeys = new Map();
  const iconUrls = new Map();
  const iconHashes = new Map();
  const lastTap = new Map();
  let tracked = null;
  let pendingPlaying = null;
  let lastMedia = null;
  let lastMediaReceivedAt = null;

  function openSettings() {
    navigate('settings');
  }

  function rebuildCards(groups) {
    cards = { groups, monitor: null, buttons: null, media: null, input: null };
    cardsHost.replaceChildren();
    if (groups.length === 0) {
      cardsHost.append(ui.stateView({
        title: copy.state.emptyTitle,
        body: copy.page.notReady,
        action: ui.button({ label: copy.home.openSettings, tone: 'accent', onClick: openSettings }),
      }));
      settingsRow.hidden = true;
      return;
    }
    settingsRow.hidden = false;
    for (const group of groups) {
      const target = group.pages[0];
      if (group.id === 'monitor') cards.monitor = buildMonitorCard(group, target);
      else if (group.id === 'buttons') cards.buttons = buildButtonsCard(group, target);
      else if (group.id === 'media') cards.media = buildMediaCard(group, target);
      else if (group.id === 'input') cards.input = buildInputCard(group, target);
      if (cards[group.id]) cardsHost.append(cards[group.id].node);
    }
  }

  function buildMonitorCard(group, target) {
    const cpuValue = el('span', { className: 'home-chip-value' });
    const cpuFill = el('span', { className: 'home-meter-fill' });
    const gpuValue = el('span', { className: 'home-chip-value' });
    const gpuFill = el('span', { className: 'home-meter-fill' });
    const fan = el('span', { className: 'home-chip-fan', attrs: { hidden: true } });
    const node = el('section', { className: 'home-card home-card--monitor', attrs: { 'data-group': 'monitor' } },
      cardHead(group.title, target),
      el('div', { className: 'home-card-body home-monitor-chips' },
        chip(copy.home.cpu, cpuValue, cpuFill),
        chip(copy.home.gpu, gpuValue, gpuFill, fan)));
    return { node, cpuValue, cpuFill, gpuValue, gpuFill, fan };
  }

  function buildButtonsCard(group, target) {
    const caption = el('p', { className: 'home-card-caption', attrs: { hidden: true } });
    const keysHost = el('div', { className: 'home-macro-keys' });
    const node = el('section', { className: 'home-card home-card--buttons', attrs: { 'data-group': 'buttons' } },
      cardHead(group.title, target),
      caption,
      keysHost);
    return { node, caption, keysHost };
  }

  function buildMediaCard(group, target) {
    const caption = el('p', { className: 'home-media-caption' });
    const makeButton = (iconName, label, className, onClick) => {
      const button = el('button', {
        className: `home-media-btn ${className}`,
        attrs: { type: 'button', 'aria-label': label, title: label },
        on: { click: onClick },
      }, iconElement(iconName));
      return ui.press(button);
    };
    const previous = makeButton('previous', MEDIA_COPY.previous, 'home-media-previous', () => {
      if (!mediaCard(store.getState().media, store.getState().connection).controls.previous) return;
      store.mediaControl({ action: 'MEDIA_ACTION_PREVIOUS' });
    });
    const play = makeButton('play', MEDIA_COPY.play, 'home-media-play', () => {
      const state = store.getState();
      const card = mediaCard(state.media, state.connection);
      if (!card.controls.play) return;
      const target = !(pendingPlaying ?? card.playing);
      pendingPlaying = target;
      store.mediaControl({ action: target ? 'MEDIA_ACTION_PLAY' : 'MEDIA_ACTION_PAUSE' });
      render();
    });
    const next = makeButton('next', MEDIA_COPY.next, 'home-media-next', () => {
      if (!mediaCard(store.getState().media, store.getState().connection).controls.next) return;
      store.mediaControl({ action: 'MEDIA_ACTION_NEXT' });
    });
    const node = el('section', { className: 'home-card home-card--media', attrs: { 'data-group': 'media' } },
      cardHead(group.title, target),
      caption,
      el('div', { className: 'home-media-transport' }, previous, play, next));
    return { node, caption, previous, play, next };
  }

  function buildInputCard(group, target) {
    const chips = el('div', { className: 'home-input-chips' },
      group.pages.map((id) => el('a', {
        className: 'home-chip home-input-chip',
        attrs: { href: routeHash(id) },
      },
      el('span', { className: 'home-chip-icon', attrs: { 'aria-hidden': 'true' } }, iconElement(id)),
      el('span', { className: 'home-chip-label', text: pageTitle(id) }))));
    const node = el('section', { className: 'home-card home-card--input', attrs: { 'data-group': 'input' } },
      cardHead(group.title, target),
      el('div', { className: 'home-card-body' }, chips));
    return { node };
  }

  function makeKey(macro) {
    const symbol = el('span', { className: 'home-key-symbol' });
    const image = el('img', { className: 'home-key-img', attrs: { alt: '', hidden: true } });
    const spinner = el('span', { className: 'home-key-spinner', attrs: { hidden: true } });
    const label = el('span', { className: 'home-key-label' });
    const confirmDot = el('span', { className: 'home-key-dot', attrs: { hidden: true, 'aria-hidden': 'true' } });
    const node = el('button', {
      className: 'home-key',
      attrs: { type: 'button', 'data-macro-id': macro.id },
      on: { click: () => pressMacro(macro.id) },
    },
    el('span', { className: 'home-key-face' }, symbol, image, spinner),
    label,
    confirmDot);
    ui.press(node);
    return { node, symbol, image, spinner, label, confirmDot };
  }

  function paintKey(key, macro, state, iconUrl) {
    const runs = state.macros?.runs ?? [];
    const running = runs.some((run) => run.macroId === macro.id && run.state === 'MACRO_RUN_STATE_RUNNING');
    const text = macroIconText(macro.icon, macro.label, macro.id);
    const title = macro.label || macro.id;
    const ready = state.connection === 'ready';
    key.symbol.textContent = text;
    key.symbol.hidden = running || Boolean(iconUrl);
    key.symbol.style.setProperty('--sym', `${macroIconSizePx(text, HOME_KEY_PX)}px`);
    key.image.hidden = running || !iconUrl;
    if (iconUrl) key.image.setAttribute('src', iconUrl);
    else key.image.removeAttribute('src');
    key.spinner.hidden = !running;
    key.label.textContent = title;
    key.node.setAttribute('aria-label', macro.confirm ? `${title}, asks for confirmation` : title);
    key.node.disabled = !ready || running;
    key.node.classList.toggle('is-running', running);
    key.confirmDot.hidden = !macro.confirm;
    const accent = parseHexColor(macro.color);
    if (accent) key.node.style.setProperty('--key-accent', accent);
    else key.node.style.removeProperty('--key-accent');
  }

  function rebuildKeys(keys) {
    keysIdsKey = keys.map((macro) => macro.id).join('|');
    for (const id of [...macroKeys.keys()]) {
      if (!keys.some((macro) => macro.id === id)) {
        macroKeys.get(id).node.remove();
        macroKeys.delete(id);
      }
    }
    if (!cards?.buttons) return;
    const existing = new Set(cards.buttons.keysHost.children);
    for (const macro of keys) {
      let key = macroKeys.get(macro.id);
      if (!key) {
        key = makeKey(macro);
        macroKeys.set(macro.id, key);
      }
      if (!existing.has(key.node)) cards.buttons.keysHost.appendChild(key.node);
    }
  }

  function syncIcons(keys) {
    const wanted = new Set(keys.map((macro) => macro.id));
    for (const macro of keys) {
      if (!macroIconHasImage(macro)) dropIcon(macro.id);
      else if (iconHashes.get(macro.id) !== macro.iconHash) requestIcon(macro);
    }
    for (const id of [...iconHashes.keys()]) {
      if (!wanted.has(id)) dropIcon(id);
    }
  }

  function requestIcon(macro) {
    iconHashes.set(macro.id, macro.iconHash);
    loadMacroIcon(store, macro).then((icon) => {
      if (!mounted || iconHashes.get(macro.id) !== macro.iconHash) return;
      if (!icon || typeof URL.createObjectURL !== 'function') return;
      dropIcon(macro.id, false);
      iconUrls.set(macro.id, URL.createObjectURL(new Blob([icon.data], { type: icon.mime })));
      render();
    });
  }

  function dropIcon(id, forget = true) {
    const url = iconUrls.get(id);
    if (url) URL.revokeObjectURL?.(url);
    iconUrls.delete(id);
    if (forget) iconHashes.delete(id);
  }

  function pressMacro(id) {
    const state = store.getState();
    const macro = state.macros?.macros.find((item) => item.id === id);
    if (!macro || state.connection !== 'ready') return;
    const now = Date.now();
    if (lastTap.has(id) && now - lastTap.get(id) < DUPLICATE_TAP_MS) return;
    lastTap.set(id, now);
    if (macro.confirm) openConfirm(macro);
    else runMacro(macro, false);
  }

  function openConfirm(macro) {
    const label = macro.label || macro.id;
    let sheet = null;
    const actions = el('div', { className: 'macro-confirm-actions' },
      ui.button({ label: MACROS_COPY.confirmCancel, tone: 'quiet', onClick: () => sheet?.close() }),
      ui.button({
        label: MACROS_COPY.confirmRun,
        tone: 'accent',
        onClick: () => {
          sheet?.close();
          runMacro(macro, true);
        },
      }));
    const body = el('div', { className: 'macro-confirm' },
      el('p', { className: 'macro-confirm-text', text: confirmBody(macro.description) }),
      actions);
    sheet = ui.openSheet({
      title: MACROS_COPY.confirmTitle.replace('{label}', label),
      content: body,
      closeLabel: MACROS_COPY.confirmCancel,
    });
  }

  async function runMacro(macro, confirmed) {
    const triggeredAtMs = Date.now();
    const result = await store.runMacro(macro.id, confirmed);
    if (!result.ok) {
      ui.toast(result.message || MACROS_COPY.startFailed, 'error');
      return;
    }
    tracked = { runId: result.runId ?? '', macroId: macro.id, label: macro.label || macro.id, triggeredAtMs };
    render();
  }

  function paintMonitor(state) {
    if (!cards?.monitor) return;
    const model = monitorCard(state.system);
    const refs = cards.monitor;
    refs.cpuValue.textContent = model.cpu.text;
    refs.cpuFill.style.setProperty('--fill', String(model.cpu.fill));
    refs.cpuFill.setAttribute('data-level', model.cpu.level);
    refs.gpuValue.textContent = model.gpu.text;
    refs.gpuFill.style.setProperty('--fill', String(model.gpu.fill));
    refs.gpuFill.setAttribute('data-level', model.gpu.level);
    refs.fan.textContent = model.fan?.text ?? '';
    refs.fan.hidden = !model.fan;
  }

  function paintButtons(state) {
    if (!cards?.buttons) return;
    const model = buttonsCard(state.macros);
    cards.buttons.caption.textContent = model.caption;
    cards.buttons.caption.hidden = model.caption === '';
    const ids = model.keys.map((macro) => macro.id).join('|');
    if (ids !== keysIdsKey) rebuildKeys(model.keys);
    syncIcons(model.keys);
    for (const macro of model.keys) {
      const key = macroKeys.get(macro.id);
      if (key) paintKey(key, macro, state, iconUrls.get(macro.id) ?? null);
    }
  }

  function paintMedia(state) {
    if (!cards?.media) return;
    if (state.media !== lastMedia || state.mediaReceivedAtMs !== lastMediaReceivedAt) {
      lastMedia = state.media;
      lastMediaReceivedAt = state.mediaReceivedAtMs ?? null;
      pendingPlaying = null;
    }
    const model = mediaCard(state.media, state.connection);
    const playing = pendingPlaying ?? model.playing;
    cards.media.caption.textContent = model.caption;
    cards.media.previous.disabled = !model.controls.previous;
    cards.media.next.disabled = !model.controls.next;
    cards.media.play.disabled = !model.controls.play;
    const playLabel = playing ? MEDIA_COPY.pause : MEDIA_COPY.play;
    cards.media.play.setAttribute('aria-label', playLabel);
    cards.media.play.setAttribute('title', playLabel);
    cards.media.play.replaceChildren(iconElement(playing ? 'pause' : 'play'));
  }

  function paintHeader(state) {
    pcName.textContent = state.hostName?.trim() || copy.app.unnamedPc;
    const value = statusFor(state);
    statusDot.className = `status-dot ${DOT[value.level] ?? DOT.off}`;
    statusLabel.textContent = value.label;
    status.setAttribute('aria-label', value.label);
  }

  function checkTracked(state) {
    if (!tracked) return;
    const runs = state.macros?.runs ?? [];
    const result = trackRun(tracked, runs, Date.now());
    if (result.status === 'finished') {
      const toast = macroRunToast(tracked.label, outcomeOf(result.run));
      ui.toast(toast.message, toast.kind);
      tracked = null;
    } else if (result.status === 'expired') {
      tracked = null;
    }
  }

  function render() {
    if (!mounted) return;
    const state = store.getState();
    const groups = homeGroups(state.layout);
    const structureKey = groups.map((group) => `${group.id}:${group.pages.join(',')}`).join('|');
    if (structureKey !== lastStructureKey) {
      lastStructureKey = structureKey;
      rebuildCards(groups);
      if (cards?.buttons) keysIdsKey = '';
    }
    paintHeader(state);
    paintMonitor(state);
    paintButtons(state);
    paintMedia(state);
    checkTracked(state);
  }

  for (const stream of homeStreams()) store.watch(stream);
  const unsubscribe = store.subscribe(() => render());
  render();

  return {
    node: root,
    unmount() {
      if (!mounted) return;
      mounted = false;
      unsubscribe();
      for (const stream of homeStreams()) store.unwatch(stream);
      for (const id of [...iconUrls.keys()]) dropIcon(id);
      iconHashes.clear();
      macroKeys.clear();
      if (fullscreenNode?.parentNode === header) fullscreenNode.remove();
      container.replaceChildren();
    },
  };
}
