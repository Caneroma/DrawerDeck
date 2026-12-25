// The box that says the PC does not answer. It is a box under the header on every tab, not a page: on the Deck it
// takes the place of the readings. The shell shows it (join/model.js says when); "Connect again" is the shell's.
import { h, button } from '../look/core.js';

export function createAway({ onAgain }) {
  // hidden until the shell says the PC does not answer
  const el = h('div', { class: 'gone', role: 'status', hidden: true },
    h('div', { class: 'away-words' },
      h('b', {}, 'Your PC does not answer'),
      h('p', { class: 'soft' }, 'Is it on, with DrawerDeck open? Is this device in the same Wi-Fi? If the PC changed its Wi-Fi, connect again with the code.')),
    button({ label: 'Connect again', tap: onAgain }));
  return { el };
}
