// The tile of a connection (deck/conn-model.js; the look is docs/mockups/step-36): sunk, with no side and no lamp. One by one: the
// value, the name and the PC's line, the picture small in the top right corner. Two by one: the picture and the name at the top,
// then the value, the line and a meter. A tile with rows is a button with an arrow pointing down: a tap calls onOpen(id), and its
// sheet is deck/info-sheet.js. A tile without rows is not pressed at all. The words that count on are painted again every 15 s
// while the tile is shown; halt() stops that when the Deck is left.
import { h, setText, drawIcon, press } from '../look/core.js';
import { connectionView, PICTURE_COLOUR } from './conn-model.js';

const TICK_MS = 15_000;
const SOFT = '#A3B0CB';

/**
 * Returns { el, paint({ name, picture, info, pcNow, online, wide }), halt() }. `paint` returns the view the tile shows (its rows
 * are the sheet's). `pcNow` is the PC's clock at the time of the list; the tile counts on from the moment it was painted.
 */
export function createConnTile({ id, onOpen = () => {} }) {
  const ic = h('span', { class: 'ic', 'aria-hidden': 'true' });
  const tn = h('span', { class: 'tn' });
  const tv = h('b', { class: 'tv num' });
  const tl = h('span', { class: 'tl' });
  const tmeter = h('span', { class: 'tmeter' }, h('i'));
  const arr = h('span', { class: 'arr', 'aria-hidden': 'true' });
  drawIcon(arr, 'caret-down');
  const row1 = h('span', { class: 'row1' }, ic, tn);     // a 2 by 1 tile: the picture and the name at the top
  const row0 = h('span', { class: 'row0' }, tv, ic);     // a 1 by 1 tile: the value and the picture, so that they never overlap
  const cap = h('span', { class: 'cap' });
  const el = h('div', { class: 'key ctile', 'data-id': id }, cap);
  let input = null;
  let view = null;
  let receivedAt = 0;
  let ticker = null;
  let wideNow = null;      // the size the children were last put in: they are put in again when it changes
  let pressed = false;

  // the children in the order they are read: 1 by 1 the value and the picture first, 2 by 1 the picture and the name first
  // the picture is put in the row of its size (a DOM element is in one place only, so each row takes it again)
  function arrange(wide) {
    if (wide === wideNow) return;
    wideNow = wide;
    if (wide) {
      row1.replaceChildren(ic, tn);
      cap.replaceChildren(row1, tv, tl, tmeter, arr);
    } else {
      row0.replaceChildren(tv, ic);
      cap.replaceChildren(row0, tn, tl, tmeter, arr);
    }
  }
  // the tile is a button only while it has rows: then it takes a focus and a press, and not before
  function buttonness(on) {
    if (on && !pressed) {
      pressed = true;
      press(el, { tap: () => { if (view?.rows.length) onOpen(id); } });
    }
    if (on) {
      el.setAttribute('role', 'button');
      el.setAttribute('tabindex', '0');
    } else {
      el.removeAttribute('role');
      el.removeAttribute('tabindex');
    }
    arr.hidden = !on;
  }

  function paint() {
    if (!input) return null;
    const nowMs = Date.now();
    const pcNow = input.pcNow > 0 ? input.pcNow + (nowMs - receivedAt) : 0;
    view = connectionView({ name: input.name, picture: input.picture, info: input.info, pcNow, nowMs, online: input.online });
    arrange(input.wide === true);
    el.classList.toggle('wide', input.wide === true);
    el.classList.toggle('long', view.value.length > 11);
    el.classList.toggle('vlong', view.value.length > 2);   // a value of more than two characters is set smaller
    el.classList.toggle('waits', view.outline === 'waits');
    el.classList.toggle('failed', view.outline === 'failed');
    el.classList.toggle('offline', view.offline);
    el.classList.toggle('rows', view.rows.length > 0);
    el.dataset.s = view.state === 'off' ? 'off' : view.dim ? 'old' : 'ok';
    el.dataset.tone = view.tone;
    el.style.setProperty('--b', PICTURE_COLOUR[view.tone] ?? SOFT);
    drawIcon(ic, view.picture);
    setText(tn, view.name);
    setText(tv, view.value);
    tv.hidden = view.value === '';
    setText(tl, view.line);
    tl.hidden = view.line === '';
    el.classList.toggle('noline', view.line === '');   // no line: a 1 by 1 name may take two lines (new-buttons.css)
    if (view.meter === null) tmeter.hidden = true;
    else { tmeter.hidden = false; tmeter.style.setProperty('--v', String(view.meter)); }
    buttonness(view.rows.length > 0);
    const words = [view.name, view.value, view.line].filter(Boolean).join(', ');
    el.setAttribute('aria-label', view.rows.length > 0 ? `${words}. Opens a list` : words);
    tick(view.tick);
    return view;
  }

  // the words that count on (a line that says "2 min ago") are painted again once in a while, and only while they count
  function tick(on) {
    if (on && ticker === null) ticker = setInterval(paint, TICK_MS);
    else if (!on && ticker !== null) { clearInterval(ticker); ticker = null; }
  }

  return {
    el,
    paint(next) {
      input = { name: next.name ?? '', picture: next.picture ?? 'star', info: next.info, pcNow: next.pcNow ?? 0, online: next.online !== false, wide: next.wide === true };
      receivedAt = Date.now();
      return paint();
    },
    halt() { tick(false); },
  };
}
