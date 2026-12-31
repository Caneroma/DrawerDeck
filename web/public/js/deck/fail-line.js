// Why a press of this device failed, on the deck: the line over the foot of the deck (or over its top, when the pressed key
// lies under it), for FAIL_LINE_MS or until a tap elsewhere or the next press; one at a time; a tap on it opens the sheet
// with what the PC said and "Try again", which presses the button once. The status region is always there: a live region
// that is only made when its content comes is not read. Pure rules are in deck/model.js (faultOf, takeFailures).
import { h, button, sheet } from '../look/core.js';

export const FAIL_LINE_MS = 8000;   // the line stays this long

/**
 * `page` is the deck's page (the line is put in it), `root` the screen (a tap on it closes the line; the sheet opens on it).
 * `keyOf(id)` is the button's element, `labelOf(id)` its name, `hasSteps(id)` whether it is a button of steps (it keeps its own
 * sheet, so no line), `again(id)` presses it once more. `sheetOf` and `buttonOf` default to the page's own sheet and button.
 */
export function createFailLine({ page, root, keyOf, labelOf, hasSteps, again, sheetOf = sheet, buttonOf = button, ms = FAIL_LINE_MS }) {
  const failEl = h('button', { type: 'button', class: 't-line', hidden: true }, h('span', { class: 'warn', icon: 'warning' }), h('span', { class: 'words' }), h('span', { class: 'go', icon: 'caret-down' }));
  let line = null, timer = 0;   // { id, fault } while the line shows
  page.append(h('div', { class: 't-live', role: 'status' }, failEl));
  failEl.addEventListener('click', () => openSheet());
  root.addEventListener('pointerdown', (e) => { if (line && !failEl.contains(e.target)) hide(); });

  function hide() { clearTimeout(timer); line = null; failEl.hidden = true; }
  function show(id, fault) {
    if (hasSteps(id)) return;
    clearTimeout(timer);
    line = { id, fault };
    failEl.querySelector('.words').replaceChildren(h('b', {}, labelOf(id) || id), ` ${fault.line}`);
    failEl.hidden = false;
    // the pressed key under the line: the line goes to the top, so the red key stays in sight
    const key = keyOf(id)?.getBoundingClientRect(), at = failEl.getBoundingClientRect();
    failEl.classList.toggle('up', !!key && key.bottom > at.top && key.top < at.bottom && key.right > at.left && key.left < at.right);
    timer = setTimeout(hide, ms);
  }
  function openSheet() {
    if (!line) return;
    const { id, fault } = line, title = `${labelOf(id) || id} ${fault.did}`;
    const shut = sheetOf(root, title, h('div', { class: 't-sheet' }, h('h2', {}, title), h('p', {}, fault.text),
      h('p', { class: 't-do' }, h('span', { icon: 'hand-palm' }), h('span', {}, fault.todo)),
      h('div', { class: 't-acts' }, buttonOf({ label: 'Try again', icon: 'arrow-clockwise', tap: () => { shut(); again(id); } }))));
  }
  return { show, hide, failEl };
}
