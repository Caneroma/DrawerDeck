// The info tile (1 by 1 or 2 by 1) on the Deck: a short text or number, sunk into the page, and nothing happens when it is
// touched. Its name is at the top, the value large under it, the PC's line under that, and a meter for a reading that has one
// (a 2 by 1 tile). It says what the PC sends (deck/info-model.js). A city's time and a line with "ago" count on: the tile is
// painted again once in a while while it is shown, and halt() stops that when the Deck is left.
import { h, setText } from '../look/core.js';
import { infoView } from './info-model.js';

const TICK_MS = 15_000;

/**
 * Returns { el, paint({ name, info, pcNow, online }), halt() }. `pcNow` is the PC's clock at the time of the list, and the
 * device counts on from the moment it was painted (`receivedAt`, this device's Date.now()).
 */
export function createInfoTile({ id }) {
  const tn = h('span', { class: 'tn' });
  const tv = h('b', { class: 'tv num' });
  const tmeter = h('span', { class: 'tmeter' }, h('i'));
  const tl = h('span', { class: 'tl' });
  const lamp = h('i', { class: 'lamp', 'aria-hidden': 'true' });
  const body = h('span', { class: 'tbody' }, tn, tv, tmeter, tl);
  const el = h('div', { class: 'key itile', 'data-id': id, role: 'group' }, h('span', { class: 'cap' }, lamp, body));
  let input = null;
  let receivedAt = 0;
  let ticker = null;

  function paint() {
    if (!input) return;
    const nowMs = Date.now();
    const pcNow = input.pcNow > 0 ? input.pcNow + (nowMs - receivedAt) : 0;
    const v = infoView({ name: input.name, info: input.info, pcNow, nowMs, online: input.online });
    el.dataset.state = v.state;
    el.classList.toggle('offline', v.dim && !input.online);
    el.setAttribute('aria-label', [v.name, v.value, v.line].filter(Boolean).join(', '));
    setText(tn, v.name);
    setText(tv, v.value);
    setText(tl, v.line);
    if (v.meter === null) tmeter.hidden = true;
    else { tmeter.hidden = false; tmeter.style.setProperty('--v', String(v.meter)); }
    tick(v.tick);
  }

  // the words that count on are painted again once in a while, and only while they are counting
  function tick(on) {
    if (on && ticker === null) ticker = setInterval(paint, TICK_MS);
    else if (!on && ticker !== null) { clearInterval(ticker); ticker = null; }
  }

  return {
    el,
    /** Paints the tile from the PC's state of the button: its name, its reading (MacroState.info) and whether the PC is there. */
    paint(next) {
      input = { name: next.name ?? '', info: next.info, pcNow: next.pcNow ?? 0, online: next.online !== false };
      receivedAt = Date.now();
      paint();
    },
    halt() { tick(false); },
  };
}
