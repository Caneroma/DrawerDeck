// The Music page: the picture, its title and player, the position, five buttons and the volume. The picture
// takes the shape of what plays: square, or wide (wider than 1.3 to 1); the controls travel with it. The rules
// are in deck/player.js, the parts it shares with the Deck in deck/music-parts.js, the look in look/core.js.
import { h, setText, drawIcon, button, menu, spring, calm } from '../look/core.js';
import { createCover, volumeRow, positionSlider } from '../deck/music-parts.js';
import { MEDIA_SKIP_MS } from '../pages/media-format.js';

const TICK_MS = 250;    // the position moves 4 times a second while it plays
const WIDE = 1.3;       // a picture wider than this is wide
// the words of nothing playing and of a PC that cannot report it; a track has its own
const WORDS = {
  nothing: ['Nothing playing', 'Play something on your PC and it shows up here.'],
  cannot: ['Music is not available', 'DrawerDeck cannot see what is playing. Quit it on your PC and open it again.'],
};

/** `root` holds the sheets and the list; `store` is the app store; `kept` is deck/kept.js; `player` is the one the Deck
 *  shares (deck/player.js, made in ui/shell.js). Returns { el, show, hide }. */
export function createMusic({ root, store, kept, player }) {
  const online = () => store.getState().connection === 'ready';
  let showing = false, unsubscribe = null, ticker = null, shutMenu = () => {};
  // square: nothing, cannot or loading is showing. quiet: the page has just gone between a song and one of those, so
  // the picture that comes next is just there, without a trip (the picture of a song may arrive later than the words)
  let wide = false, square = true, quiet = false, view = player.view(), trip = null, pageSize = '';

  // ---- the picture: its place in the layout stays, and the picture inside it travels
  const place = h('div', { class: 'cover big' });
  const cover = createCover({ store, onShape: (ratio) => reshape(ratio) });
  cover.el.classList.add('artbox');
  place.append(cover.el);

  // ---- the title, the player, the position and the buttons
  const ttl = h('p', { class: 'mt' }), artist = h('p', { class: 'ma soft' });
  const srcBtn = button({ label: ' ', cls: 'src', tap: openPlayers });
  srcBtn.setAttribute('aria-haspopup', 'listbox');
  srcBtn.setAttribute('aria-expanded', 'false');
  srcBtn.querySelector('.cap').append(h('span', { class: 'ic', icon: 'caret-down' }));
  const srcLb = srcBtn.querySelector('.lb');
  function openPlayers() {
    if (!online() || view.players.length === 0) return;
    shutMenu = menu(root, srcBtn, view.players.map((p) => ({ icon: p.icon, name: p.name, note: p.note, chosen: p.chosen })), {
      label: 'Player', onPick: (i) => { player.choose(view.players[i].id); paint(); },
    });
  }
  // what the finger does shows at once
  const pos = positionSlider({ player, changed: () => paint() });
  // the outer two: shuffle and repeat, or ten seconds back and forward when the player cannot shuffle or repeat
  const shuf = button({ icon: 'shuffle', square: true, color: 'violet', title: 'Shuffle', tap: () => { if (view.sides === 'skip') player.skip(-MEDIA_SKIP_MS); else player.toggleShuffle(); paint(); } });
  const rep = button({ icon: 'repeat', square: true, color: 'violet', title: 'Repeat', tap: () => { if (view.sides === 'skip') player.skip(MEDIA_SKIP_MS); else player.toggleRepeat(); paint(); } });
  const prev = button({ icon: 'skip-back', square: true, title: 'Previous', tap: () => { player.previous(); paint(); } });
  const play = button({ icon: 'play', square: true, color: 'cyan', title: 'Play', cls: 'bigplay', tap: () => { player.playPause(); paint(); } });
  const next = button({ icon: 'skip-forward', square: true, title: 'Next', tap: () => { player.next(); paint(); } });
  const vol = volumeRow({ player, away: () => !online() || player.view().kind === 'loading' });

  const trow = h('div', { class: 'trow' }, h('div', { class: 'tx' }, ttl, artist), srcBtn);
  const prow = h('div', { class: 'prow' }, pos.el, h('div', { class: 'times soft' }, pos.gone, pos.left));
  const mrow = h('div', { class: 'mrow' }, shuf, prev, play, next, rep);
  const el = h('section', { class: 'page p-music', hidden: true }, place, trow, prow, mrow, vol.el);
  const movers = [cover.el, trow, prow, mrow, vol.el];   // the picture is first: its height is the one that changes

  // ---- the arrangement: the picture grows from the box it has now into the new one, and the rest travels with it
  const boxes = () => {
    const o = el.getBoundingClientRect();
    return movers.map((m) => { const r = m.getBoundingClientRect(); return { x: r.left - o.left, y: r.top - o.top, w: r.width, h: r.height }; });
  };
  const arrive = () => { trip?.stop(); trip = null; movers.forEach((m) => { m.style.transform = m.style.width = m.style.height = ''; }); };
  function travel(from) {
    arrive();
    const to = boxes();
    if (calm() || from.every((a, i) => Math.abs(a.x - to[i].x) + Math.abs(a.y - to[i].y) + Math.abs(a.w - to[i].w) < 1)) return;
    const put = (p) => movers.forEach((m, i) => {
      const a = from[i], b = to[i], q = 1 - p / 100;
      m.style.transform = `translate(${(a.x - b.x) * q}px, ${(a.y - b.y) * q}px)`;
      if (m !== trow) m.style.width = b.w + (a.w - b.w) * q + 'px';   // a title that got narrower on the way would break into more lines
      if (m === cover.el) m.style.height = b.h + (a.h - b.h) * q + 'px';
    });
    put(0);
    trip = spring({ from: 0, to: 100, response: .42, step: put, done: arrive });
  }
  // the picture's shape decides the arrangement, and tells the cover which box the picture fills
  function reshape(ratio) {
    const from = showing && el.clientWidth && !quiet ? boxes() : null;
    quiet = false;
    wide = !square && ratio != null && ratio > WIDE;
    el.classList.toggle('wide', wide);
    if (from) travel(from); else arrive();
    if (showing) paint();   // the buttons and the sides follow the shape
    return wide ? 16 / 9 : 1;
  }
  // the room inside the page's padding, in px, for the picture's size; under 560 high the page is low
  new ResizeObserver(() => {
    const cs = getComputedStyle(el);
    el.style.setProperty('--pw', el.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight));
    el.style.setProperty('--ph', el.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom));
    el.classList.toggle('low', el.clientHeight < 560);
    const now = el.clientWidth + 'x' + el.clientHeight;
    if (now !== pageSize) { pageSize = now; arrive(); }
  }).observe(el);

  // ---- paint: every change lands here; only text, classes and styles are set
  function paint() {
    if (!showing) return;
    const on = online();
    const was = square;
    square = player.view().kind !== 'track';
    if (square !== was) quiet = true;
    const before = player.view();
    cover.set({ artworkId: before.artworkId, icon: before.kind === 'cannot' ? 'warning' : before.icon });
    if (square) { wide = false; el.classList.remove('wide'); }
    const v = view = player.view({ wide });
    el.dataset.kind = v.kind;
    el.classList.toggle('offline', !on);
    el.inert = !on;
    if (!on || square) shutMenu();
    const words = WORDS[v.kind];
    setText(ttl, words ? words[0] : v.title);
    setText(artist, words ? words[1] : v.artist);
    setText(srcLb, v.player || 'Player');
    srcBtn.setAttribute('aria-disabled', String(!on || v.players.length === 0));
    pos.update(v);
    const playing = !square && v.playing;
    const skip = v.sides === 'skip';
    for (const [b, lit, pic, name, pic10, name10, can] of [
      [shuf, v.shuffle, 'shuffle', 'Shuffle', 'clock-counter-clockwise', 'Back 10 seconds', v.can.shuffle],
      [rep, v.repeat, 'repeat', 'Repeat', 'clock-clockwise', 'Forward 10 seconds', v.can.repeat],
    ]) {
      const on2 = lit && !skip && !square;
      drawIcon(b.querySelector('.ic'), skip ? pic10 : pic);
      b.setAttribute('aria-label', skip ? name10 : name);
      b.classList.toggle('lit', on2);
      b.dataset.c = on2 ? 'violet' : 'slate';
      if (skip) b.removeAttribute('aria-pressed'); else b.setAttribute('aria-pressed', String(on2));
      b.setAttribute('aria-disabled', String(!(skip ? v.can.skip : can)));
    }
    drawIcon(play.querySelector('.ic'), playing ? 'pause' : 'play');
    play.classList.toggle('lit', playing);
    play.dataset.c = playing ? 'cyan' : 'slate';
    play.setAttribute('aria-label', playing ? 'Pause' : 'Play');
    for (const [b, can] of [[play, v.can.play], [prev, v.can.previous], [next, v.can.next]]) b.setAttribute('aria-disabled', String(!can));
    vol.update();
    // while nothing is known the volume row is flat: a finger on it does nothing and does not buzz
    vol.mute.setAttribute('aria-disabled', String(v.kind === 'loading'));
    vol.wheel.setAttribute('aria-disabled', String(v.kind === 'loading'));
    // the position runs on its own only while it plays and the page is on show
    if (playing && on) { if (ticker === null) ticker = setInterval(paint, TICK_MS); }
    else if (ticker !== null) { clearInterval(ticker); ticker = null; }
  }

  function onStore() { paint(); }

  function show() {
    if (showing) return;
    showing = true;
    el.hidden = false;
    unsubscribe = store.subscribe(onStore);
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
    shutMenu();
    vol.halt();   // a roll that is still on ends here: the Deck shows the same number
    el.hidden = true;
  }
  return { el, show, hide };
}
