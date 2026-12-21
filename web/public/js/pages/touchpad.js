// The touchpad page: one full-area pad for moving, tapping and scrolling, with Left, Right and a
// Drag toggle (drag lock). Gestures come from gestures-recogniser.js; movement reaches the PC through
// gestures-send.js, at most once per frame. While a finger is on the pad, the page does not scroll,
// pull to refresh or go back: touch-action is none and touch moves are cancelled.
import { ensureStylesheet } from './touchpad-style.js';
import { createGestureRecogniser } from './gestures-recogniser.js';
import { createPointerSender } from './gestures-send.js';
import { touchpadPrefs } from './touchpad-prefs.js';
import { touchpadArrangement, touchpadHeight } from './touchpad-layout.js';

const TEXT = Object.freeze({
  surface: 'Touch surface',
  hint: 'Drag to move · Tap to click · Two-finger scroll',
  left: 'Left',
  right: 'Right',
  drag: 'Drag',
  dragOn: 'Drag on',
  dragActive: 'Drag lock is on',
  connect: 'Connect to use the touchpad',
});

const isReady = (state) => state.connection === 'ready';
const LEFT = 'MOUSE_BUTTON_LEFT';
const RIGHT = 'MOUSE_BUTTON_RIGHT';

export function mount(container, ctx) {
  ensureStylesheet('css/pages/touchpad.css');
  const { store, ui } = ctx;
  const { el } = ui;
  let ready = isReady(store.getState());
  let dragLock = false;
  const sender = createPointerSender({ send: (event) => store.sendInput(event) });
  const recogniser = createGestureRecogniser(toOptions(touchpadPrefs.get()));

  const pad = el('div', { className: 'touchpad-pad', attrs: { role: 'group', 'aria-label': TEXT.surface } },
    el('span', { className: 'touchpad-label', text: TEXT.surface }),
    el('span', { className: 'touchpad-lock', attrs: { hidden: true } }, TEXT.dragActive),
    el('span', { className: 'touchpad-hint', text: TEXT.hint }));
  pad.style.setProperty('touch-action', 'none');
  const lockLabel = pad.querySelector('.touchpad-lock');
  const hint = pad.querySelector('.touchpad-hint');
  const notice = el('p', { className: 'touchpad-notice', attrs: { role: 'status' } });
  const buttons = {
    left: segment(TEXT.left, () => click(LEFT)),
    right: segment(TEXT.right, () => click(RIGHT)),
    drag: segment(TEXT.drag, () => toggleDrag()),
  };
  const tray = el('div', { className: 'touchpad-tray' }, buttons.left.node, buttons.right.node, buttons.drag.node);
  const arrangement = () => touchpadArrangement(globalThis.innerWidth, globalThis.innerHeight);
  const root = el('div', { className: 'touchpad', attrs: { 'data-arrangement': arrangement() } }, notice, pad, tray);
  container.appendChild(root);

  function segment(label, onClick) {
    const node = ui.press(el('button', { className: 'touchpad-seg', text: label, attrs: { type: 'button' }, on: { click: onClick } }));
    return { node };
  }

  function paint() {
    buttons.left.node.disabled = !ready;
    buttons.right.node.disabled = !ready;
    buttons.drag.node.disabled = !ready;
    buttons.drag.node.textContent = dragLock ? TEXT.dragOn : TEXT.drag;
    buttons.drag.node.classList.toggle('is-active', dragLock);
    pad.classList.toggle('is-locked', dragLock);
    lockLabel.hidden = !dragLock;
    notice.textContent = ready ? '' : TEXT.connect;
  }

  function click(button) {
    if (!ready) return;
    sender.button(button, true);
    sender.button(button, false);
  }

  function toggleDrag() {
    if (!ready) return;
    dragLock = !dragLock;
    sender.button(LEFT, dragLock);
    paint();
  }

  function apply(actions) {
    for (const action of actions) {
      if (action.kind === 'move') sender.move(action.dx, action.dy);
      else if (action.kind === 'scroll') sender.scroll(action.dx, action.dy);
      else if (action.kind === 'tap' && !dragLock) click(action.fingers === 2 ? RIGHT : LEFT);
    }
  }

  // Pointer Events from the pad. The pad captures the pointer, so a finger that leaves it still
  // moves the pointer until it lifts.
  const toEvent = (type, e) => ({ type, id: e.pointerId, x: e.clientX, y: e.clientY, t: e.timeStamp, width: e.width, height: e.height });
  const onDown = (e) => {
    if (!ready || (e.pointerType === 'mouse' && e.button !== 0)) return;
    pad.setPointerCapture?.(e.pointerId);
    hint.classList.add('is-hidden');
    apply(recogniser.handle(toEvent('down', e)));
  };
  const onMove = (e) => apply(recogniser.handle(toEvent('move', e)));
  const onUp = (e) => apply(recogniser.handle(toEvent('up', e)));
  const onCancel = (e) => apply(recogniser.handle(toEvent('cancel', e)));
  // Touch moves are cancelled on the pad, so the page does not scroll, pull to refresh or go back.
  const stopTouch = (e) => e.preventDefault();

  pad.addEventListener('pointerdown', onDown);
  pad.addEventListener('pointermove', onMove);
  pad.addEventListener('pointerup', onUp);
  pad.addEventListener('pointercancel', onCancel);
  pad.addEventListener('lostpointercapture', onCancel);
  pad.addEventListener('touchstart', stopTouch, { passive: false });
  pad.addEventListener('touchmove', stopTouch, { passive: false });
  pad.addEventListener('contextmenu', stopTouch);
  pad.addEventListener('gesturestart', stopTouch);
  pad.addEventListener('gesturechange', stopTouch);

  const unsubscribeStore = store.subscribe((state) => {
    const next = isReady(state);
    if (next === ready) return;
    ready = next;
    if (!ready) {
      // Losing the connection ends any drag lock here; the PC has already let go of the button.
      recogniser.reset();
      sender.discard();
      dragLock = false;
    }
    paint();
  });
  const unsubscribePrefs = touchpadPrefs.subscribe((prefs) => recogniser.setOptions(toOptions(prefs)));
  // The pad fills the visible height of the page, so the page itself never needs to scroll.
  // The page container now sits below the group header, so its own client height is the room left.
  const fit = () => {
    const style = globalThis.getComputedStyle(container);
    const available = container.clientHeight
      || container.closest('.content')?.clientHeight
      || 0;
    const height = touchpadHeight(available, parseFloat(style.paddingTop) || 0, parseFloat(style.paddingBottom) || 0);
    root.style.setProperty('--tp-h', `${height}px`);
    root.setAttribute('data-arrangement', arrangement());
  };
  const observer = typeof ResizeObserver === 'function' ? new ResizeObserver(fit) : null;
  observer?.observe(container);
  globalThis.addEventListener('resize', fit);
  fit();
  paint();

  return {
    unmount() {
      if (dragLock && ready) sender.button(LEFT, false);
      dragLock = false;
      unsubscribeStore();
      unsubscribePrefs();
      observer?.disconnect();
      globalThis.removeEventListener('resize', fit);
      pad.removeEventListener('pointerdown', onDown);
      pad.removeEventListener('pointermove', onMove);
      pad.removeEventListener('pointerup', onUp);
      pad.removeEventListener('pointercancel', onCancel);
      pad.removeEventListener('lostpointercapture', onCancel);
      container.replaceChildren();
    },
  };
}

function toOptions(prefs) {
  return { sensitivity: prefs.sensitivity, naturalScroll: prefs.naturalScroll };
}
