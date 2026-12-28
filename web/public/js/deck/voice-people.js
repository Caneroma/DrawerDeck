// The sheet "Voices": a strip of everyone in the Discord channel of the PC (a face is a button; the one on show is ringed, a talking
// one has a green ring, a muted one a mark), and below it the one on show: a person (User Volume, Mute) or "You" (Input Volume,
// Output Volume and Push to Talk). It follows the PC's Voice while it is open. The rules and the words are in
// deck/voice-people-model.js; the look is docs/mockups/step-39 (css/new-buttons.css, the voice people block).
import { h, setText, button, fader, sheet, drawIcon, press } from '../look/core.js';
import { createSetSender } from './level-model.js';
import { showPictureOn } from './voice-tile.js';
import { initialOf, colourOfName } from './voice-model.js';
import {
  ME, LEFT_MS, ANSWER_HOLD_MS, sheetWhoOf, stripSigOf, nextAfterLeave, personStateWord, hushWordOf, volumeText, backShown, faceLabelOf,
  switchWordOf, leftLineOf, changeOf, keepsOwn,
} from './voice-people-model.js';

const inChannel = (voice) => voice?.state === 'VOICE_STATE_IN_CHANNEL' && voice.peopleHidden !== true;
const hasKey = (list, key) => list.some((p) => sheetWhoOf(p) === key);
const isPerson = (target) => target !== 'mic' && target !== 'sound';
// the number a change of a slider asks for (its field in the request)
const numberOf = (fields) => fields.micLevel ?? fields.soundLevel ?? fields.volume;

/**
 * Opens the sheet over `root` on `who` (a person's id, or 'You'). `store` gives the Voice (getState, subscribe), setVoice(change),
 * setVoicePerson(change) and getVoicePicture(picture); `onClose()` runs when it shuts. Returns close().
 */
export function openVoicePeopleSheet({ root, store, who, onClose = () => {} }) {
  let current = who;
  let people = [];                 // the channel's people, as the PC last sent them
  let follow = true;               // the chosen face is scrolled into view on the next paint
  let noteTimer = null, note = '';
  const held = new Map();          // the value a slider sent last, shown while keepsOwn says so (by target)
  const answeredAt = new Map();    // when the PC last answered a value of a target (performance.now())
  const senders = new Map();       // one sender per target: the newest value goes next, one on the way at a time
  let open = true, unsubscribe = () => {};
  const V = () => store.getState().voice;
  const meOf = () => people.find((p) => p.me === true);
  const personOf = (key) => people.find((p) => sheetWhoOf(p) === key);
  const say = (text) => {
    note = text;
    clearTimeout(noteTimer);
    noteTimer = setTimeout(() => { note = ''; paint(); }, LEFT_MS);
    paint();
  };

  // ---- the strip: the faces are built when the people, their order or names change; otherwise each one is updated in place
  const strip = h('div', { class: 'vstrip', role: 'group', 'aria-label': 'People in the channel' });
  let stripSig = '', faceEls = [];
  function faceButton(p) {
    const key = sheetWhoOf(p);
    const face = h('span', { class: 'vface', 'data-c': colourOfName(p.me ? ME : p.name) }, initialOf(p.me ? ME : p.name));
    const el = h('button', { type: 'button', class: 'vsf' }, face, h('span', { class: 'vsn' }, p.me ? ME : p.name));
    return press(el, { tap: () => { current = key; follow = true; paint(); } });
  }
  function paintFaceOn(el, p) {
    const on = sheetWhoOf(p) === current, face = el.querySelector('.vface');
    face.classList.toggle('talk', p.talks === true);
    const mark = face.querySelector('.mb');
    if (p.muted && !mark) face.append(h('span', { class: 'mb', icon: 'microphone-slash', 'aria-hidden': 'true' }));
    else if (!p.muted && mark) mark.remove();
    const picture = p.picture || '';
    if (picture !== (el.dataset.picture || '')) { el.dataset.picture = picture; face.querySelector('.vpic')?.remove(); }
    if (picture) showPictureOn(face, picture, (value) => store.getVoicePicture(value));
    el.classList.toggle('on', on);
    el.setAttribute('aria-pressed', String(on));
    el.setAttribute('aria-label', faceLabelOf(p));
  }
  function paintStrip() {
    const sig = stripSigOf(people);
    if (sig !== stripSig) {
      stripSig = sig;
      faceEls = people.map(faceButton);
      strip.replaceChildren(...faceEls);
    }
    people.forEach((p, i) => paintFaceOn(faceEls[i], p));
    if (follow) {
      follow = false;
      const on = strip.querySelector('.on');
      if (on) strip.scrollLeft = on.offsetLeft - strip.clientWidth / 2 + on.offsetWidth / 2;
    }
  }

  // ---- the values: what a slider shows, and what it sends
  const pcValue = (target) => {
    if (target === 'mic') return V()?.sound?.micLevel ?? 0;
    if (target === 'sound') return V()?.sound?.soundLevel ?? 0;
    return personOf(target)?.volume ?? 100;
  };
  const faderFor = (target) => (target === 'mic' ? micFader : target === 'sound' ? soundFader : personFader);
  // a value on the way, or a finger on the slider, keeps the own value; after the PC's answer see keepsOwn
  const live = (target) => senders.get(target)?.busy() === true || faderFor(target).grabbing();
  const shownOf = (target) => {
    if (held.has(target) && (live(target) || keepsOwn({ own: held.get(target), pc: pcValue(target), answeredAt: answeredAt.get(target), now: performance.now() }))) return held.get(target);
    return pcValue(target);
  };
  const repaint = () => { if (open) paint(); };
  function move(target, value) {
    const fields = changeOf(target, value);
    held.set(target, numberOf(fields));
    if (!senders.has(target)) {
      senders.set(target, createSetSender({
        send: (f) => (isPerson(target) ? store.setVoicePerson(f) : store.setVoice(f)),
        onAnswer: (answer) => {
          if (answer.ok) answeredAt.set(target, performance.now());
          else {
            if (!live(target)) { held.delete(target); answeredAt.delete(target); }   // a refusal drops the own value at once
            say(answer.message || 'Went wrong');
          }
          repaint();
          if (answer.ok) setTimeout(repaint, ANSWER_HOLD_MS);
        },
      }));
    }
    senders.get(target).push(fields);
    paint();
  }
  // a switch or a key asks at once (no value to hold)
  function ask(change) {
    Promise.resolve(store.setVoice(change)).then((answer) => { if (!answer.ok) say(answer.message || 'Went wrong'); if (open) paint(); });
  }

  // ---- the person's pane
  const pName = h('b', { class: 'sh-name' }), pState = h('span', { class: 'sh-state' });
  const personFader = fader({
    label: 'User Volume', get: () => shownOf(current) / 200,
    set: (v) => move(current, v * 200), done: repaint, text: (v) => volumeText(v * 200),
  });
  const pVal = h('span', { class: 'num sh-val' });
  const pMute = button({
    label: 'Mute', icon: 'speaker-slash', cls: 'sh-mfm',
    tap: () => { const p = personOf(current); if (p) Promise.resolve(store.setVoicePerson({ person: p.id, hushed: p.hushed !== true })).then((a) => { if (!a.ok) say(a.message || 'Went wrong'); if (open) paint(); }); },
  });
  const pBack = button({ label: 'Back to 100%', icon: 'clock-counter-clockwise', tap: () => move(current, 100) });
  const personEl = h('div', { class: 'vpane' },
    h('div', { class: 'sh-who' }, pName, pState),
    h('span', { class: 'sh-t' }, 'User Volume'),
    h('div', { class: 'sh-row' }, h('div', { class: 'sh-fader' }, personFader, h('i', { class: 'tick' })), pVal),
    h('div', { class: 'sh-keys' }, pMute, pBack),
    h('p', { class: 'sh-note' }, 'Only you hear the change.'));

  // ---- "You": Input Volume (0 to 100) and Output Volume (0 to 200), each with its square key; then Push to Talk
  const yState = h('span', { class: 'sh-state' });
  const micFader = fader({ label: 'Input Volume', get: () => shownOf('mic') / 100, set: (v) => move('mic', v * 100), done: repaint, text: (v) => volumeText(v * 100) });
  const micVal = h('span', { class: 'num sh-val' });
  const micKey = button({ icon: 'microphone', square: true, tap: () => ask({ muted: V()?.muted !== true }) });
  const soundFader = fader({ label: 'Output Volume', get: () => shownOf('sound') / 200, set: (v) => move('sound', v * 200), done: repaint, text: (v) => volumeText(v * 200) });
  const soundVal = h('span', { class: 'num sh-val' });
  const soundKey = button({ icon: 'headphones', square: true, tap: () => ask({ deafened: V()?.deafened !== true }) });
  const pttWord = h('span', { class: 'bw' });
  const pttKey = button({ label: 'Push to Talk', icon: 'hand-palm', cls: 'sw56', tap: () => ask({ pushToTalk: V()?.sound?.pushToTalk !== true }) });
  pttKey.querySelector('.cap').append(pttWord);
  const youEl = h('div', { class: 'vpane' },
    h('div', { class: 'sh-who' }, h('b', { class: 'sh-name' }, ME), yState),
    h('div', { class: 'sh-row' }, micKey, h('div', { class: 'sh-lab' }, h('span', { class: 'sh-t' }, 'Input Volume', micVal), h('div', { class: 'sh-fader' }, micFader))),
    h('div', { class: 'sh-row' }, soundKey, h('div', { class: 'sh-lab' }, h('span', { class: 'sh-t' }, 'Output Volume', soundVal), h('div', { class: 'sh-fader' }, soundFader, h('i', { class: 'tick' })))),
    h('div', { class: 'sw-row' }, pttKey));
  const noteEl = h('p', { class: 'sh-note vnote', hidden: true });

  function paintPane() {
    const you = current === ME;
    youEl.hidden = !you;
    personEl.hidden = you;
    if (you) {
      const v = V() ?? {};
      setText(yState, personStateWord(meOf()));
      micFader.update(); setText(micVal, `${shownOf('mic')}%`);
      const micOn = v.muted !== true, deafOn = v.deafened !== true;
      drawIcon(micKey.querySelector('.ic'), micOn ? 'microphone' : 'microphone-slash');
      drawIcon(soundKey.querySelector('.ic'), deafOn ? 'headphones' : 'speaker-slash');
      micKey.classList.toggle('lit', micOn); micKey.classList.toggle('hushed', !micOn); micKey.dataset.c = micOn ? 'green' : 'slate';
      soundKey.classList.toggle('lit', deafOn); soundKey.classList.toggle('hushed', !deafOn); soundKey.dataset.c = deafOn ? 'green' : 'slate';
      micKey.setAttribute('aria-label', `Mute, ${micOn ? 'Mic on' : 'Muted'}`);
      soundKey.setAttribute('aria-label', `Deafen, ${deafOn ? 'Sound on' : 'Deafened'}`);
      soundFader.update(); setText(soundVal, `${shownOf('sound')}%`);
      const pttOn = v.sound?.pushToTalk === true;
      pttKey.classList.toggle('lit', pttOn); pttKey.dataset.c = pttOn ? 'green' : 'slate';
      setText(pttWord, switchWordOf('pushToTalk', pttOn));
    } else {
      const p = personOf(current);
      if (!p) return;
      const hushed = p.hushed === true;
      setText(pName, p.me ? ME : p.name); setText(pState, personStateWord(p));
      personFader.update(); setText(pVal, volumeText(shownOf(current)));
      pMute.classList.toggle('on', hushed); setText(pMute.querySelector('.lb'), hushWordOf(hushed));
      personEl.classList.toggle('hushed', hushed);
      pBack.hidden = !backShown(shownOf(current));
    }
    noteEl.hidden = note === '';
    setText(noteEl, note);
  }
  function paint() {
    paintStrip();
    paintPane();
  }

  const body = h('div', { class: 'vpeople' }, strip, personEl, youEl, noteEl);
  const close = sheet(root, 'Voices', body, {
    onClose: () => { open = false; unsubscribe(); clearTimeout(noteTimer); onClose(); },
  });
  // the Voice as the PC sends it: a change of the channel's people, or leaving the channel (the sheet closes)
  function onVoice() {
    if (!open) return;
    const voice = V();
    if (!inChannel(voice)) return close();
    const after = voice.people ?? [];
    if (!hasKey(after, current)) {
      const next = nextAfterLeave(people, after, current);
      if (next === null) return close();
      const gone = personOf(current);
      current = next;
      follow = true;
      note = leftLineOf(gone?.name ?? '');
      clearTimeout(noteTimer);
      noteTimer = setTimeout(() => { note = ''; paint(); }, LEFT_MS);
    }
    people = after;
    paint();
  }
  unsubscribe = store.subscribe(onVoice);
  onVoice();
  return close;
}
