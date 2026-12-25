// The Touchpad and Keyboard page of the phone. One view at a time: the
// pad with Left, Drag and Right, or the text line with the keys. A sliding row chooses between them when the PC
// allows both. The finger goes through the gesture recogniser and the sender in pages/; the rules of Drag are in
// drag.js; the keys are in keys.js. Nothing typed here is stored or logged.
import { h, setText, button, seg, buzz } from '../look/core.js';
import { createGestureRecogniser } from '../pages/gestures-recogniser.js';
import { createPointerSender } from '../pages/gestures-send.js';
import { touchpadPrefs } from '../pages/touchpad-prefs.js';
import { keyChordEvent, sendTextAction, textInputEvent, textLimitState } from '../pages/keyboard-model.js';
import { KEYS, SHORTCUTS } from './keys.js';
import { createDrag } from './drag.js';
import { viewsOf } from './views.js';

const LEFT = 'MOUSE_BUTTON_LEFT';
const RIGHT = 'MOUSE_BUTTON_RIGHT';
const ARROW_PX = 20;        // an arrow key moves the pointer this far, times the speed from Settings
const TAP_MS = 200;         // a tap is shorter than this and moves less than the slop of the recogniser
const CLICK_BUZZ_MS = 10;
const SENT_MS = 1200;       // how long Send says Sent
const TOO_LONG = 'Too long. Send it in parts.';

// Scrolling is always natural now: a saved choice of the old Settings does not count.
const recogniserOptions = (prefs) => ({ sensitivity: prefs.sensitivity, naturalScroll: true });
const stopEvent = (e) => e.preventDefault();

/** `store` is the app store. Returns { el, show({ touchpad, keyboard }), hide, interrupt }. */
export function createTouch({ store }) {
  const online = () => store.getState().connection === 'ready';
  let showing = false, unsubs = [], allowed = { touchpad: true, keyboard: true };
  let tView = 0;              // 0 the pad, 1 the keyboard; remembered while the app is open
  let lastKeys = null;        // which view was on show at the last paint, to let go when it changes
  let wasOn = online();
  let sentT = null;

  const sender = createPointerSender({ send: (event) => store.sendInput(event) });
  const recogniser = createGestureRecogniser({ ...recogniserOptions(touchpadPrefs.get()), tapTimeoutMs: TAP_MS });
  const drag = createDrag({ press: () => sender.button(LEFT, true), release: () => sender.button(LEFT, false), changed: paintDrag });
  const click = (b) => { sender.button(b, true); sender.button(b, false); };
  const letGo = () => drag.letGo();

  // ---- the pad
  const finger = h('i', { class: 'finger', hidden: true });
  const hint = h('p', { class: 'hint' }, 'Slide to move. Tap to click. Two fingers to scroll.');
  const heldText = h('p', { class: 'held soft', hidden: true }, 'Drag is on. Press Drag again to let go.');
  const pad = h('div', { class: 'well pad', tabIndex: 0, role: 'application', 'aria-label': 'Touchpad. Arrow keys move the pointer, Enter clicks.' }, hint, heldText, finger);
  const active = new Map();   // pointer id -> { x, y } for each finger on the pad
  let primary = null;         // the finger the circle follows

  // The circle moves with a transform, so it moves smoothly; its box starts at the pad's corner.
  function placeFinger({ x, y }) {
    const r = pad.getBoundingClientRect();
    finger.style.transform = `translate(${x - r.left}px, ${y - r.top}px)`;
  }
  const toEvent = (type, e) => ({ type, id: e.pointerId, x: e.clientX, y: e.clientY, t: e.timeStamp, width: e.width, height: e.height });
  function apply(actions) {
    for (const a of actions) {
      if (a.kind === 'move') sender.move(a.dx, a.dy);
      else if (a.kind === 'scroll') sender.scroll(a.dx, a.dy);
      else if (a.kind === 'tap' && !drag.on()) { buzz(CLICK_BUZZ_MS); click(a.fingers === 2 ? RIGHT : LEFT); }
    }
  }
  function endFinger(id) {
    active.delete(id);
    if (id !== primary) return;
    primary = null;
    const next = active.entries().next();
    if (next.done) { finger.hidden = true; return; }
    primary = next.value[0];
    placeFinger(next.value[1]);
  }
  const onDown = (e) => {
    if (e.button || !online()) return;
    pad.setPointerCapture?.(e.pointerId);
    active.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (primary === null) { primary = e.pointerId; finger.hidden = false; placeFinger(e); }
    hint.hidden = true;
    apply(recogniser.handle(toEvent('down', e)));
  };
  const onMove = (e) => {
    if (active.has(e.pointerId)) active.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (e.pointerId === primary) placeFinger(e);
    apply(recogniser.handle(toEvent('move', e)));
  };
  const onUp = (e) => {
    apply(recogniser.handle(toEvent('up', e)));
    endFinger(e.pointerId);
  };
  const onCancel = (e) => {
    apply(recogniser.handle(toEvent('cancel', e)));
    endFinger(e.pointerId);
  };
  pad.addEventListener('pointerdown', onDown);
  pad.addEventListener('pointermove', onMove);
  pad.addEventListener('pointerup', onUp);
  pad.addEventListener('pointercancel', onCancel);
  pad.addEventListener('lostpointercapture', onCancel);
  // A touch on the pad must not scroll the page, pull to refresh or zoom.
  pad.addEventListener('touchstart', stopEvent, { passive: false });
  pad.addEventListener('touchmove', stopEvent, { passive: false });
  for (const t of ['contextmenu', 'gesturestart', 'gesturechange']) pad.addEventListener(t, stopEvent);

  const arrows = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  pad.addEventListener('keydown', (e) => {
    if (arrows[e.key]) {
      e.preventDefault();
      const [x, y] = arrows[e.key], speed = touchpadPrefs.get().sensitivity;
      sender.move(x * ARROW_PX * speed, y * ARROW_PX * speed);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      if (!drag.on()) click(LEFT);
    }
  });

  // Left and Right: while Drag is on they only let it go, without a click.
  const side = (b) => { if (drag.on()) letGo(); else click(b); };
  const dragBtn = button({ label: 'Drag', icon: 'hand-palm', cls: 'drag', tap: () => drag.toggle() });
  dragBtn.querySelector('.cap').append(h('i', { class: 'lamp' }));
  const duo = h('div', { class: 'duo' },
    button({ label: 'Left', tap: () => side(LEFT) }), dragBtn, button({ label: 'Right', tap: () => side(RIGHT) }));
  const padView = h('div', { class: 'pv' }, pad, duo);
  // Run by drag.js at every change. It paints only Drag: paint() itself lets go, so calling it here would go in a circle.
  function paintDrag() {
    const pressed = drag.on();
    dragBtn.classList.toggle('lit', pressed);
    dragBtn.dataset.c = pressed ? 'amber' : 'slate';
    dragBtn.setAttribute('aria-pressed', String(pressed));
    heldText.hidden = !pressed;
  }
  paintDrag();

  // ---- the keyboard
  const field = h('input', { class: 'field', type: 'text', placeholder: 'Type here, then send', autocomplete: 'off', enterkeyhint: 'send', 'aria-label': 'Text for the PC' });
  const tooLong = h('p', { class: 'toolong soft', hidden: true }, TOO_LONG);
  const sendBtn = button({ label: 'Send', color: 'blue', lit: true, tap: send });
  const sendLb = sendBtn.querySelector('.lb');
  function send() {
    const text = sendTextAction(field.value);
    // An empty field: Send puts the cursor into it, so the phone's keyboard opens.
    if (text === null) return field.focus({ preventScroll: true });
    if (textLimitState(text) !== 'ok') return;
    // The field empties only when the frame really went out; otherwise the text stays for another try.
    if (!store.sendInput(textInputEvent(text))) return;
    field.value = '';
    setText(sendLb, 'Sent');
    clearTimeout(sentT);
    sentT = setTimeout(() => setText(sendLb, 'Send'), SENT_MS);
    paintText();
  }
  const sendKey = (modifiers, key) => store.sendInput(keyChordEvent(modifiers, key));
  const kbGrid = h('div', { class: 'kgrid' }, KEYS.map((k) => button({ label: k.label, icon: k.icon, title: k.title, tap: () => sendKey([], k.key) })));
  const sGrid = h('div', { class: 'sgrid' }, SHORTCUTS.map((s) => button({ label: s.label, tap: () => sendKey(s.modifiers, s.key) })));
  const kbView = h('div', { class: 'kb' }, h('div', { class: 'well' }, field), tooLong, sendBtn, kbGrid, h('h3', {}, 'Shortcuts'), sGrid);
  // A press on Send or a key does not take the cursor from the field, so the phone's keyboard stays open.
  kbView.addEventListener('mousedown', (e) => { if (e.target.closest('button')) e.preventDefault(); });
  field.addEventListener('input', paintText);
  field.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      if (field.value.length > 0) send();
    }
  });
  // When the phone's keyboard closes, the page stands where it stood.
  field.addEventListener('blur', () => globalThis.scrollTo?.(0, 0));
  function paintText() {
    const tooMuch = textLimitState(field.value) !== 'ok';
    tooLong.hidden = !tooMuch;
    sendBtn.setAttribute('aria-disabled', String(tooMuch));
  }

  // ---- the view row and the page
  const tSeg = seg({ items: ['Touchpad', 'Keyboard'], get: () => tView, set: (i) => { tView = i; paint(); }, label: 'Touchpad or keyboard' });
  // Only one view is on show: the PC's allowed one, or the one chosen when both are allowed.
  const keysOn = () => viewsOf(allowed, tView).keys;
  const touchPage = h('section', { class: 'page p-touch', hidden: true }, tSeg, padView, kbView);

  // ---- letting go and dropping the finger
  // The finger ends its gesture and nothing more is sent. A press that is on is let go, so the PC gets one release.
  // Also when the page goes out of sight (the app in the background, a sheet over it): nobody drags on without
  // seeing the button that stops it.
  function endGesture() {
    recogniser.reset();
    sender.discard();
    letGo();
    active.clear();
    primary = null;
    finger.hidden = true;
  }
  // A lost connection: the PC has let go by itself, so no release is sent.
  function lose() {
    recogniser.reset();
    sender.discard();
    drag.lost();
    active.clear();
    primary = null;
    finger.hidden = true;
  }
  const onBackground = () => { if (document.visibilityState === 'hidden') endGesture(); };
  // Turning the device can take the pad out of sight by the CSS alone, with nothing new to paint; it then has no width.
  new ResizeObserver(() => { if (!pad.offsetWidth) endGesture(); }).observe(pad);

  function paint() {
    if (!showing) return;
    const on = online();
    const keys = keysOn();
    if (keys !== lastKeys) { endGesture(); lastKeys = keys; }
    if (on !== wasOn) { wasOn = on; if (!on) lose(); }
    touchPage.classList.toggle('offline', !on);
    touchPage.inert = !on;
    touchPage.classList.toggle('keys', keys);
    touchPage.classList.toggle('both', viewsOf(allowed, tView).both);   // the tablet shows both views at once
    tSeg.hidden = !(allowed.touchpad && allowed.keyboard);
    if (!tSeg.hidden) tSeg.update();
    paintText();
  }

  function show(next) {
    allowed = { touchpad: Boolean(next?.touchpad), keyboard: Boolean(next?.keyboard) };
    if (!showing) {
      showing = true;
      touchPage.hidden = false;
      unsubs = [
        store.subscribe(paint),
        touchpadPrefs.subscribe((prefs) => recogniser.setOptions(recogniserOptions(prefs))),
      ];
      globalThis.document?.addEventListener('visibilitychange', onBackground);
      globalThis.addEventListener?.('pagehide', endGesture);
      recogniser.setOptions(recogniserOptions(touchpadPrefs.get()));
    }
    paint();
  }

  function hide() {
    if (!showing) return;
    showing = false;
    // Leaving the page: the pending movement is dropped first, so only the release is sent.
    endGesture();
    for (const off of unsubs) off();
    unsubs = [];
    globalThis.document?.removeEventListener('visibilitychange', onBackground);
    globalThis.removeEventListener?.('pagehide', endGesture);
    lastKeys = null;
    touchPage.hidden = true;
  }

  return { el: touchPage, show, hide, interrupt: endGesture };
}
