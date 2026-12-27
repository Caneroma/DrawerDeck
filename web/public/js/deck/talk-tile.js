// The talk tile (1 by 1 or wider) on the Deck: "Hold to talk". While a finger is on it the PC's mic is open; letting go shuts it;
// sliding up to the lock (56 px) and letting go keeps it open until the next tap. What it says is what the PC says (deck/talk-model.js),
// and every way out of a hold sends the release (deck/talk-hold.js). The finger never swipes the decks, and the deck does not
// scroll or turn while it is held (touch-action in css/new-buttons.css).
import { h, setText, drawIcon, buzz } from '../look/core.js';
import { createTalkHold } from './talk-hold.js';
import { talkView } from './talk-model.js';
import { requestErrorText } from '../core/messages.js';

const SLIP = 10;      // a finger this far outside the tile's sides or bottom is off it
const LOCK_PX = 56;   // sliding this far above where the finger went down shows the lock; letting go there keeps the mic open

/**
 * `id` is the button, `store` the app store (holdKeys, releaseKeys, the PC's states come by paint()). `online()` says the PC is
 * there. Returns { el, paint({ on, closedByLink, online }), letGo(), lost(), halt(), dispose() }: `letGo` ends any press on
 * the tile (the page is left, or turned), `lost` the connection ended (nothing is sent), `halt` is letGo, `dispose` also removes
 * the window's listeners when the tile is taken away.
 */
export function createTalkTile({ id, store, online = () => true }) {
  let on = false, closedByLink = false, touched = false, failed = '';
  let mutes = false;                  // a talk tile that mutes the mic while held (the PC's held_mutes)
  let lostHeld = false;               // this device held or kept the mic when the connection went, until a touch or the PC's word
  let lifted = false;
  let pointer = null;                 // { id, x, y } of the finger that is on the tile
  let keyHeld = false;
  const fingers = new Set();          // every pointer on the page now

  const ic = h('span', { class: 'ic', 'aria-hidden': 'true' });
  const lamp = h('i', { class: 'lamp', 'aria-hidden': 'true' });
  // the name in two parts: one line each on a small tile (css/new-buttons.css), one line of "Hold to talk" from 100 px on
  const nmA = h('span', { class: 'a' }, 'Hold to'), nmB = h('span', { class: 'b' }, 'talk');
  const nm = h('span', { class: 'nm' }, nmA, ' ', nmB);
  const word = h('span', { class: 'st' });
  const finger = h('i', { class: 'fgr', 'aria-hidden': 'true' });
  const lockWord = h('span', { class: 'lk-word' }, 'Keep it open');
  const lockup = h('span', { class: 'lockup', 'aria-hidden': 'true' }, h('span', { class: 'lk-ic', icon: 'lock-simple' }), lockWord);
  const el = h('button', { type: 'button', class: 'key talk', 'data-c': 'slate', 'data-id': id, 'aria-label': 'Hold to talk' },
    h('span', { class: 'cap' }, ic, lamp, nm, word), finger, lockup);

  // the hold: the PC is asked, said again while it is held or kept, and let go; the tile paints each change
  const hold = createTalkHold({
    hold: (again) => store.holdKeys(id, again),
    release: (keep) => store.releaseKeys(id, keep),
    state: () => paintTile(),
    failed: (result) => { failed = requestErrorText(result?.code, result?.message ?? ''); paintTile(); },
    lost: () => { lostHeld = true; },   // the connection went while the mic was held or kept, however it was noticed
  });

  function paintTile() {
    const mode = hold.state();
    const v = talkView({ mutes, hold: mode, lifted, on, closedByLink: closedByLink || lostHeld, touched, online: online(), failed, lost: lostHeld });
    el.dataset.c = v.color;
    el.dataset.state = mode;
    el.classList.add('two');   // the words under the name: they take their line
    el.classList.toggle('live', v.bright);
    el.classList.toggle('mutes', mutes);
    el.classList.toggle('lamped', v.lamp);
    el.classList.toggle('pressing', v.pressing);
    el.classList.toggle('above', v.lock);
    el.classList.toggle('warn', v.warn);
    el.classList.toggle('offline', v.dim);
    el.classList.toggle('worded', v.worded);   // a small tile shows the word in place of the name
    el.setAttribute('aria-disabled', String(v.dim));
    // the name is "Hold to talk" or "Hold to mute"; its last word is the one a small tile shows under "Hold to"
    const cut = v.name.lastIndexOf(' ');
    setText(nmA, v.name.slice(0, cut)); setText(nmB, v.name.slice(cut + 1));
    setText(lockWord, mutes ? 'Keep it muted' : 'Keep it open');
    drawIcon(ic, v.icon);
    setWord(v);
    el.setAttribute('aria-label', v.worded ? `${v.name}, ${v.word}` : v.name);
  }

  // the words of state: the long word, and the short one for a small tile (both in the tile, the CSS shows one); at rest none
  function setWord(v) {
    const key = v.worded ? `${v.word}\n${v.short}` : '';
    if (word.dataset.words === key) return;
    word.dataset.words = key;
    word.replaceChildren(...(key ? [h('span', { class: 'wl' }, v.word), h('span', { class: 'ws' }, v.short)] : []));
  }

  // the finger on the tile: where it is, for the finger circle and the lock above it
  function place(x, y) {
    const r = el.getBoundingClientRect();
    const px = x - r.left, py = y - r.top;
    finger.style.left = `${px}px`;
    finger.style.top = `${py}px`;
    el.style.setProperty('--lx', `${px}px`);
    el.style.setProperty('--fy', `${py}px`);
  }

  function start(pointerId, x, y) {
    touched = true;
    lostHeld = false;
    failed = '';
    // a tap on a kept mic shuts it; a press on any other mic opens it (the PC's words may lag a release by a moment)
    if (hold.state() === 'kept') { hold.close(); paintTile(); return; }
    if (!online()) { paintTile(); return; }   // out of reach: nothing can be held
    pointer = { id: pointerId, x, y };
    lifted = false;
    if (hold.down()) { if (pointerId !== 'key') place(x, y); buzz(8); }
    paintTile();
  }

  // one finger's lift: kept when it was slid up to the lock, else the mic goes back at once
  function finish() {
    pointer = null;
    hold.up();
    lifted = false;
    paintTile();
  }

  el.addEventListener('pointerdown', (e) => {
    if (e.button) return;
    e.stopPropagation();   // a finger on the talk tile is not a swipe between the decks
    // another finger is on the page already: nothing starts until every finger is up (the second one lets the mic go, see below)
    if ([...fingers].some((f) => f !== e.pointerId)) return;
    try { el.setPointerCapture(e.pointerId); } catch { /* not captured: the lift is still heard on the window */ }
    start(e.pointerId, e.clientX, e.clientY);
  });
  el.addEventListener('pointermove', (e) => {
    if (!pointer || e.pointerId !== pointer.id) return;
    const r = el.getBoundingClientRect();
    if (hold.state() === 'held' && (e.clientX < r.left - SLIP || e.clientX > r.right + SLIP || e.clientY > r.bottom + SLIP)) {
      pointer = null;
      hold.end();   // slid off the tile: the mic goes
      paintTile();
      return;
    }
    const up = pointer.y - e.clientY >= LOCK_PX;
    if (up !== lifted && hold.state() === 'held') {
      lifted = up;
      hold.above(up);
      paintTile();
    }
    place(e.clientX, e.clientY);
  });
  el.addEventListener('pointerup', (e) => { if (pointer && e.pointerId === pointer.id) finish(); });
  el.addEventListener('pointercancel', (e) => { if (pointer && e.pointerId === pointer.id) { pointer = null; hold.end(); paintTile(); } });
  el.addEventListener('lostpointercapture', (e) => { if (pointer && e.pointerId === pointer.id) { pointer = null; hold.end(); paintTile(); } });
  el.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.preventDefault();
    if (e.repeat || keyHeld) return;
    keyHeld = true;
    start('key', 0, 0);
  });
  el.addEventListener('keyup', (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.preventDefault();
    if (!keyHeld) return;
    keyHeld = false;
    if (pointer && pointer.id === 'key') finish();
  });
  el.addEventListener('blur', () => { if (keyHeld) { keyHeld = false; pointer = null; hold.end(); paintTile(); } });
  el.addEventListener('contextmenu', (e) => e.preventDefault());

  // every finger on the page, the second one included: a second finger lets the mic go, and nothing starts until all are up
  const onWindowDown = (e) => {
    fingers.add(e.pointerId);
    if (pointer && e.pointerId !== pointer.id) { pointer = null; hold.end(); paintTile(); }
  };
  const onWindowUp = (e) => {
    fingers.delete(e.pointerId);
  };
  globalThis.addEventListener?.('pointerdown', onWindowDown, true);
  globalThis.addEventListener?.('pointerup', onWindowUp, true);
  globalThis.addEventListener?.('pointercancel', onWindowUp, true);

  paintTile();

  return {
    el,
    /** The PC's words for the mic: `on` the mic is open, `closedByLink` the PC closed it when the connection ended. */
    paint(next) {
      mutes = next.mutes === true;
      if (online()) lostHeld = false;   // the PC is back and says how the mic stands
      on = next.on === true;
      closedByLink = next.closedByLink === true;
      if (!closedByLink) touched = false;   // the PC has taken the flag back: the next one is news
      paintTile();
    },
    letGo() {
      if (hold.state() === 'rest' && !pointer) return;
      pointer = null;
      keyHeld = false;
      lifted = false;
      hold.end();
      paintTile();
    },
    lost() {
      pointer = null;
      keyHeld = false;
      lifted = false;
      hold.lost();
      paintTile();
    },
    halt() { this.letGo(); },
    dispose() {
      this.letGo();
      globalThis.removeEventListener?.('pointerdown', onWindowDown, true);
      globalThis.removeEventListener?.('pointerup', onWindowUp, true);
      globalThis.removeEventListener?.('pointercancel', onWindowUp, true);
    },
  };
}
