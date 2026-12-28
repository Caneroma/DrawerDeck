// The sheet of a tile with rows (deck/conn-tile.js for a connection, deck/info-tile.js for a button of another program): its title,
// one row for each row the PC sent (the picture of its tone, its title and its line), the hint under the rows, and the blue key
// "Open on the PC" when the PC can open the page. A connection's rows are only read: nothing in them takes a tap but the key. A
// program's rows (`runRow` given) carry a switch at the right when the PC says what a tap can do (start or stop); a tap asks first
// when the row has a question (`askFirst`), then runs it once: the switch is off until the PC answers. The two keys of "all of
// them" (deck/app-model.js) stand under the rows. The sheet follows the tile while it is open and closes when the tile is gone or
// has no rows. The key sends OpenInfo once: "Opened on the PC" for 2 seconds, or the PC's words under the key for a refusal.
import { h, sheet, drawIcon, press, button } from '../look/core.js';
import { rowLookOf } from './conn-model.js';
import { rowCanOf } from './app-model.js';

export const OPENED_MS = 2000;
const OPEN = 'Open on the PC';
const OPENED = 'Opened on the PC';
const REFUSED = 'Could not open it on the PC.';

// the red key of a row's question: the switch's word, or the words of the two keys of "all of them"
function rowAction(r) { return r.id.startsWith('all:') ? r.title : rowCanOf(r) === 'stop' ? 'Stop' : 'Start'; }

/**
 * Opens the sheet of the tile `id`. `current()` gives what it shows now: { title, rows, hint, opens, all }, or null when the tile
 * is gone (`all`: the two keys of "all of them", optional); `open(id)` sends OpenInfo and resolves to { ok, message }.
 * For a program's rows: `runRow(rowId, confirmed)` resolves to { ok, message }, and `askFirst({ question, action, go })` opens
 * the question of a row that has one; `go(sheet)` runs the row on the sheet that opens again after it (`sheet.run(row, offer)`).
 * Returns { refresh(), close(), run(row, offer) }, or nothing is opened when the tile has no rows. `show` is the page's sheet (look/core.js) and
 * `onClosed()` says the sheet went away.
 */
export function openInfoSheet({ root, id, current, open = async () => ({ ok: false }), runRow = null, askFirst = null, onClosed = () => {}, show = sheet }) {
  const start = current();
  if (!start || start.rows.length === 0) return { refresh() {}, close() {}, run() {} };
  let sig = '';
  let closed = false;
  let busy = false;
  const busyRows = new Set();   // the rows that run now: their switch is off until the PC answers
  let timer = null;
  let shut = () => {};
  const title = h('h2', {}, start.title);
  const sub = h('p', { class: 'soft ssub', hidden: true });   // a program's line under the title ("3 of 4 running")
  const rows = h('div', { class: 'srows', role: 'list', 'aria-label': 'Rows' });
  const allKeys = h('div', { class: 'sall', hidden: true });
  // the hint stands under the title, or above the key when the key opens and a row waits for it (it belongs to the key then)
  const hintTop = h('p', { class: 'soft shint', hidden: true });
  const hintKey = h('p', { class: 'soft shint keyhint', hidden: true });
  const label = h('span', { class: 'lb', 'aria-live': 'polite' }, OPEN);
  const key = h('button', { type: 'button', class: 'key btn lit', 'data-c': 'blue' }, h('span', { class: 'cap' }, h('span', { class: 'ic', icon: 'desktop-tower', 'aria-hidden': 'true' }), label));
  const reason = h('p', { class: 'reason', role: 'alert', hidden: true });
  const body = h('div', { class: 'ssheet info-sheet' }, title, sub, hintTop, rows, allKeys, hintKey, key, reason);

  // a row's switch: on for a row that stops, off for one that starts; off and dull while it runs
  function switchOf(r, can) {
    const on = can === 'stop';
    const sw = h('button', { type: 'button', class: 'rsw', role: 'switch', 'aria-checked': String(on), 'aria-label': r.title, disabled: busyRows.has(r.id) });
    press(sw, { tap: () => rowTap(r) });
    return sw;
  }
  // the rows of a tone; a connection's row is only a row. A program's row (runRow given) has no picture: its title, its state at
  // the right, then its switch when the PC says what a tap can do
  function drawRows(list) {
    rows.replaceChildren(...list.map((r) => {
      if (runRow) {
        const can = rowCanOf(r);
        const kids = [h('span', { class: 'tx' }, h('b', {}, r.title)), h('span', { class: 'rstate' }, r.line)];
        if (can !== 'none') kids.push(switchOf(r, can));
        return h('div', { class: 'srow prow', role: 'listitem', 'data-can': can }, ...kids);
      }
      const look = rowLookOf(r.tone);
      const ic = h('span', { class: 'ic', 'aria-hidden': 'true' });
      drawIcon(ic, look.icon);
      return h('div', { class: `srow ${look.cls}`, role: 'listitem', 'data-can': 'none' }, ic, h('span', { class: 'tx' }, h('b', {}, r.title), h('span', {}, r.line)));
    }));
  }
  // the two keys of all of them: "Start all" and "Stop all", each when the PC can do it now
  function drawAll(list) {
    allKeys.replaceChildren(...list.filter((r) => rowCanOf(r) !== 'none').map((r) => {
      const k = button({ label: r.title, color: rowCanOf(r) === 'stop' ? 'coral' : 'green', tap: () => rowTap(r) });
      if (busyRows.has(r.id)) k.disabled = true;
      return k;
    }));
    allKeys.hidden = allKeys.childElementCount === 0;
  }
  function paint(cur) {
    setTitle(cur.title);
    sub.textContent = cur.sub || '';
    sub.hidden = !cur.sub;
    drawRows(cur.rows);
    drawAll(cur.all ?? []);
    const aboveKey = cur.opens && cur.rows.some((r) => r.tone === 'waits');
    hintTop.textContent = aboveKey ? '' : (cur.hint || '');
    hintTop.hidden = aboveKey || !cur.hint;
    hintKey.textContent = aboveKey ? (cur.hint || '') : '';
    hintKey.hidden = !aboveKey || !cur.hint;
    key.hidden = !cur.opens;
  }
  function setTitle(words) {
    if (title.textContent !== words) title.textContent = words;
  }
  function back() {
    timer = null;
    label.textContent = OPEN;
  }

  // a tap on a row: its question first when it has one, then one run. The run sends the question the person confirmed and what
  // the row offered when it was tapped (both as they were then, not as the tile is now); a second tap waits for the first answer
  function rowTap(r) {
    if (!runRow || busyRows.has(r.id) || closed) return;
    const offer = r.can;
    if (r.ask && askFirst) { askFirst({ question: r.ask, action: rowAction(r), go: (again) => again.run(r, offer) }); return; }
    runRowOnce(r, false, '', offer);
  }
  async function runRowOnce(r, confirmed, asked = '', offer = '') {
    if (busyRows.has(r.id) || closed) return;
    busyRows.add(r.id);
    reason.hidden = true;
    const cur = current();
    if (cur) paint(cur);
    let result;
    try {
      result = await runRow(r.id, confirmed, asked, offer);
    } catch {
      result = { ok: false, message: null };
    }
    busyRows.delete(r.id);
    if (closed) return;
    if (!result?.ok) {
      reason.textContent = result?.message || 'Could not do it on the PC.';
      reason.hidden = false;
    }
    const after = current();
    if (after) paint(after);
  }

  // a tap sends OpenInfo once; the answer shows at the key (2 seconds) or as the PC's words under it
  async function tapOpen() {
    if (busy || closed) return;
    busy = true;
    reason.hidden = true;
    let result;
    try {
      result = await open(id);
    } catch {
      result = { ok: false, message: null };
    }
    busy = false;
    if (closed) return;
    if (result?.ok) {
      label.textContent = OPENED;
      clearTimeout(timer);
      timer = setTimeout(back, OPENED_MS);
    } else {
      reason.textContent = result?.message || REFUSED;
      reason.hidden = false;
    }
  }
  press(key, { tap: () => tapOpen() });

  function refresh() {
    if (closed) return;
    const cur = current();
    if (!cur || cur.rows.length === 0) {
      shut();
      return;
    }
    const next = JSON.stringify([cur.title, cur.sub, cur.rows, cur.hint, cur.opens, cur.all ?? []]);
    if (next === sig) return;
    sig = next;
    paint(cur);
  }

  paint(start);
  sig = JSON.stringify([start.title, start.sub, start.rows, start.hint, start.opens, start.all ?? []]);
  shut = show(root, start.title, body, {
    onClose: () => {
      closed = true;
      clearTimeout(timer);
      timer = null;
      onClosed();
    },
  });
  return {
    refresh,
    close: () => { if (!closed) shut(); },
    run: (r, offer) => runRowOnce(r, true, r.ask, offer),
  };
}
