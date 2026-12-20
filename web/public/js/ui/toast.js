// Toasts for short messages. Each toast leaves on its own (see toast-timer.js for the rules):
// 3 s for information, 6 s for errors, never past 10 s even when hovered or focused.
import { el } from './dom.js';
import { createToastTimer } from './toast-timer.js';
import { copy } from './copy.js';

const TICK_MS = 250;

export function createToaster(region) {
  function show(message, kind = 'info') {
    const timer = createToastTimer({ kind, now: Date.now() });
    const node = el('button', {
      className: `toast toast--${kind === 'error' ? 'error' : 'info'}`,
      attrs: { type: 'button', role: kind === 'error' ? 'alert' : 'status', title: copy.toast.dismiss },
      text: message,
    });
    let handle = null;
    const dismiss = () => {
      clearInterval(handle);
      node.remove();
    };
    node.addEventListener('click', dismiss);
    node.addEventListener('pointerenter', () => timer.pause(Date.now()));
    node.addEventListener('pointerleave', () => timer.resume(Date.now()));
    node.addEventListener('focusin', () => timer.pause(Date.now()));
    node.addEventListener('focusout', () => timer.resume(Date.now()));
    region.appendChild(node);
    handle = setInterval(() => {
      if (timer.isExpired(Date.now())) dismiss();
    }, TICK_MS);
    return dismiss;
  }
  return { show };
}
