// The sheet that answers an AI chat's ask from this device: a command, a file change or a tool's input (Allow is held, Deny
// is a press), or a question with choices (a tap chooses, Next and Send send). The asks come one at a time, in the order the
// PC sent them: after an answer its result stays for 1.5 s and the next ask slides in. The sheet never opens by itself: a
// tap on a waiting chat opens it (deck/chat-tap.js, which also says what to do when this device may not answer). What it
// sends is decided by deck/answer-model.js, what it shows of the text by deck/answer-text.js, and the hold by
// deck/answer-hold.js. The model is tested in web/test/deck/; the events and the pictures in the browser.
import { h, button, press, drawIcon, drawLogo, sheet, calm } from '../look/core.js';
import { programOf } from './chats-model.js';
import { markParts } from './answer-text.js';
import { bindHold } from './answer-hold.js';
import {
  KEPT_WHEN_DONE, pendingAsks, endedOutcomes, askKind, askTitle, lineShape, stillWaits, sheetName, chatLineOf, fileNoteOf, leftMs, mayAllow, outcomeResult, answerResult, createAnswerer,
  resultWordsOf, failedLineOf, isTimedAsk, choiceRows, awayLineOf, answerKeyOf, slowLineOf, buttonWordOf, answerWaitOf, ANSWER_SHOW_MS, LOCK_MS, emptyChoice, pickChoice, choiceReady, choiceAnswers,
} from './answer-model.js';

const answerers = new WeakMap();
/** One answerer per store: an answer goes out once, also when the sheet is closed and opened again. */
function answererFor(store) {
  if (!answerers.has(store)) {
    answerers.set(store, createAnswerer({
      send: (askId, body, opts) => store.answerChat(askId, body, opts),
      after: (ms, fn) => { const timer = setTimeout(fn, ms); return () => clearTimeout(timer); },
    }));
  }
  return answerers.get(store);
}

/** Puts text on an element as text only: characters that cannot be seen are shown as their marks. */
function setMarked(el, text) {
  el.replaceChildren(...markParts(text).map((part) => (part.mark !== undefined ? h('span', { class: 'aw-mark' }, part.mark) : part.text)));
  return el;
}

/** Keeps an element at the height it has now, so that the sheet does not jump when its buttons give way to a result. */
const keepHeight = (el) => { if (!el.style.minHeight) el.style.minHeight = `${el.offsetHeight}px`; };
const countOf = (order, id) => (order.length > 1 ? `${order.indexOf(id) + 1} of ${order.length}` : '');

/**
 * The sheet. `now()` is the page's steady clock (performance.now), `tick` how often it looks again. Returns close(), or null
 * when no ask waits. It closes by itself when the chat list is gone (the page is hidden, or the stream was let go).
 */
export function openAnswerSheet({ root, store, now = () => performance.now(), tick = 250 }) {
  const answerer = answererFor(store);
  const body = h('div', { class: 'aw-body' });
  const order = [];           // the ask ids on this sheet, in the order they came
  const choices = new Map();  // ask id -> { states, k }: kept while the sheet is open, so Back keeps the choices
  let current = null;         // { id, paint, dispose } of the ask on the sheet
  let lock = 0;               // until this time the buttons are dead (an ask just came on)
  let lastKey = null;         // the result on the sheet, and since when it shows
  let since = 0;
  let closed = false;
  let readySince = null;      // when the link was ready again (null while it is not): the list may take RETURN_WAIT_MS
  let clock = null;
  let unsubscribe = () => {};
  let close = () => {};

  const listOf = () => store.getState().chatAsks;
  const readyNow = () => store.getState().connection === 'ready';
  // a list decides a lost answer only when it came after the loss, while the PC is ready (answer-model.js reconcile)
  const listAt = () => store.getState().chatAsksAt ?? 0;
  const freshAfterLoss = (id) => readyNow() && listOf() !== null && listAt() > (answerer.lostAt(id) ?? Infinity);
  // an answer that failed with ASK_FAILED does not count as answered: the buttons work again
  const answered = (id) => { const st = answerer.state(id); return st !== undefined && !(st.phase === 'failed' && st.code === 'ASK_FAILED'); };
  const nextAsk = () => pendingAsks(listOf()).find((ask) => !answered(ask.id)) ?? null;
  // what can be done now: connected, the lock over, the device's time not gone (Claude's asks only), nothing answered yet
  const canAnswer = (ask) => readyNow() && stillWaits(listOf(), ask.id) && now() >= lock && (!isTimedAsk(ask) || leftMs(ask, store.getState().chatAsksAt ?? 0, now()) > 0) && !answered(ask.id);
  // the line for an answer that did not reach the program, and whether the answer is on its way
  const failureOf = (ask) => { const st = answerer.state(ask.id); return st?.phase === 'failed' ? failedLineOf(ask.source, st.code) : null; };
  const sendingOf = (ask) => answerer.state(ask.id)?.phase === 'sending';
  answerer.reconcile(listOf(), { readyNow: readyNow(), listAt: listAt() });   // what a fresh list says decides a lost answer
  const first = nextAsk();
  if (!first) return null;

  /** The result that shows for an ask: a key of RESULT_WORDS, or null while it waits. */
  function resultKey(id) {
    const list = listOf();
    return answerKeyOf({
      ending: endedOutcomes(list).get(id),
      state: answerer.state(id),
      waiting: pendingAsks(list).some((ask) => ask.id === id),
      listFresh: freshAfterLoss(id),
      sentKind: answerer.state(id)?.kind ?? null,
    });
  }

  function showResult(res, key, source) {
    const [icon, words] = resultWordsOf(key, source) ?? resultWordsOf('late', source);
    res.className = 'aw-res' + (key === 'denied' ? ' no' : '');
    const pic = h('span', { class: 'ic', 'aria-hidden': 'true' });
    drawIcon(pic, icon);
    res.replaceChildren(pic, words);
  }

  function show(ask) {
    current?.dispose();
    current = null;
    if (!order.includes(ask.id)) order.push(ask.id);
    lock = now() + LOCK_MS;
    lastKey = null;
    const view = askKind(ask) === 'questions' ? buildQuestions(ask) : buildAction(ask);
    current = { id: ask.id, paint: view.paint, dispose: view.dispose };
    body.replaceChildren(view.el);
    if (!calm() && view.el.animate) view.el.animate([{ transform: 'translateX(64px)', opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 280, easing: 'cubic-bezier(.2,.8,.2,1)' });
    view.measure();
    view.paint();
  }

  function sync() {
    if (closed) return;
    const tNow = now();
    readySince = readyNow() ? (readySince ?? tNow) : null;
    const list = listOf();
    if (!list) {
      // no list: an answer on its way keeps the sheet until the first list after the link's return (or RETURN_WAIT_MS after it)
      const wait = answerWaitOf({ phase: current ? answerer.state(current.id)?.phase : undefined, lostAt: current ? answerer.lostAt(current.id) : null, readySince, ready: readyNow(), list: null, nowAt: tNow });
      if (current && wait === 'wait') { current.paint(); return; }
      return close();
    }
    answerer.reconcile(list, { readyNow: readyNow(), listAt: listAt() });
    for (const ask of pendingAsks(list)) if (!order.includes(ask.id)) order.push(ask.id);
    if (!current) {
      const next = nextAsk();
      if (!next) return close();
      show(next);
    }
    const t = now();
    const key = resultKey(current.id);
    if (key !== lastKey) { lastKey = key; since = t; }
    // a finished ask stays 1.5 s, then the next one comes, or the sheet closes; "not sure" waits for the PC's word
    if (key && key !== 'unsure' && t - since >= ANSWER_SHOW_MS) {
      const next = nextAsk();
      if (next) show(next);
      else return close();
    }
    current.paint();
  }

  // ---- the ask of a command, a file change or a tool's input ----
  function buildAction(ask) {
    const kind = askKind(ask);
    const title = askTitle(ask);
    const cnt = h('span', { class: 'aw-cnt num' }, countOf(order, ask.id));
    const box = h('div', { class: 'aw-box', dir: 'ltr' });
    const hint = h('p', { class: 'aw-seen', hidden: true }, 'Scroll down to read all of it');
    const says = kind === 'command' && ask.command?.says ? h('p', { class: 'aw-says' }, h('b', {}, `${ask.source || 'Claude'} says: `), setMarked(h('span'), ask.command.says)) : null;
    const res = h('div', { class: 'aw-res', hidden: true });
    const main = h('div', { class: 'aw-main' });
    const head = [];   // the file's name and note, above the box
    let fileEl = null;
    let noteEl = null;
    const shortened = ask.denyOnly === true;
    const seen = { value: false };
    if (kind === 'file') {
      fileEl = setMarked(h('p', { class: 'aw-file', dir: 'ltr' }), ask.file?.file ?? '');
      head.push(fileEl);
      const note = fileNoteOf(ask);
      if (note) { noteEl = setMarked(h('p', { class: 'aw-note' }), note); head.push(noteEl); }
      for (const line of ask.file?.lines ?? []) {
        const shape = lineShape(line.kind);
        box.append(h('span', { class: shape.cls === 'same' ? 'aw-ln' : `aw-ln ${shape.cls}` }, `${shape.sign} `, setMarked(h('span'), line.text ?? '')));
      }
    } else {
      setMarked(box, kind === 'command' ? ask.command.command : (ask.tool?.detail ?? ''));
    }

    const deny = button({ label: 'Deny', color: 'slate', cls: 'aw-deny', tap: () => submit('denied', { deny: {} }) });
    const quietLine = h('p', { class: 'aw-quiet', hidden: true });
    const btns = h('div', { class: 'aw-btns' }, deny);
    let allowFace = null;
    let hold = null;
    if (!shortened && mayAllow(ask)) {
      allowFace = h('button', { type: 'button', class: 'key btn lit aw-allow', 'data-c': 'green', 'aria-label': 'Hold to allow' },
        h('span', { class: 'cap' }, h('span', { class: 'lb' }, 'Hold to allow')));
      btns.append(allowFace);
      hold = bindHold(allowFace, {
        canStart: () => seen.value && canAnswer(ask),
        onFill: (p) => {
          allowFace.style.setProperty('--p', p);
          allowFace.classList.toggle('filling', p > 0);
        },
        onDone: () => submit('allowed', { allow: {} }),
      });
    }
    const quietWords = shortened ? 'Too long to show all of it. Allow it on the PC.' : 'This allows it once. To always allow something, answer on the PC.';
    const quiet = h('p', { class: 'aw-quiet' }, quietWords);
    // two columns: the text (file, box, hint) and the answer (buttons, the note of the buttons, what Claude says); on a phone
    // on its side they stand beside each other, upright they are one column (CSS)
    const colA = h('div', { class: 'aw-cola' }, ...head, box, hint);
    const colB = h('div', { class: 'aw-colb' }, says, btns, quiet, res);
    main.append(colA, colB);
    const el = h('div', { class: 'aw-ask' }, h('div', { class: 'aw-hd' }, setMarked(h('h2'), title), cnt), setMarked(h('p', { class: 'aw-chat' }), chatLineOf(ask)), main);

    // a longer command or file change must be read to its end before Allow can be held
    function look() {
      if (seen.value || !box.clientHeight || resultKey(ask.id) !== null) return;
      const longer = box.scrollHeight > box.clientHeight + 1;
      if (!longer || box.scrollTop + box.clientHeight >= box.scrollHeight - 4) {
        seen.value = true;
        hint.hidden = true;
      } else {
        hint.hidden = false;
      }
      paint();
    }
    box.addEventListener('scroll', look, { passive: true });

    function submit(outcome, body) {
      if (!canAnswer(ask) || answered(ask.id)) return;
      hold?.cancel();
      answerer.submit(ask.id, outcome, body, { source: ask.source });
      paint();
    }

    function paint() {
      const key = resultKey(ask.id);
      const showing = key !== null;
      const ok = canAnswer(ask);
      const st = answerer.state(ask.id);
      if (!ok) hold?.cancel();
      deny.setAttribute('aria-disabled', String(!ok || showing));
      // the pressed button says it works while the answer is on its way; the other keeps its word and is dimmed
      const denyWord = buttonWordOf('denied', st, 'Deny');
      deny.querySelector('.lb').textContent = denyWord.word;
      deny.classList.toggle('dim', denyWord.dim);
      deny.classList.toggle('sending', denyWord.word === 'Sending…');
      if (allowFace) {
        const open = ok && seen.value;
        const allowWord = buttonWordOf('allowed', st, 'Hold to allow');
        allowFace.setAttribute('aria-disabled', String(!open));
        // the pressed one is lit while it sends; the others are dimmed (buttonWordOf)
        const pressedHere = st?.phase === 'sending' && st.kind === 'allowed';
        allowFace.classList.toggle('dim', allowWord.dim || (!open && !pressedHere));
        if (!open) allowFace.style.setProperty('--p', 0);
        allowFace.querySelector('.lb').textContent = allowWord.word;
        allowFace.classList.toggle('sending', allowWord.word === 'Sending…');
        // a sending Allow loses its fill, which would stand over its words
        if (pressedHere) { allowFace.classList.remove('filling'); allowFace.style.setProperty('--p', 0); }
      }
      // a result takes the place of the buttons; what the ask is about stays (KEPT_WHEN_DONE), and the sheet keeps its height
      if (showing) keepHeight(main);
      const kept = showing ? KEPT_WHEN_DONE[askKind(ask)] ?? [] : null;
      const parts = { file: fileEl, note: noteEl, box, says };
      for (const [name, part] of Object.entries(parts)) if (part) part.hidden = showing && !kept.includes(name);
      if (showing) hint.hidden = true;
      btns.hidden = showing;
      quiet.hidden = showing;
      res.hidden = !showing;
      if (showing) showResult(res, key, ask.source);
      cnt.textContent = countOf(order, ask.id);
      const away = (!readyNow() || listOf() === null) && !showing;   // the list is awaited after the link's return too
      const failure = showing ? null : failureOf(ask);
      const slow = showing || away ? null : slowLineOf({ state: st, source: ask.source, sentAt: answerer.sentAt(ask.id), nowAt: now() });
      el.classList.toggle('away', away);
      quiet.textContent = away ? awayLineOf(st) : failure ?? slow ?? quietWords;
      quiet.classList.toggle('aw-status', away || failure !== null || slow !== null);
    }
    return {
      el,
      paint,
      measure: look,
      dispose: () => { hold?.dispose(); },
    };
  }

  // ---- questions with choices: one question a page; a tap chooses; Next and Send; Answer later ----
  function buildQuestions(ask) {
    const source = ask.source || 'Claude';
    const program = programOf(source);
    const questions = ask.questions?.questions ?? [];
    const entry = choices.get(ask.id) ?? { states: questions.map(() => emptyChoice()), k: 0 };
    choices.set(ask.id, entry);
    const cnt = h('span', { class: 'aw-cnt num' });
    const pg = h('span', { class: 'aw-pg', style: `color:${program.color}` });
    drawLogo(pg, program.logo, program.icon);
    const qline = h('p', { class: 'aw-qq' });
    const pick = h('p', { class: 'aw-pick', hidden: true }, 'Choose one or more');
    const rows = h('div', { class: 'aw-rows' });
    const errLine = h('p', { class: 'aw-quiet aw-status', hidden: true });
    const field = h('textarea', { class: 'aw-field', rows: '1', maxlength: '2000', placeholder: 'Type your answer', 'aria-label': 'Your answer', hidden: true });
    const send = button({ label: 'Next', color: 'blue', lit: true, tap: () => onSend() });
    send.classList.add('aw-send');
    const back = press(h('button', { type: 'button', class: 'aw-quietbtn', hidden: true }, 'Back'), { tap: () => go(entry.k - 1) });
    const later = press(h('button', { type: 'button', class: 'aw-quietbtn aw-later' }, 'Answer later'), { tap: () => close() });
    const res = h('div', { class: 'aw-res', hidden: true });
    const foot = h('div', { class: 'aw-foot' }, back, send);
    const main = h('div', { class: 'aw-main' }, qline, pick, rows, field, errLine, foot, later, res);
    const el = h('div', { class: 'aw-ask aw-choice' }, h('div', { class: 'aw-hd' }, h('h2', {}, pg, setMarked(h('span'), `${source} asks`)), cnt), setMarked(h('p', { class: 'aw-chat' }), chatLineOf(ask)), main);

    const q = () => questions[entry.k];
    const st = () => entry.states[entry.k];
    const otherIndex = () => q().choices.length;   // "Something else" stands after the choices
    const lastOne = () => entry.k === questions.length - 1;

    function onSend() {
      if (!canAnswer(ask) || answered(ask.id)) return;
      if (!lastOne()) {
        if (choiceReady(q(), st())) go(entry.k + 1);
        return;
      }
      const answers = choiceAnswers(questions, entry.states);
      if (!answers) return;
      answerer.submit(ask.id, 'sent', { answers: { answers } }, { source: ask.source });
      paint();
    }
    function chooseRow(index) {
      if (!canAnswer(ask) || answered(ask.id)) return;
      entry.states[entry.k] = pickChoice(q(), st(), index);
      draw();
    }
    field.addEventListener('input', () => {
      entry.states[entry.k] = { ...st(), text: field.value };
      paint();
    });
    function drawRows() {
      const item = q();
      const list = choiceRows(item, { choicesOnly: ask.choicesOnly === true });
      rows.replaceChildren(...list.map((choice, i) => {
        const on = st().sel.has(i);
        const sq = item.several ? h('span', { class: 'aw-sq' + (on ? ' on' : '') }) : null;
        if (sq && on) drawIcon(sq, 'check');
        return press(h('button', { type: 'button', class: 'key btn aw-choice-row' + (on ? ' lit' : ''), 'data-c': 'slate', 'aria-pressed': String(on) },
          h('span', { class: 'cap' }, h('span', { class: 'aw-txt' }, setMarked(h('span', { class: 'aw-nm' }), choice.name), setMarked(h('span', { class: 'aw-nt' }), choice.explains)), sq)),
        { tap: () => chooseRow(i) });
      }));
    }
    function draw() {
      cnt.textContent = questions.length > 1 ? `${entry.k + 1} of ${questions.length}` : countOf(order, ask.id);
      setMarked(qline, q().text ?? '');
      pick.hidden = !q().several;
      drawRows();
      field.hidden = !st().sel.has(otherIndex());
      if (field.value !== st().text) field.value = st().text;
      back.hidden = entry.k === 0;
      send.querySelector('.lb').textContent = lastOne() ? 'Send' : 'Next';
      paint();
    }
    function go(k) {
      entry.k = k;
      draw();
    }
    function paint() {
      const key = resultKey(ask.id);
      const showing = key !== null;
      const ok = canAnswer(ask);
      for (const b of rows.querySelectorAll('button')) b.setAttribute('aria-disabled', String(!ok || showing));
      const sendOk = ok && !showing && (lastOne() ? questions.every((item, i) => choiceReady(item, entry.states[i])) : choiceReady(q(), st()));
      send.setAttribute('aria-disabled', String(!sendOk));
      // only the question stays once answered (KEPT_WHEN_DONE.questions); the rows, the field and the buttons go
      if (showing) keepHeight(main);
      pick.hidden = showing || !q().several;
      rows.hidden = showing;
      field.hidden = showing || !st().sel.has(otherIndex());
      foot.hidden = showing;
      later.hidden = showing;
      res.hidden = !showing;
      if (showing) showResult(res, key, ask.source);
      const failure = showing ? null : failureOf(ask);
      const sendWord = buttonWordOf('sent', answerer.state(ask.id), lastOne() ? 'Send' : 'Next');
      send.querySelector('.lb').textContent = sendWord.word;
      // the pressed Send keeps its words readable; the others wait, and the Send of a question not ready is dimmed
      send.classList.toggle('sending', sendWord.word === 'Sending…');
      send.classList.toggle('dim', sendWord.dim || (!sendOk && sendWord.word !== 'Sending…'));
      // the question sheet says what the command sheet says while the PC is away (awayLineOf), and the failure or the slow line
      const away = (!readyNow() || listOf() === null) && !showing;
      const slow = showing || away ? null : slowLineOf({ state: answerer.state(ask.id), source: ask.source, sentAt: answerer.sentAt(ask.id), nowAt: now() });
      errLine.hidden = failure === null && slow === null && !away;
      errLine.textContent = away ? awayLineOf(answerer.state(ask.id)) : failure ?? slow ?? '';
      el.classList.toggle('away', away);
    }
    draw();
    return { el, paint, measure: () => {}, dispose: () => {} };
  }

  // ---- the sheet itself: the keyboard of a phone lifts it, so the field and Send stay in view ----
  const vv = globalThis.visualViewport;
  const sheetEl = () => body.closest('.sheet');
  const lift = () => {
    const keyboard = vv ? Math.max(0, globalThis.innerHeight - vv.height - vv.offsetTop) : 0;
    sheetEl()?.style.setProperty('--kb', `${Math.round(keyboard)}px`);
  };
  close = sheet(root, sheetName(first), body, {
    onClose: () => {
      closed = true;
      clearInterval(clock);
      unsubscribe();
      current?.dispose();
      current = null;
      vv?.removeEventListener('resize', lift);
      body.replaceChildren();
    },
  });
  vv?.addEventListener('resize', lift);
  body.addEventListener('focusin', (e) => { if (e.target.tagName === 'TEXTAREA') lift(); });
  body.addEventListener('focusout', (e) => { if (e.target.tagName === 'TEXTAREA') sheetEl()?.style.removeProperty('--kb'); });
  show(first);
  unsubscribe = store.subscribe(sync);
  clock = setInterval(sync, tick);
  return close;
}
