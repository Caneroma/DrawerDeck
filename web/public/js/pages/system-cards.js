// DOM builders for the System page. Structure only: every changing value sits in a data-live slot
// that usage-dom.js fills in. Expanded state is owned by the page, so a rebuild keeps it.
import { el } from '../ui/dom.js';
import { iconElement } from '../ui/icons-dom.js';
import { systemText } from './system-text.js';

export function sectionCardNode(ui, section, diskState, hasTemperatureSensors) {
  const k = section.key;
  const children = [];
  if (section.id === 'cpu') {
    children.push(hero(`${k}.headline`, `${k}.caption`, systemText.cpuCaption));
    children.push(el('canvas', { className: 'sys-spark', attrs: { 'data-chart': 'cpu', 'aria-hidden': 'true' } }));
  } else if (section.headline) {
    children.push(hero(`${k}.headline`, `${k}.caption`, null));
    if (section.headline.fill !== undefined) children.push(meter(`${k}.fill`, null));
  }
  if (section.disk) {
    children.push(...diskBody(ui, section.disk, diskState));
  }
  if (section.rows.length > 0) {
    children.push(el('div', { className: 'sys-rows' }, section.rows.map((row, i) => rowNode(`${k}.r${i}`, row))));
  }
  if (section.id === 'cpu' && !hasTemperatureSensors) {
    children.push(el('p', { className: 'usage-muted', text: systemText.noSensors }));
  }
  const temp = section.temperature
    ? el('span', { className: 'sys-temp', attrs: { 'data-live': `${k}.temp`, 'data-live-level': `${k}.temp-level` } })
    : null;
  return el('section', { className: 'card sys-card', attrs: { 'data-section': section.id } },
    el('header', { className: 'sys-head' }, el('h2', { className: 'sys-label', text: section.title }), temp),
    children);
}

export function otherCardNode(ui, groups, otherState) {
  const panel = el('div', { className: 'sys-panel' }, groups.map((group, g) => el('div', { className: 'sys-group' },
    el('p', { className: 'sys-label sys-group-label', text: group.title }),
    el('div', { className: 'sys-rows' }, group.rows.map((row, i) => rowNode(`other.g${g}.r${i}`, row, false))))));
  return el('section', { className: 'card sys-card sys-other', attrs: { 'data-section': 'other' } },
    expandable(ui, {
      title: systemText.otherSensors,
      countSlot: 'other.count',
      expanded: otherState,
      panel,
      focus: 'other.expand',
    }),
    panel);
}

function diskBody(ui, disk, diskState) {
  const nodes = [];
  if (disk.primary.length === 0) {
    nodes.push(el('p', { className: 'usage-muted', text: systemText.noDisks }));
  } else {
    nodes.push(hero('disk.value', 'disk.caption', null));
    nodes.push(meter('disk.fill', 'disk.meter'));
  }
  const primaryRows = el('div', { className: 'sys-rows' }, disk.primary.map((row, i) => rowNode(`disk.p${i}`, row, false)));
  const hiddenRows = disk.hidden.length > 0
    ? el('div', { className: 'sys-subsection' },
      el('p', { className: 'sys-label', text: systemText.alsoMounted }),
      el('div', { className: 'sys-rows' }, disk.hidden.map((row, i) => rowNode(`disk.h${i}`, row, false))))
    : null;
  const panel = el('div', { className: 'sys-panel' }, primaryRows, hiddenRows);
  nodes.push(expandable(ui, {
    title: systemText.volumes,
    countSlot: 'disk.count',
    countHidden: 'disk.count-hidden',
    expanded: diskState,
    panel,
    focus: 'disk.expand',
  }));
  nodes.push(panel);
  return nodes;
}

function hero(valueSlot, captionSlot, staticCaption) {
  return el('div', { className: 'sys-hero' },
    el('p', { className: 'sys-value', attrs: { 'data-live': valueSlot } }),
    staticCaption !== null
      ? el('p', { className: 'sys-caption', text: staticCaption })
      : el('p', { className: 'sys-caption', attrs: { 'data-live': captionSlot } }));
}

function meter(fillSlot, levelSlot) {
  return el('div', { className: 'meter' },
    el('span', { className: 'meter-fill', attrs: { 'data-live-fill': fillSlot, 'data-live-level': levelSlot } }));
}

function rowNode(slot, row, withLevel = true) {
  const valueAttrs = { 'data-live': `${slot}.value` };
  if (withLevel) valueAttrs['data-live-level'] = `${slot}.level`;
  const noteEl = row.note === undefined ? null : el('span', { className: 'sys-note', attrs: { 'data-live': `${slot}.note`, 'data-live-hidden': `${slot}.note-hidden` } });
  return el('div', { className: 'sys-row' },
    el('div', { className: 'sys-row-top' },
      el('span', { className: 'sys-row-label' }, row.label, noteEl),
      el('span', { className: 'sys-row-value', attrs: valueAttrs })),
    row.fill !== undefined ? meter(`${slot}.fill`, `${slot}.meter`) : null);
}

// A disclosure button. Its panel is shown or hidden in place, so toggling never rebuilds the page.
// `expanded` is the page's { open } object for this disclosure, so the open state survives rebuilds.
function expandable(ui, { title, countSlot, countHidden = null, expanded, panel, focus }) {
  const state = expanded;
  const attrs = { 'aria-expanded': state.open ? 'true' : 'false', 'data-focus': focus };
  if (countHidden) attrs['data-live-hidden'] = countHidden;
  const button = el('button', { className: `sys-expand${state.open ? ' is-open' : ''}`, attrs: { type: 'button', ...attrs } },
    el('span', { className: 'sys-expand-title', text: title }),
    el('span', { className: 'sys-expand-count', attrs: { 'data-live': countSlot } }),
    iconElement('chevron_down', { className: 'icon sys-chevron' }));
  panel.hidden = !state.open;
  ui.press(button);
  button.addEventListener('click', () => {
    state.open = !state.open;
    button.setAttribute('aria-expanded', state.open ? 'true' : 'false');
    button.classList.toggle('is-open', state.open);
    panel.hidden = !state.open;
  });
  return button;
}
