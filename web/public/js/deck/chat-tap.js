// The one thing a tap on an AI chat does on a phone or tablet. A chat that waits opens the answer sheet when this device may
// answer and an ask waits (deck/answer-sheet.js); otherwise a sheet with the program's name, "Answer it on your PC.", and either
// the box with the three steps and "Show me on the PC" (no right to answer), or "This one can't be answered from here."
// (Close only). A chat that does not wait goes to the PC page, as before. Which sheet is decided by deck/chat-tap-model.js.
// The sheet follows the store while it is open: it closes when the chat no longer waits, and it becomes the answer sheet
// when the right comes and an ask waits. Tested in web/test/deck/chat-tap-model.test.js; the look in the browser.
import { h, button, drawLogo, sheet } from '../look/core.js';
import { openAnswerSheet } from './answer-sheet.js';
import { shownDeviceName } from '../core/messages.js';
import {
  tapCaseOf, waitingOf, sheetTitleOf, showStateOf, waysOf, SHOW_AGAIN_MS, ANSWER_LINE, CANNOT_ANSWER_WORD, BOX_HEADING,
} from './chat-tap-model.js';

const RIGHT = 'SCOPE_CHATS_ANSWER';

/** The PC's clock as the page knows it now (the chats and alerts are counted on it). */
const pcClockOf = (store) => Date.now() + (store.getState().pcClockOffsetMs ?? 0);

/** The picture of the device in the steps: a tablet from 900 wide and 481 high, else a phone. */
const deviceIconOf = () => (globalThis.matchMedia?.('(min-width: 900px) and (min-height: 481px)').matches ? 'device-tablet' : 'device-mobile');

/** A picture by its name, as a span of its own. */
function pictureOf(name, cls, logo = null) {
  const pic = h('span', { class: cls, 'aria-hidden': 'true' });
  drawLogo(pic, logo, name, 'plate');
  return pic;
}

/** Sets the words of a button of the sheet (with a picture when it has one), whether a tap counts, and whether it is dimmed. */
function paintButton(el, { word, icon = null, locked = false, dim = false }) {
  const parts = icon ? [pictureOf(icon, 'ic')] : [];
  parts.push(h('span', { class: 'lb' }, word));
  el.querySelector('.cap').replaceChildren(...parts);
  el.setAttribute('aria-disabled', String(locked));
  el.classList.toggle('dim', dim);
}

/** What a tap on a chat of `program` ("Claude Code", "OpenCode", "Antigravity") opens, inside `root`. Returns the close() of the
 *  sheet it opened, or null when it opened none. `onPc()` runs when the chat does not wait: the chats are on the PC page then. */
export function openChatTap({ root, store, program, onPc = () => {} }) {
  const decide = () => {
    const s = store.getState();
    const { waits, title, asked } = waitingOf(s, program, pcClockOf(store));
    const right = (s.scopes ?? []).includes(RIGHT);
    return { waits, title, kase: tapCaseOf({ waits, right, asked, program }) };
  };
  const first = decide();
  if (first.kase === 'pc') {
    onPc();
    return null;
  }
  if (first.kase === 'answer') return openAnswerSheet({ root, store });
  return stepsSheet({ root, store, program, decide, first });
}

/** The sheet for a chat this device may not answer: 'ask' (the box and Show me on the PC) or 'plain' (Close only). */
function stepsSheet({ root, store, program, decide, first }) {
  const body = h('div', { class: 'cs-body' });
  let shut = false;
  let rendered = null;          // { kase, title } of what the body shows
  let phase = 'idle';           // the Show me button: idle, sending, acked (ackedAt), failed
  let ackedAt = 0;
  let timer = null;
  let showEl = null;
  let closeEl = null;
  let line = null;
  let close = () => {};
  let unsubscribe = () => {};

  function paint() {
    if (shut) return;
    const st = showStateOf({ phase, ackedAt, nowAt: performance.now() });
    if (showEl) paintButton(showEl, { word: st.word, icon: st.icon, locked: st.locked || phase === 'sending' });
    paintButton(closeEl, { word: 'Close', dim: st.dimClose });
    line.textContent = st.line;
    line.hidden = !st.line;
  }

  async function send() {
    if (shut || phase === 'sending' || showStateOf({ phase, ackedAt, nowAt: performance.now() }).locked) return;
    phase = 'sending';
    paint();
    let result = { ok: false };
    try {
      result = await store.showOnPc();
    } catch {
      result = { ok: false };
    }
    if (shut) return;
    if (result.ok) {
      phase = 'acked';
      ackedAt = performance.now();
      timer = setTimeout(paint, SHOW_AGAIN_MS + 10);   // the words may be pressed again when the wait is over
    } else {
      phase = 'failed';
    }
    paint();
  }

  function render(kase, title) {
    rendered = { kase, title };
    showEl = null;
    closeEl = button({ label: 'Close', color: 'slate', tap: () => close() });
    const parts = [h('h2', {}, sheetTitleOf(program))];
    if (title) parts.push(h('p', { class: 'cs-chat' }, title));
    parts.push(h('p', { class: 'cs-say' }, ANSWER_LINE));
    const actions = [closeEl];
    if (kase === 'ask') {
      // the name is read each time the steps are drawn: the pairing name, else the browser's own (store.ownDeviceName)
      const ways = waysOf({ program, device: shownDeviceName(store.ownDeviceName()), deviceIcon: deviceIconOf() });
      parts.push(h('div', { class: 'cs-box' }, h('h3', {}, BOX_HEADING),
        h('ol', { class: 'cs-ways' }, ways.map((way) => h('li', { class: 'cs-way' },
          h('span', { class: 'cs-art', 'data-c': way.color }, pictureOf(way.icon, 'cs-pic', way.logo)),
          h('span', {}, ...way.segments.map(([text, bold]) => (bold ? h('b', {}, text) : text))))))));
      showEl = button({ label: 'Show me on the PC', color: 'blue', lit: true, tap: () => send() });
      actions.push(showEl);
    } else {
      parts.push(h('p', { class: 'cs-note' }, CANNOT_ANSWER_WORD));
    }
    line = h('p', { class: 'cs-line', role: 'status', hidden: true });
    parts.push(line, h('div', { class: 'cs-actions' }, ...actions));
    body.replaceChildren(h('div', { class: 'cs-sheet' }, ...parts));
    paint();
  }

  render(first.kase, first.title);
  close = sheet(root, sheetTitleOf(program), body, {
    onClose: () => {
      shut = true;
      clearTimeout(timer);
      unsubscribe();
      body.replaceChildren();
    },
  });
  unsubscribe = store.subscribe(() => {
    if (shut) return;
    const now = decide();
    if (!now.waits) {
      close();          // the chat no longer waits: the sheet goes by itself
      return;
    }
    if (now.kase === 'answer') {
      close();          // the right came and an ask waits: the answer sheet, its buttons locked as it always locks them
      openAnswerSheet({ root, store });
      return;
    }
    if (now.kase !== rendered.kase || now.title !== rendered.title) render(now.kase, now.title);
  });
  return close;
}
