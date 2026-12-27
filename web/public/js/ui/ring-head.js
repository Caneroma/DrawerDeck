// The ringing timer's key in the header of the Music, Touchpad and PC pages: amber and lit, the bell, the name (or "2 timers")
// and "Tap to stop" under it; without the right to run buttons, "Time up" and no press. It sits between the PC's name and the
// clock, and never moves the clock or Settings. What it does and when is in ui/ring-head-model.js; this draws it.
import { h, drawIcon, press } from '../look/core.js';
import { ringHeadStep, tapAllowed, headKeyMode, nameKeyWidth, headFits, HEAD_GAP_PX, NARROW_PX } from './ring-head-model.js';

/**
 * `onTap(ids)` runs on a press that takes (the shell stops those timers); `onGone()` runs when the key goes away while it had
 * the focus (the shell puts the focus on Settings); `announce(text)` says a timer rings, once. Returns { el, paint(view, { nowAt }) }.
 */
export function createRingHead({ doc = globalThis.document, now = () => performance.now(), onTap = () => {}, onGone = () => {}, announce = () => {} } = {}) {
  let state = { shown: false, appearedAt: 0, announced: [] }, view = null;
  const pic = h('span', { class: 'ic', 'aria-hidden': 'true' });
  drawIcon(pic, 'bell-ringing');
  const rn = h('span', { class: 'rn' }), rt = h('span', { class: 'rt' });
  const el = h('button', { type: 'button', class: 'ringhead', hidden: true }, pic, h('span', { class: 'x' }, rn, rt));
  press(el, { tap: () => { if (tapAllowed(state, view, now())) onTap(view.ids); } });

  /** Shows the key for `next` (a ringHeadView, or null to hide it). Only a change to the words or the place does anything. */
  function paint(next, { nowAt = now() } = {}) {
    const step = ringHeadStep(state, next, { nowAt, focused: doc.activeElement === el });
    state = step.state;
    view = next;
    if (next) {
      if (rn.textContent !== next.who) rn.textContent = next.who;
      if (rt.textContent !== next.sub) rt.textContent = next.sub;
      el.setAttribute('aria-label', next.label);
      el.setAttribute('aria-disabled', String(!next.canRun));
      el.hidden = false;
    } else {
      el.hidden = true;
    }
    if (step.announce) announce(step.announce);
    if (step.focusGear) onGone();
    return el;
  }
  /**
   * Where the key stands while it shows: in the place of the PC's name when the name, the key and the rest do not fit (under
   * NARROW_PX), and always on the Touchpad of a phone on its side. There the key is taken out of the flow, so nothing else moves;
   * the name stays for a screen reader, hidden for the eye. Otherwise the key stands beside the name, as before.
   */
  function place({ top, touchSide = false, narrow = (globalThis.innerWidth ?? 1000) < NARROW_PX } = {}) {
    const who = top.querySelector(':scope > .who');
    if (!who || !el.isConnected || el.hidden) { clear(top, who); return 'off'; }
    el.classList.add('in-name');   // out of the flow while it is measured: the rest stands where it stands without the key
    const others = [...top.children].filter((c) => c !== el && c !== who && c.getClientRects().length > 0);
    const cs = getComputedStyle(top);
    const available = top.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
    const nameW = Math.max(who.querySelector('h1')?.scrollWidth ?? 0, who.querySelector('.link')?.scrollWidth ?? 0);
    const othersW = others.reduce((n, c) => n + c.getBoundingClientRect().width, 0);
    const fits = headFits({ available, nameW, othersW, gaps: others.length + 1 });
    const mode = headKeyMode({ narrow, touchSide, fits });
    if (mode !== 'name') { clear(top, who); return 'flow'; }
    const wb = who.getBoundingClientRect(), tb = top.getBoundingClientRect();
    const next = others.find((c) => c.getBoundingClientRect().left >= wb.right - 1);
    const room = (next ? next.getBoundingClientRect().left : tb.right - parseFloat(cs.paddingRight)) - HEAD_GAP_PX - wb.left;
    el.style.left = `${wb.left - tb.left}px`;
    el.style.width = `${nameKeyWidth(room)}px`;
    top.classList.add('ring-named');
    who.classList.add('named-over');
    return 'name';
  }
  function clear(top, who) {
    el.classList.remove('in-name');
    el.style.left = '';
    el.style.width = '';
    top?.classList.remove('ring-named');
    who?.classList.remove('named-over');
  }
  return { el, paint, place };
}
