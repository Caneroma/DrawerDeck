// The speed test sheet of the PC page (pc/speed-model.js): Start, the meter while it runs, Stop, the result with its sentence,
// the last three tests and Test again. It watches the speed test only while it is open; closing it lets the watch go, and the PC
// ends a test that no device watches. Returns close(). Tested by the model (web/test/pc/speed-model.test.js); the look in the pictures.
import { h, setText, sheet, press } from '../look/core.js';
import { speedView, SPEED_TITLE, SPEED_INTRO } from './speed-model.js';

export function openSpeedSheet({ root, store, onClosed = () => {} }) {
  let startedHere = false;     // this device pressed Start for the test that runs now
  let shut = null;             // the sheet's close, once open
  let unsubscribe = null;

  const intro = h('p', { class: 'soft sp-intro' }, SPEED_INTRO);
  const note = h('p', { class: 'soft sp-note', hidden: true });
  const meter = h('div', { class: 'meter sp-meter' }, h('i'));
  const liveLabel = h('span', { class: 'sl sp-label' });
  const liveBig = h('b', { class: 'big num' });
  const live = h('div', { class: 'sp-live', hidden: true }, liveLabel, h('p', {}, liveBig, h('span', { class: 'sl' }, ' Mbit/s')), meter);
  const figure = (name) => {
    const num = h('b', { class: 'big num' });
    return { num, el: h('div', { class: 'sp-fig' }, h('span', { class: 'sl' }, name), h('p', {}, num, h('span', { class: 'sl' }, ' Mbit/s'))) };
  };
  const down = figure('Download'), up = figure('Upload');
  const done = h('div', { class: 'sp-done', hidden: true }, h('div', { class: 'sp-figs' }, down.el, up.el));
  const answer = h('p', { class: 'sp-answer', hidden: true });
  const words = h('p', { class: 'sp-words', 'aria-live': 'polite', hidden: true });
  const lastHead = h('h3', { hidden: true }, 'Last three tests');
  const lastList = h('div', { class: 'sp-last', hidden: true });
  const reason = h('p', { class: 'reason', role: 'alert', hidden: true });
  const actWord = h('span', { class: 'lb' }, 'Start');
  const actKey = h('button', { type: 'button', class: 'key btn sp-act', 'data-c': 'blue', hidden: true }, h('span', { class: 'cap' }, actWord));
  const body = h('div', { class: 'ssheet speed-sheet' }, h('h2', {}, SPEED_TITLE), intro, note, live, done, answer, words, lastHead, lastList, reason, actKey);

  const canRun = () => (store.getState().scopes ?? []).includes('SCOPE_MACROS_RUN');
  const paint = () => {
    const s = store.getState();
    const v = speedView({ test: s.speedTest, canRun: canRun(), nowMs: Date.now(), offsetMs: s.pcClockOffsetMs ?? 0, startedHere });
    if (!v.running) startedHere = false;
    intro.hidden = v.phase !== 'idle';
    setText(note, v.note);
    note.hidden = !v.note;
    live.hidden = !v.running;
    if (v.running) {
      setText(liveLabel, v.label);
      setText(liveBig, v.big);
      meter.style.setProperty('--v', v.meter);
    }
    done.hidden = v.phase !== 'done';
    setText(down.num, v.down);
    setText(up.num, v.up);
    setText(answer, v.answer);
    answer.hidden = !v.answer;
    setText(words, v.words);
    words.hidden = !v.words;
    lastHead.hidden = v.last.length === 0;
    lastList.hidden = v.last.length === 0;
    lastList.replaceChildren(...v.last.map((r) => h('div', { class: 'sp-row' }, h('span', { class: 'sl' }, r.when), h('b', { class: 'num' }, r.numbers))));
    const connected = store.getState().connection === 'ready';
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

  shut = sheet(root, SPEED_TITLE, body, {
    onClose: () => {
      unsubscribe?.();
      unsubscribe = null;
      store.unwatch('speedTest');
      onClosed();
    },
  });
  store.watch('speedTest');
  unsubscribe = store.subscribe(paint);
  paint();
  return shut;
}
