// The question before something drastic: the question, a line that nothing happens until the red button, the red button
// named after the action, and Cancel. Used by the Deck (run a button) and the PC page (sleep, restart, turn off).
import { h, button, sheet } from '../look/core.js';

const NOTHING_YET = 'Nothing happens until you press the red button.';

/** Opens the question inside `root`. `note` is the line under it (nothing happens until the red button by default).
 *  `onGo()` runs after the red button, once the sheet has closed; `onClose()` runs when it shuts without the red button
 *  (Cancel, a tap beside it, Esc). Returns close(). */
export function askSheet({ root, question, note = NOTHING_YET, action, onGo, onClose = () => {} }) {
  let close = () => {}, answered = false;
  const body = h('div', { class: 'ask' },
    h('h2', {}, question),
    h('p', { class: 'soft' }, note),
    h('div', { class: 'duo' },
      button({ label: action, color: 'coral', lit: true, tap: () => { answered = true; close(); onGo(); } }),
      button({ label: 'Cancel', tap: () => close() })));
  close = sheet(root, question, body, { onClose: () => { if (!answered) onClose(); } });
  return close;
}
