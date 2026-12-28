// The info tile (1 by 1 or 2 by 1) on the Deck: a short text or number, sunk into the page, and nothing happens when it is
// touched. Its name is at the top, the value large under it, the PC's line under that, and a meter for a reading that has one
// (a 2 by 1 tile). It says what the PC sends (deck/info-model.js). A city's time and a line with "ago" count on: the tile is
// painted again once in a while while it is shown, and halt() stops that when the Deck is left.
// A game (a button of another program with a picture of its own, deck/app-model.js) is the same tile with the picture filling the
// face: a tap runs it (`acts`, `onTap`), a lit one has a ring and its lamp, a running one counts its time in its line, a dimmed one
// lies flat. The other buttons of programs are keys (deck/deck.js).
import { h, setText, drawIcon, press } from '../look/core.js';
import { infoView } from './info-model.js';
import { toneOf, PICTURE_COLOUR } from './conn-model.js';
import { startedText, noBreak } from './app-model.js';

const SOFT = '#A3B0CB';

const TICK_MS = 15_000;
const COUNT_MS = 1_000;   // a running state's time is painted every second

/**
 * Returns { el, paint({ name, info, pcNow, online, picture, acts, art }), halt() }. `pcNow` is the PC's clock at the time of the
 * list, and the device counts on from the moment it was painted (`receivedAt`, this device's Date.now()). `onTap(id)` runs when
 * the tile is touched; a tile that does nothing ignores it (`acts` false).
 */
export function createInfoTile({ id, onTap = () => {} }) {
  const tn = h('span', { class: 'tn' });
  const tv = h('b', { class: 'tv num' });
  const tmeter = h('span', { class: 'tmeter' }, h('i'));
  const tl = h('span', { class: 'tl' });
  const lamp = h('i', { class: 'lamp', 'aria-hidden': 'true' });
  const ic = h('span', { class: 'ic', 'aria-hidden': 'true' });   // the picture of a tile that has one (the Internet tile's globe)
  const art = h('img', { class: 'art', alt: '', hidden: true });  // a game's picture: it fills the face
  const body = h('span', { class: 'tbody' }, tn, tv, tmeter, tl);
  const el = h('div', { class: 'key itile', 'data-id': id, role: 'group' }, h('span', { class: 'cap' }, art, lamp, ic, body));
  let input = null;
  let receivedAt = 0;
  let ticker = null;
  let period = 0;

  press(el, { tap: () => { if (input?.acts) onTap(id); } });

  function paint() {
    if (!input) return;
    const nowMs = Date.now();
    const pcNow = input.pcNow > 0 ? input.pcNow + (nowMs - receivedAt) : 0;
    const info = input.info;
    const v = infoView({ name: input.name, info, pcNow, nowMs, online: input.online });
    // a running state's time is counted in the line: "Playing 1:14"
    const counting = input.acts && info?.lit === true ? startedText(info.startedMs, pcNow, { full: false }) : '';
    const line = noBreak([v.line, counting].filter(Boolean).join(' '));
    const value = input.acts && !info?.value ? '' : v.value;
    el.dataset.state = v.state;
    el.dataset.lit = info?.lit === true ? '1' : '0';
    el.classList.toggle('acts', input.acts === true);
    el.classList.toggle('dim', info?.dimmed === true);
    el.classList.toggle('offline', v.dim && !input.online);
    el.setAttribute('aria-disabled', String(el.classList.contains('dim')));
    el.setAttribute('aria-label', [v.name, value, line].filter(Boolean).join(', '));
    setText(tn, v.name);
    setText(tv, value);
    el.classList.toggle('long', value.length > 8);   // a longer value is set smaller, so that it fits a 1 by 1 tile
    setText(tl, line);
    el.classList.toggle('noline', !line);   // no line: the name may take two lines (new-buttons.css)
    art.hidden = !input.art;
    if (input.art && art.getAttribute('src') !== input.art) art.src = input.art;
    el.classList.toggle('art', Boolean(input.art));
    ic.hidden = Boolean(input.art) || !input.picture;
    if (input.picture && !input.art) drawIcon(ic, input.picture);
    const tone = toneOf(info?.tone);
    el.dataset.tone = tone;
    el.style.setProperty('--b', PICTURE_COLOUR[tone] ?? SOFT);
    if (v.meter === null) tmeter.hidden = true;
    else { tmeter.hidden = false; tmeter.style.setProperty('--v', String(v.meter)); }
    tick(counting ? COUNT_MS : v.tick ? TICK_MS : 0);
  }

  // the words that count on are painted again while they count: a running time every second, a city's time or "ago" every 15 s
  function tick(ms) {
    if (ms === period) return;
    if (ticker !== null) clearInterval(ticker);
    ticker = ms > 0 ? setInterval(paint, ms) : null;
    period = ms;
  }

  return {
    el,
    /** Paints the tile from the PC's state of the button: its name, its reading (MacroState.info) and whether the PC is there. */
    paint(next) {
      input = {
        name: next.name ?? '', info: next.info, pcNow: next.pcNow ?? 0, online: next.online !== false,
        picture: next.picture ?? null, acts: next.acts === true, art: next.art ?? null,
      };
      receivedAt = Date.now();
      paint();
    },
    halt() { tick(0); },
  };
}
