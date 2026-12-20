// Shared controls. Each returns a DOM node, so pages compose them without a framework.
import { el } from './dom.js';
import { press } from './press.js';
import { iconElement } from './icons-dom.js';

// A flat content card. Cards hold information, so they have no raised keycap edge.
export function card({ title = null, body = [], footer = null, className = '', headingLevel = 2 } = {}) {
  const heading = title ? el(`h${headingLevel}`, { className: 'card-title', text: title }) : null;
  return el('section', { className: `card ${className}`.trim() }, heading, el('div', { className: 'card-body' }, body), footer ? el('div', { className: 'card-footer' }, footer) : null);
}

// A keycap-style button. Tones: accent (the one main action on a view), neutral (default),
// danger (removal), quiet (text only, for low emphasis).
export function button({ label, tone = 'neutral', onClick, type = 'button', disabled = false, className = '' } = {}) {
  const node = el('button', {
    className: `btn btn--${tone} ${className}`.trim(),
    text: label,
    attrs: { type, disabled },
    on: { click: onClick },
  });
  return press(node);
}

// A square 48 px target with an icon and an accessible name.
export function iconButton({ icon, label, onClick, tone = 'neutral', disabled = false, className = '' } = {}) {
  const node = el('button', {
    className: `icon-btn icon-btn--${tone} ${className}`.trim(),
    attrs: { type: 'button', 'aria-label': label, title: label, disabled },
    on: { click: onClick },
  }, iconElement(icon));
  return press(node);
}

// A switch row. The whole row is the target, so it is easy to hit on a phone.
export function toggle({ label, caption = null, checked, onChange }) {
  const input = el('button', {
    className: 'switch',
    attrs: { type: 'button', role: 'switch', 'aria-checked': checked ? 'true' : 'false', 'aria-label': label },
  }, el('span', { className: 'switch-knob' }));
  const row = el('div', { className: 'row row--switch' }, el('div', { className: 'row-text' }, el('span', { className: 'row-label', text: label }), caption ? el('span', { className: 'row-caption', text: caption }) : null), input);
  const flip = () => {
    const next = input.getAttribute('aria-checked') !== 'true';
    input.setAttribute('aria-checked', next ? 'true' : 'false');
    onChange(next);
  };
  input.addEventListener('click', (event) => {
    event.stopPropagation();
    flip();
  });
  row.addEventListener('click', (event) => {
    if (event.target === input) return;
    flip();
  });
  return row;
}

// Loading, empty and error states share one layout: a title, one plain sentence and an optional action.
export function stateView({ title, body = '', action = null } = {}) {
  return el('div', { className: 'state', attrs: { role: 'status' } },
    el('h2', { className: 'state-title', text: title }),
    body ? el('p', { className: 'state-body', text: body }) : null,
    action ? el('div', { className: 'state-action' }, action) : null);
}
