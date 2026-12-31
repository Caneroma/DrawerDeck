// The speed test sheet of the PC page (pc/speed-model.js): the last test, what the line is good for, the warning about data and
// Start; while it runs the three boxes, the number with its line behind it, and Stop. It watches the speed test only while it
// is open; closing it lets the watch go, and the PC ends a test that no device watches. Returns close(). Tested by the model
// (web/test/pc/speed-model.test.js); the look in the pictures.
import { h, setText, sheet, press } from '../look/core.js';
import { speedView, addSample, linePath, SPEED_TITLE, SPEED_INTRO } from './speed-model.js';

const SVG = 'http://www.w3.org/2000/svg';

export function openSpeedSheet({ root, store, onClosed = () => {} }) {
  let startedHere = false;     // this device pressed Start for the test that runs now
  let shut = null;             // the sheet's close, once open
  let unsubscribe = null;
  let samples = [], sampled = '';   // this page's own samples of the running phase, for the line
  let shownPhase = '';

  const note = h('p', { class: 'soft sp-note', hidden: true });
  const boxes = ['Answer', 'Download', 'Upload'].map((name) => {
    const value = h('b', { class: 'num' });
    return { value, el: h('li', {}, h('span', {}, name), value) };
  });
  const steps = h('ol', { class: 'sp-steps', hidden: true }, boxes.map((b) => b.el));

  const path = (cls) => { const p = document.createElementNS(SVG, 'path'); p.setAttribute('class', cls); return p; };
  const area = path('f'), stroke = path('l');
  const line = document.createElementNS(SVG, 'svg');
  line.setAttribute('class', 'sp-line');
  line.setAttribute('viewBox', '0 0 300 54');
  line.setAttribute('preserveAspectRatio', 'none');
  line.setAttribute('aria-hidden', 'true');
  line.append(area, stroke);
  const what = h('p', { class: 'sp-what' }), big = h('b', { class: 'num' }), upNum = h('b', { class: 'num' });
  const up = h('p', { class: 'sp-up' }, 'Upload ', upNum, ' Mbit/s'), before = h('p', { class: 'sp-before' });
  const card = h('div', { class: 'sp-card', hidden: true }, line, what, h('p', { class: 'sp-num' }, big, ' Mbit/s'), up, before);

  const words = h('p', { class: 'sp-words', 'aria-live': 'polite', hidden: true });
  const list = h('ul', { class: 'sp-list', hidden: true });
  let rows = [];
  const rowOf = (r) => {
    const name = h('strong', {}, r.name), text = h('small', {}), time = h('b', { class: 'num' });
    const el = h('li', {}, h('span', { class: 'ball', 'data-c': r.color, icon: r.icon, 'aria-hidden': 'true' }), h('span', { class: 'sp-name' }, name, text),
      r.id === 'game' ? time : h('span', { class: 'sp-ok', icon: 'check', 'aria-hidden': 'true' }));
    return { el, text, time };
  };

  const warnTitle = h('strong'), warnText = h('p');
  const warn = h('div', { class: 'sp-warn', 'data-c': 'amber', hidden: true }, h('span', { icon: 'warning', 'aria-hidden': 'true' }), h('div', {}, warnTitle, warnText));
  const intro = h('p', { class: 'soft sp-intro' }, SPEED_INTRO);
  const scroll = h('div', { class: 'sp-scroll' }, h('h2', {}, SPEED_TITLE), note, steps, card, words, list);

  const reason = h('p', { class: 'reason', role: 'alert', hidden: true });
  const more = h('p', { class: 'soft sp-more', hidden: true });
  const actWord = h('span', { class: 'lb' }, 'Start');
  const actKey = h('button', { type: 'button', class: 'key btn sp-act', 'data-c': 'blue', hidden: true }, h('span', { class: 'cap' }, actWord));
  const said = h('p', { class: 'say', 'aria-live': 'polite' });
  const body = h('div', { class: 'ssheet speed-sheet' }, scroll, h('div', { class: 'sp-foot' }, warn, intro, reason, more, actKey), said);

  const show = (el, text) => { setText(el, text); el.hidden = !text; };
  const canRun = () => (store.getState().scopes ?? []).includes('SCOPE_MACROS_RUN');
  const paint = () => {
    const s = store.getState();
    const v = speedView({ test: s.speedTest, canRun: canRun(), nowMs: Date.now(), offsetMs: s.pcClockOffsetMs ?? 0, startedHere });
    if (!v.running) startedHere = false;
    body.dataset.phase = v.phase;
    // a new phase starts at the top, where its number is, with a line of its own
    if (v.phase !== shownPhase) { scroll.scrollTop = 0; shownPhase = v.phase; }
    const phase = v.running ? v.phase : '';
    if (phase !== sampled) { samples = []; sampled = phase; }
    if (v.running) samples = addSample(samples, s.speedTest.progress, phase === 'down' ? s.speedTest.downMbit : s.speedTest.upMbit);
    const paths = linePath(samples);
    stroke.setAttribute('d', paths.line);
    area.setAttribute('d', paths.area);
    line.toggleAttribute('hidden', !v.running);

    show(note, v.note);
    steps.hidden = v.boxes.length === 0;
    v.boxes.forEach((b, i) => {
      setText(boxes[i].value, b.value);
      boxes[i].el.classList.toggle('sp-now', b.now);
    });
    card.hidden = !v.card;
    if (v.card) {
      setText(what, v.card.what);
      setText(big, v.card.big);
      setText(upNum, v.card.up);
      up.hidden = !v.card.up;
      show(before, v.card.before);
    }
    show(words, v.words);
    list.hidden = v.rows.length === 0;
    if (v.rows.length && !rows.length) { rows = v.rows.map(rowOf); list.append(...rows.map((r) => r.el)); }
    v.rows.forEach((r, i) => {
      rows[i].el.classList.toggle('yes', r.yes);
      setText(rows[i].text, r.line);
      setText(rows[i].time, r.time);
    });
    warn.hidden = !v.warn;
    if (v.warn) { setText(warnTitle, v.warn.title); setText(warnText, v.warn.text); }
    intro.hidden = !v.intro;
    show(more, v.more);
    setText(said, v.said);

    const connected = s.connection === 'ready';
    actKey.hidden = !(v.start || v.stop);
    // Start is the blue key; Test again is grey; Stop is the dark red key
    actKey.dataset.c = v.stop ? 'coral' : v.startWord === 'Start' ? 'blue' : 'slate';
    actKey.classList.toggle('lit', v.start && v.startWord === 'Start');
    setText(actWord, v.stop ? 'Stop' : v.startWord);
    actKey.setAttribute('aria-disabled', String(!connected));
  };

  press(actKey, {
    tap: async () => {
      if (store.getState().connection !== 'ready') return;
      reason.hidden = true;
      if (speedView({ test: store.getState().speedTest, canRun: canRun() }).running) {
        const r = await store.stopSpeedTest();
        if (!r.ok) { setText(reason, r.message || 'Could not stop the test.'); reason.hidden = false; }
        return;
      }
      startedHere = true;
      const r = await store.startSpeedTest();
      if (!r.ok) { startedHere = false; setText(reason, r.message || 'Could not start the test.'); reason.hidden = false; }
      paint();
    },
  });

  // painted before the sheet opens, so that it rises with its full height
  store.watch('speedTest');
  paint();
  shut = sheet(root, SPEED_TITLE, body, {
    onClose: () => {
      unsubscribe?.();
      unsubscribe = null;
      store.unwatch('speedTest');
      onClosed();
    },
  });
  unsubscribe = store.subscribe(paint);
  return shut;
}
