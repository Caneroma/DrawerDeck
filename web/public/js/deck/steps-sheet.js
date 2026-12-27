// The sheet of a button of several steps: every step with its state and, for a step that stopped the run, the PC's reason; the
// sentence when the steps could not be started (nothing ran); and what to do next (Stop while it runs, Try step N again and
// Start over after a stop, Check again when nothing ran). Only the list of steps scrolls: the title, the sentence, "Nothing ran."
// and the buttons stay in view. A running step is brought into view as it changes, unless the person scrolled the list in the
// last 5 seconds; when the sheet opens, a red step (stopped, or not ready) is in view. Every word is text (steps-model.js).
import { h, button, sheet, drawIcon } from '../look/core.js';
import { viewRow, scrollToShow } from './steps-model.js';

const ICON = { ok: 'check', run: 'play', bad: 'x', off: 'dots-three' };
const TRY = /^Try step \d+ again$/;
const USER_MS = 5000;   // after the person scrolls the list, a running step is not brought back for this long

/**
 * Opens the sheet of the button `title`. `current()` gives what it shows now: { view, rows, actions }. `onStop()` ends the run;
 * `onFrom(step)` starts it again from a step (1 for the first); `onClosed()` says it went away. Returns { refresh(), close() }:
 * `refresh` redraws it from `current()` when something changed; a sheet with nothing left to offer closes itself.
 */
export function openStepsSheet({ root, title, current, onStop = () => {}, onFrom = () => {}, onClosed = () => {} }) {
  let sig = '';
  let shut = () => {};
  let closed = false;
  let first = true;        // the first drawing: a red step is brought into view
  let pending = -1;        // the row to bring into view once the sheet is on the page
  let lastIndex = -1;      // the running step the list last showed
  let lastState = '';      // the state the sheet last showed
  let tailKeyShown = '';   // what the sentence and the buttons under the list say now
  let userAt = 0;          // when the person last scrolled the list
  const head = h('h2', {}, title);
  const list = h('div', { class: 'slist', role: 'list', 'aria-label': 'Steps', tabindex: '0' });   // the one part that scrolls
  const body = h('div', { class: 'wsheet steps' });
  const reduce = () => globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches === true;

  // a button is a press of its own: the sheet goes away first, then the action is asked for
  function buttons(actions) {
    return actions.map((a) => {
      if (a.kind === 'stop') return button({ label: 'Stop', color: 'coral', tap: () => { shut(); onStop(); } });
      const lead = TRY.test(a.words) || a.words === 'Check again';
      return button({ label: a.words, color: lead ? 'green' : 'slate', lit: lead, tap: () => { shut(); onFrom(a.step); } });
    });
  }

  // a soft edge where the list has more above or below
  function edges() {
    const more = list.scrollHeight > list.clientHeight + 2;
    list.classList.toggle('more-above', more && list.scrollTop > 2);
    list.classList.toggle('more-below', more && list.scrollTop + list.clientHeight < list.scrollHeight - 2);
  }
  function scrollList(top) {
    const to = Math.max(0, Math.min(list.scrollHeight - list.clientHeight, top));
    list.scrollTo({ top: to, behavior: reduce() ? 'auto' : 'smooth' });
  }
  // the row shown inside the list, clear of the soft edge where more follows (steps-model.js scrollToShow)
  function showRow(i) {
    const row = list.children[i];
    if (!row || !list.isConnected) return;
    const lr = list.getBoundingClientRect(), rr = row.getBoundingClientRect();
    const to = scrollToShow({
      top: list.scrollTop + (rr.top - lr.top), bottom: list.scrollTop + (rr.bottom - lr.top),
      scrollTop: list.scrollTop, height: list.clientHeight,
      above: list.scrollTop > 2, below: list.scrollTop + list.clientHeight < list.scrollHeight - 2,
    });
    if (to !== list.scrollTop) scrollList(to);
  }
  // the person's own scrolling is a touch, the wheel or a key on the list; a scroll the redrawing or the sheet causes is not
  for (const type of ['pointerdown', 'wheel', 'keydown']) list.addEventListener(type, () => { userAt = Date.now(); }, { passive: true });
  list.addEventListener('scroll', edges, { passive: true });

  function draw(cur) {
    const v = cur.view;
    list.replaceChildren(...cur.rows.map((r) => {
      const ic = h('span', { class: 'ic', 'aria-hidden': 'true' });
      drawIcon(ic, ICON[r.tone] ?? 'dots-three');
      return h('div', { class: `srow ${r.tone}`, role: 'listitem' }, ic, h('span', { class: 'tx' }, h('b', {}, r.name), h('span', {}, r.note)));
    }));
    // the list and the words under it stay on the page: a node taken out and put back loses its scroll position, and the
    // keyboard's place with it. The sentence and the buttons are built again only when what they say or offer changes.
    if (list.parentNode !== body) body.prepend(list);
    const tailKey = JSON.stringify([v.state, v.sentence, v.nothing, cur.actions]);
    if (tailKey !== tailKeyShown) {
      tailKeyShown = tailKey;
      const tail = [];
      if (v.state === 'notready' && v.sentence) tail.push(h('p', { class: 'reason' }, v.sentence));
      if (v.nothing) tail.push(h('p', { class: 'reason soft' }, 'Nothing ran.'));
      tail.push(h('div', { class: 'acts' }, buttons(cur.actions)));
      for (const n of [...body.childNodes]) if (n !== list) n.remove();
      body.append(...tail);
    }
    // which row the list shows: the step that runs as it changes (not after the person scrolled), else the red step when it opens
    const rows = cur.rows;
    let want = -1;
    if (v.state === 'running') {
      if (v.index !== lastIndex && Date.now() - userAt > USER_MS) want = viewRow({ state: v.state, index: v.index, rows });
    } else if (first) want = viewRow({ state: v.state, index: v.index, rows, opened: true });
    // a run that stops while the sheet is open: its red step comes into view as it does on opening (not after a scroll just now)
    else if (lastState !== v.state && Date.now() - userAt > USER_MS) want = viewRow({ state: v.state, index: v.index, rows, opened: true });
    lastIndex = v.index;
    lastState = v.state;
    first = false;
    if (want >= 0) { if (list.isConnected) showRow(want); else pending = want; }
    edges();
  }

  const signature = (cur) => JSON.stringify([cur.view.state, cur.view.index, cur.rows, cur.actions, cur.view.sentence, cur.view.nothing]);

  function refresh() {
    if (closed) return;
    const cur = current();
    if (!cur || cur.actions.length === 0) { shut(); return; }
    const next = signature(cur);
    if (next === sig) return;
    sig = next;
    draw(cur);
  }

  const start = current();
  if (start) { sig = signature(start); draw(start); }
  shut = sheet(root, title, h('div', { class: 'steps-body' }, head, body), { onClose: () => { closed = true; onClosed(); } });
  if (pending >= 0) { showRow(pending); pending = -1; }
  edges();
  return {
    refresh,
    close: () => { if (!closed) shut(); },
  };
}
