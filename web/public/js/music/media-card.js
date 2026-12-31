// One source on the Media page: a card in the colors of its cover, with its picture, words, position and five keys,
// and the logo button of the same source in the row under the cards. What they show comes from player.sources();
// the look is in css/client.css (.p-music).
import { h, setText, drawIcon, press } from '../look/core.js';
import { createCover, positionSlider } from '../deck/music-parts.js';
import { iconFor } from '../deck/player.js';
import { MEDIA_SKIP_MS } from '../pages/media-format.js';
import { coverColor, cardColors } from './cover-colors.js';

const WIDE = 1.3;       // a picture wider than this is wide
const KEPT = 24;        // how many covers' colors are remembered
const PIXELS = 40;      // the cover is read at this size

/** What was learnt from a cover, once for each artworkId: its colors and whether it is wide. */
export function createArtBook() {
  const book = new Map();
  return {
    get: (id) => book.get(id),
    wide: (id) => book.get(id)?.wide === true,
    /** `image` is the loaded cover. False when it was known already. */
    learn(id, image, ratio) {
      if (book.has(id)) return false;
      let color = null;
      try {
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = PIXELS;
        const g = canvas.getContext('2d', { willReadFrequently: true });
        g.drawImage(image, 0, 0, PIXELS, PIXELS);
        color = cardColors(coverColor(g.getImageData(0, 0, PIXELS, PIXELS).data));
      } catch { /* a picture that cannot be read keeps the panel color */ }
      book.set(id, { color, wide: ratio > WIDE });
      if (book.size > KEPT) book.delete(book.keys().next().value);
      return true;
    },
  };
}

// three bars that move while it plays
const bars = () => h('i', { class: 'm-eq', 'aria-hidden': 'true' }, h('b'), h('b'), h('b'));
const logoBox = (store) => { const logo = createCover({ store }); logo.el.classList.add('m-logo'); return logo; };

/** `changed` asks the page to paint again. Returns { el, dim, paint(source), position(source) }. */
export function createMediaCard({ store, player, book, changed }) {
  let data = null;
  const art = createCover({
    store,
    // only a cover gives colors; without one the same place shows the logo
    onShape: (ratio, image) => { if (image && data?.artworkId && book.learn(data.artworkId, image, ratio)) changed(); },
  });
  art.el.classList.add('m-art');
  const logo = logoBox(store);
  const app = h('span', { class: 'm-app' }), eq = bars();
  const ttl = h('h2'), artist = h('p');
  const pos = positionSlider({ player, changed });
  // only the card in front takes a press: what it sends goes to the source the PC has chosen
  const key = (cls, tap) => press(h('button', { type: 'button', class: `m-key ${cls}` }, h('span', { class: 'ic' })), {
    tap: () => { if (data?.chosen) { tap(); changed(); } },
  });
  // the outer two: shuffle and repeat, or ten seconds back and forward
  const shuf = key('flat', () => (data.sides === 'skip' ? player.skip(-MEDIA_SKIP_MS) : player.toggleShuffle()));
  const rep = key('flat', () => (data.sides === 'skip' ? player.skip(MEDIA_SKIP_MS) : player.toggleRepeat()));
  const prev = key('', () => player.previous());
  const play = key('play', () => player.playPause());
  const next = key('', () => player.next());
  const dim = h('i', { class: 'm-dim', 'aria-hidden': 'true' });
  const el = h('article', { class: 'm-card' }, art.el,
    h('header', { class: 'm-tab' }, logo.el, app, eq),
    h('div', { class: 'm-low' },
      h('div', { class: 'm-words' }, ttl, artist),
      h('div', { class: 'm-pos' }, pos.el, h('div', { class: 'm-times' }, pos.gone, pos.left)),
      h('div', { class: 'm-keys' }, shuf, prev, play, next, rep)),
    dim);

  function set(button, icon, label, can) {
    drawIcon(button.querySelector('.ic'), icon);
    button.setAttribute('aria-label', label);
    button.setAttribute('aria-disabled', String(!can));
  }

  let colored = [];
  function paint(d) {
    data = d;
    el.setAttribute('aria-label', `${d.title}, ${d.app || d.name}`);
    setText(app, d.app ? `${d.name} in ${d.app}` : d.name);
    logo.set({ artworkId: d.logoId, icon: iconFor(d.name) });
    el.classList.toggle('nocover', !d.artworkId);
    art.set({ artworkId: d.artworkId || d.logoId, icon: d.icon });
    const known = d.artworkId ? book.get(d.artworkId) : null;
    el.classList.toggle('wide', known?.wide === true);
    for (const name of colored) el.style.removeProperty(name);
    colored = Object.keys(known?.color ?? {});
    for (const name of colored) el.style.setProperty(name, known.color[name]);
    setText(ttl, d.title);
    setText(artist, d.artist);
    eq.hidden = !d.playing;
    const skip = d.sides === 'skip';
    for (const [b, on, pic, name, pic10, name10, can] of [
      [shuf, d.shuffle, 'shuffle', 'Shuffle', 'clock-counter-clockwise', 'Back 10 seconds', d.can.shuffle],
      [rep, d.repeat, 'repeat', 'Repeat', 'clock-clockwise', 'Forward 10 seconds', d.can.repeat],
    ]) {
      set(b, skip ? pic10 : pic, skip ? name10 : name, skip ? d.can.skip : can);
      if (skip) b.removeAttribute('aria-pressed'); else b.setAttribute('aria-pressed', String(on));
    }
    set(play, d.playing ? 'pause' : 'play', d.playing ? 'Pause' : 'Play', d.can.play);
    set(prev, 'skip-back', 'Previous', d.can.previous);
    set(next, 'skip-forward', 'Next', d.can.next);
    pos.update(d);
  }
  return { el, dim, paint, position: (d) => { data = d; pos.update(d); } };
}

/** The button of a source in the row: its logo, its name when it is in front, bars while it plays. */
export function createPip({ store, tap }) {
  const logo = logoBox(store);
  const name = h('span', { class: 'nm' }), eq = bars();
  const el = press(h('button', { type: 'button', role: 'tab', class: 'm-pip' }, logo.el, name, eq), { tap });
  function paint(d, { index, count, selected }) {
    logo.set({ artworkId: d.logoId, icon: iconFor(d.name) });
    setText(name, d.name);
    eq.hidden = !d.playing;
    el.setAttribute('aria-selected', String(selected));
    el.tabIndex = selected ? 0 : -1;
    el.setAttribute('aria-label', [d.title, d.artist, d.name, `${index + 1} of ${count}`].filter(Boolean).join(', '));
  }
  return { el, paint };
}
