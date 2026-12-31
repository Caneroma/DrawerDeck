// The AI chats on the screen: one chat as a key (its program and picture, its title, its state word and its time), the
// keys of a list kept in order, and the words the screen says when a chat changes. Text goes in with setText, never as
// HTML: a title is whatever the PC sent. The rules are in chats-model.js; the look is set by the stylesheet.
import { h, setText, drawLogo, press } from '../look/core.js';

/** One chat as a key: the program and its picture with the time on the first line, the title, and the state word on the
 *  last line, the same order in the strip, the tablet column and the PC page. `full` is the PC page's (bigger, and it
 *  reserves two lines for the title so that every key in a row is as high as the others). `tap(view)` makes it a button
 *  that is given the chat's view on a tap; without it, it is a focusable line that only says what the chat is.
 *  el.update(view) paints it; a view away lies flat and says neither its word nor its time. */
export function chatKey({ full = false, tap } = {}) {
  const ic = h('span', { class: 'ic' }), name = h('span', { class: 'an' });
  const time = h('span', { class: 'at num' }), word = h('span', { class: 'doing' });
  const title = h('span', { class: 'task', dir: 'auto' });
  const lamp = h('i', { class: 'lamp' });
  const head = h('span', { class: 'ah' }, ic, name, time, lamp);
  const cap = h('span', { class: 'cap' }, head, title, word);
  const cls = `key chat lamped${full ? ' full' : ''}`;
  const el = tap
    ? h('button', { type: 'button', class: cls }, cap)
    : h('div', { class: cls, tabindex: '0', role: 'group' }, cap);
  el.dataset.c = 'slate';
  el.update = (v) => {
    el.view = v;
    el.dataset.state = v.state;
    el.style.setProperty('--who', v.color);
    drawLogo(ic, v.logo, v.icon, 'plate');
    setText(name, v.name);
    setText(title, v.title);
    // while the PC is away a chat keeps its name and title, and says no word and no time (what it said is not known now)
    const quiet = Boolean(v.away);
    setText(word, quiet ? '' : v.word);
    setText(time, quiet ? '' : v.time);
    el.classList.toggle('away', quiet);
    if (tap) el.setAttribute('aria-disabled', String(quiet));
    el.setAttribute('aria-label', [v.name, v.title, quiet ? '' : v.word, quiet ? '' : v.time].filter(Boolean).join(', '));
  };
  if (tap) press(el, { tap: () => tap(el.view) });
  return el;
}

/** The keys of one screen place, made once per chat and kept in the PC's order. `arrange(box, keys)` puts them in `box`
 *  and only moves what must move, so that a press and the focus stay where they are. `pressable(view)` says which chats are
 *  buttons (the others are flat lines); by default every chat is one when `tap` is given. */
export function createChatKeys({ full = false, tap, pressable = () => true } = {}) {
  const made = new Map();   // chat id -> { el, button } (a chat whose kind changes gets a key of the new kind)
  function keyOf(view) {
    const button = Boolean(tap) && pressable(view);
    let entry = made.get(view.id);
    if (!entry || entry.button !== button) {
      entry = { el: chatKey({ full, tap: button ? tap : undefined }), button };
      made.set(view.id, entry);
    }
    entry.el.update(view);
    return entry.el;
  }
  function arrange(box, els) {
    if (box.children.length === els.length && els.every((el, i) => box.children[i] === el)) return;
    const had = box.contains(document.activeElement) ? document.activeElement : null;
    els.forEach((el, i) => { if (box.children[i] !== el) box.insertBefore(el, box.children[i] || null); });
    while (box.children.length > els.length) box.lastElementChild.remove();
    if (had && !box.contains(had)) els[0]?.focus({ preventScroll: true });   // the key that had the focus went away
  }
  // a chat that is gone is forgotten, so that the map does not grow with the chats of the day
  function prune(ids) {
    for (const id of made.keys()) if (!ids.has(id)) made.delete(id);
  }
  return { keyOf, arrange, prune };
}

/** The words for a chat that changes: the first list a screen takes is the baseline and says nothing. A change to asking,
 *  done, stopped or failed is said once through the page's line for screen readers (`.say`). `reset()` starts again. */
export function createChatSay(root) {
  let seen = null;
  return {
    reset() { seen = null; },
    update(views) {
      const next = new Map(views.map((v) => [v.id, v.state]));
      if (seen) {
        for (const v of views) {
          const was = seen.get(v.id);
          if (was === undefined || was === v.state || v.state === 'working') continue;
          const say = root?.querySelector?.('.say');
          if (say) setText(say, `${v.name}, ${v.word}`);
        }
      }
      seen = next;
    },
  };
}
