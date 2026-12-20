// A bottom sheet for Settings. Escape and the close button dismiss it, focus moves in on open
// and returns to the opener on close. The sheet is capped at 560 px wide.
import { el } from './dom.js';
import { iconButton } from './components.js';

export function openSheet({ title, content, onClose = () => {}, closeLabel = 'Close' }) {
  const opener = document.activeElement;
  const titleId = 'sheet-title';
  const close = el('div', { className: 'sheet-close' }, iconButton({ icon: 'close', label: closeLabel, onClick: () => dismiss() }));
  const panel = el('div', {
    className: 'sheet',
    attrs: { role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': titleId, tabindex: '-1' },
  },
  el('header', { className: 'sheet-head' }, el('h2', { className: 'sheet-title', attrs: { id: titleId }, text: title }), close),
  el('div', { className: 'sheet-body' }, content));
  const scrim = el('div', { className: 'sheet-scrim', on: { click: () => dismiss() } });
  const host = el('div', { className: 'sheet-host' }, scrim, panel);
  document.body.appendChild(host);
  requestAnimationFrame(() => host.classList.add('is-open'));

  let done = false;
  function dismiss() {
    if (done) return;
    done = true;
    document.removeEventListener('keydown', onKey);
    host.classList.remove('is-open');
    setTimeout(() => {
      host.remove();
      if (opener && typeof opener.focus === 'function') opener.focus();
    }, 200);
    onClose();
  }
  function onKey(event) {
    if (event.key === 'Escape') dismiss();
  }
  document.addEventListener('keydown', onKey);
  // Focus the panel itself, so no control shows a focus ring the moment the sheet opens.
  panel.focus({ preventScroll: true });
  return { close: dismiss, panel };
}

