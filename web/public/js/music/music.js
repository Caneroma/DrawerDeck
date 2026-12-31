// The Media page: a card for each thing that plays on the PC, side by side, moved by the finger; under them the row of
// their logos, and the volume. The card in front is the one the PC has chosen; settling on another one chooses it.
// The rules are in deck/player.js, a card and its logo button in media-card.js, the look in css/client.css (.p-music).
import { h, setText, drawIcon, spring, rubber, speedometer, clamp, cancelPress } from '../look/core.js';
import { volumeRow } from '../deck/music-parts.js';
import { createArtBook, createMediaCard, createPip } from './media-card.js';

const TICK_MS = 250;    // the position moves 4 times a second while it plays
const SLOP = 8;         // px a finger moves before it is a swipe
const FAR = 0.28;       // of a card: a slower swipe this long goes on to the next
const FLICK = 450;      // px per second: a faster one goes on however short
// the words when there is no card
const WORDS = {
  nothing: ['Nothing is playing', 'Start a song or a video on your PC. It shows up here by itself.'],
  cannot: ['Media is not available', 'DrawerDeck cannot see what is playing. Quit it on your PC and open it again.'],
  loading: ['', ''],
};

/** `store` is the app store; `player` is the one the Deck shares (deck/player.js, made in ui/shell.js).
 *  Returns { el, show, hide }. */
export function createMusic({ store, player }) {
  const online = () => store.getState().connection === 'ready';
  const book = createArtBook();
  const sources = () => player.sources({ wide: book.wide });
  let showing = false, unsubscribe = null, ticker = null;
  const cards = new Map(), pips = new Map();   // by source id
  let ids = [];             // the sources, in the PC's order
  let front = null;         // the id of the card the strip rests on or is going to
  let at = 0;               // its place in `ids`
  let p = 0;                // where the strip is, in cards
  let run = null;           // the spring on its way
  let finger = null;        // the finger on the strip
  let scrolled = '';        // the row was last brought to show this one

  const stage = h('div', { class: 'm-stage' });
  const noneIcon = h('span', { class: 'ic' }), noneTitle = h('h2'), noneText = h('p');
  const none = h('div', { class: 'm-none' }, noneIcon, noneTitle, noneText);
  const strip = h('div', { class: 'm-strip', role: 'tablist', 'aria-label': 'What plays' });
  const vol = volumeRow({ player, away: () => !online() || player.view().kind === 'loading' });
  const el = h('section', { class: 'page p-music', hidden: true }, stage, none, strip, vol.el);

  // ---- the strip: only transforms and the shade of the side cards change while it moves
  function step() {
    const card = cards.get(front);
    return card ? card.el.offsetWidth * 0.96 + (parseFloat(getComputedStyle(stage).getPropertyValue('--gap')) || 12) : 0;
  }
  function place() {
    const s = step();
    ids.forEach((id, i) => {
      const card = cards.get(id), d = i - p, far = Math.min(1, Math.abs(d));
      card.el.style.transform = `translateX(${d * s}px) scale(${1 - 0.08 * far})`;
      card.dim.style.opacity = 0.45 * far;
      card.el.inert = i !== at;
    });
  }
  function stop() {
    run?.stop();
    run = null;
  }
  function go(to, v = 0) {
    at = to;
    front = ids[to];
    stop();
    const s = step();
    if (!s) { p = to; return place(); }
    let settled = false;
    const moving = spring({
      from: p * s, to: to * s, v, damping: 0.9, response: 0.36,
      step: (x) => { p = x / s; place(); },
      done: () => { settled = true; run = null; },
    });
    if (!settled) run = moving;
  }
  // a card the person picked: the strip goes there and the PC is told, once
  function pick(to, v = 0) {
    go(clamp(to, 0, ids.length - 1), v);
    const sent = player.choose(front);
    paint();
    sent.then(paint);
  }
  // after news: the card in front stays in front when others come or go; another choice is followed, but not while a
  // finger is on the strip
  function aim(want) {
    const now = ids.indexOf(front);
    if (now < 0) {
      stop();
      finger = finger && { ...finger, going: false, dead: true };
      at = p = want;
      front = ids[want];
    } else {
      const shift = now - at;
      at = now;
      p += shift;
      if (finger?.going) { finger.base += shift; finger.from += shift * step(); }
      else if (!finger && want !== at) return go(want);
      else if (shift && run) return go(at);
    }
    place();
  }

  // ---- the finger: across is the strip's, up and down stays the page's; the position slider is never a swipe
  function down(e) {
    if (finger || e.button || ids.length === 0) return;
    finger = { id: e.pointerId, x: e.clientX, y: e.clientY, going: false, dead: e.target.closest('.pos') !== null };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', up);
  }
  function move(e) {
    if (e.pointerId !== finger?.id || finger.dead) return;
    if (!finger.going) {
      const dx = Math.abs(e.clientX - finger.x), dy = Math.abs(e.clientY - finger.y);
      if (dy > SLOP && dy > dx) { finger.dead = true; return; }
      if (dx < SLOP || ids.length < 2) return;
      stop();
      cancelPress();
      stage.setPointerCapture(e.pointerId);
      stage.classList.add('dragging');
      // from where the strip is now, so that one caught on its way does not jump
      Object.assign(finger, { going: true, base: at, x: e.clientX, from: p * step(), speed: speedometer() });
    }
    const s = step(), end = (ids.length - 1) * s, x = finger.from - (e.clientX - finger.x);
    finger.speed.add(-e.clientX);
    p = (x < 0 ? -rubber(-x, s) : x > end ? end + rubber(x - end, s) : x) / s;
    place();
  }
  function letGo() {
    finger = null;
    removeEventListener('pointermove', move);
    removeEventListener('pointerup', up);
    removeEventListener('pointercancel', up);
    stage.classList.remove('dragging');
  }
  function up(e) {
    if (e.pointerId !== finger?.id) return;
    const g = finger;
    letGo();
    if (!g.going) return paint();   // news that waited for the finger
    const s = step(), v = g.speed.get(), moved = (p - g.base) * s;
    const way = Math.sign(v || moved);
    const on = e.type === 'pointerup' && (Math.abs(moved) > FAR * s || Math.abs(v) > FLICK) && way === Math.sign(moved);
    pick(g.base + (on ? way : 0), v);
  }
  stage.addEventListener('pointerdown', down);
  strip.addEventListener('keydown', (e) => {
    const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!d) return;
    e.preventDefault();
    pick(at + d);
    pips.get(front)?.el.focus();
  });

  // ---- paint: every change lands here
  // the cards and the row follow the list; an element is moved only when its place changed
  function follow(list) {
    ids = list.map((d) => d.id);
    for (const [map, box, make] of [
      [cards, stage, () => createMediaCard({ store, player, book, changed: paint })],
      [pips, strip, (id) => createPip({ store, tap: () => pick(ids.indexOf(id)) })],
    ]) {
      for (const [id, item] of map) if (!ids.includes(id)) { item.el.remove(); map.delete(id); }
      ids.forEach((id, i) => {
        if (!map.has(id)) map.set(id, make(id));
        const node = map.get(id).el;
        if (box.children[i] !== node) box.insertBefore(node, box.children[i] ?? null);
      });
    }
  }

  function paint() {
    if (!showing) return;
    const on = online();
    const list = sources(), v = player.view();
    el.dataset.kind = list.length ? 'track' : v.kind === 'track' ? 'nothing' : v.kind;
    el.classList.toggle('offline', !on);
    el.inert = !on;
    const words = WORDS[el.dataset.kind];
    if (words) {
      drawIcon(noneIcon, el.dataset.kind === 'cannot' ? 'warning' : 'play');
      setText(noneTitle, words[0]);
      setText(noneText, words[1]);
    }
    follow(list);
    const solo = list.length < 2;
    el.classList.toggle('solo', solo);
    strip.hidden = solo;
    for (const d of list) cards.get(d.id).paint(d);
    if (list.length) aim(Math.max(0, list.findIndex((d) => d.chosen)));
    else { stop(); letGo(); front = null; }
    list.forEach((d, i) => pips.get(d.id).paint(d, { index: i, count: list.length, selected: i === at }));
    // more than fit: the row scrolls, and the one in front is brought into view when it changes
    const now = `${front} ${ids.length}`;
    if (!solo && now !== scrolled) {
      scrolled = now;
      const pip = pips.get(front).el;
      strip.scrollLeft = pip.offsetLeft - (strip.clientWidth - pip.offsetWidth) / 2;
    }
    vol.update();
    // while nothing is known the volume row is flat: a finger on it does nothing and does not buzz
    vol.mute.setAttribute('aria-disabled', String(v.kind === 'loading'));
    vol.wheel.setAttribute('aria-disabled', String(v.kind === 'loading'));
    // the position runs on its own only while the card in front plays and the page is on show
    if (list.length && v.playing && on) { if (ticker === null) ticker = setInterval(tick, TICK_MS); }
    else if (ticker !== null) { clearInterval(ticker); ticker = null; }
  }
  function tick() {
    const d = sources().find((x) => x.chosen);
    if (d) cards.get(d.id)?.position(d);
  }

  // the sizes change the step between the cards; a short stage sets the card tighter
  new ResizeObserver(() => {
    el.classList.toggle('low', stage.clientHeight < 340);
    scrolled = '';
    if (showing) paint();
  }).observe(stage);

  function show() {
    if (showing) return;
    showing = true;
    el.hidden = false;
    front = null;   // the strip is just there, without a trip
    scrolled = '';
    unsubscribe = store.subscribe(paint);
    store.watch('media');
    paint();
  }
  function hide() {
    if (!showing) return;
    showing = false;
    unsubscribe?.();
    unsubscribe = null;
    store.unwatch('media');
    clearInterval(ticker);
    ticker = null;
    stop();
    letGo();
    vol.halt();   // a roll that is still on ends here: the Deck shows the same number
    el.hidden = true;
  }
  return { el, show, hide };
}
