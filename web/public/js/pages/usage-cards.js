// DOM builders for the Usage page: a provider card, a compact Not available row and a window.
// The builders only lay out structure. Every changing value carries a data-live slot that
// usage-dom.js fills in on each tick.
import { el } from '../ui/dom.js';
import { usageText } from './usage-text.js';

export function providerCardNode(ui, card, onRefresh) {
  const head = el('header', { className: 'usage-head' },
    el('div', { className: 'usage-title' },
      el('p', { className: 'usage-plan', attrs: { 'data-live': `${card.key}.plan`, 'data-live-hidden': `${card.key}.plan-hidden` } }),
      el('h2', { className: 'usage-name', text: card.name })),
    el('p', { className: 'usage-status' },
      el('span', { className: 'usage-dot', attrs: { 'data-live-tone': `${card.key}.tone` } }),
      el('span', { attrs: { 'data-live': `${card.key}.status` } })),
    refreshButton(ui, `${card.key}`, usageText.refresh, () => onRefresh(card.id)));

  const banner = el('p', {
    className: 'usage-banner',
    attrs: { 'data-live': `${card.key}.banner`, 'data-live-hidden': `${card.key}.banner-hidden`, 'data-live-level': `${card.key}.banner-level` },
  });
  const noLimits = el('p', { className: 'usage-muted', text: usageText.noLimits, attrs: { 'data-live-hidden': `${card.key}.nolimits-hidden` } });
  const groups = card.groups.map((group) => el('div', { className: 'usage-group' },
    group.label ? el('p', { className: 'usage-label', text: group.label }) : null,
    group.windows.map((window, w) => windowNode(window, group.key, w))));

  return el('section', { className: 'card usage-card', attrs: { 'data-provider': card.id } }, head, banner, groups, noLimits);
}

export function compactRowNode(ui, item, onRefresh) {
  const head = el('div', { className: 'usage-compact-head' },
    el('h2', { className: 'usage-name', text: item.name }),
    el('span', { className: 'usage-badge', text: usageText.notAvailable }));
  const text = el('div', { className: 'usage-compact-text' },
    head,
    el('p', { className: 'usage-muted', attrs: { 'data-live': `${item.key}.message` } }));
  return el('section', { className: 'card usage-compact', attrs: { 'data-provider': item.id } },
    text,
    refreshButton(ui, item.key, usageText.checkAgain, () => onRefresh(item.id)));
}

function windowNode(window, groupKey, index) {
  const slot = `${groupKey}.w${index}`;
  return el('div', { className: 'usage-window' },
    el('div', { className: 'usage-window-head' },
      el('span', { className: 'usage-window-name', text: window.label }),
      el('span', { className: 'usage-used', attrs: { 'data-live': `${slot}.used`, 'data-live-level': `${slot}.level` } })),
    el('div', { className: 'meter' },
      el('span', { className: 'meter-fill', attrs: { 'data-live-fill': `${slot}.fill`, 'data-live-level': `${slot}.level` } })),
    el('p', { className: 'usage-reset', attrs: { 'data-live': `${slot}.reset`, 'data-live-level': `${slot}.reset-level` } }));
}

// The refresh icon. A tap turns it once (CSS, skipped under reduced motion). Its name and its
// disabled state come from the model, so a locked button says when it is available again.
function refreshButton(ui, key, label, onClick) {
  const button = ui.iconButton({
    icon: 'refresh',
    label,
    className: 'usage-refresh',
    onClick: () => {
      button.classList.remove('is-spinning');
      void button.offsetWidth;
      button.classList.add('is-spinning');
      onClick();
    },
  });
  button.setAttribute('data-focus', `${key}.refresh`);
  button.setAttribute('data-live-label', `${key}.refresh-label`);
  button.setAttribute('data-live-disabled', `${key}.refresh-disabled`);
  button.addEventListener('animationend', () => button.classList.remove('is-spinning'));
  return button;
}
