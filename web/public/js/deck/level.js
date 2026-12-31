// The controls that are not buttons, drawn in the Deck's grid: a wheel (with its number, or a wheel of keys with none) and
// a slider in a card, and one of a few as a block of keys. The rules are in level-model.js; the wheel and the slider are
// the look's (look/core.js), the keys are the Deck's own (deckKey). One object is made per macro and kind; deck.js keeps it
// while the PC keeps the macro, and gives it each list the PC sends.
import { h, setText, drawIcon, drawLogo, button, wheel, fader, deckKey } from '../look/core.js';
import { crossedOf } from './crossed.js';
import {
  readOf, failWord, percentText, createSetSender, createTurnSender, stepCounter, createLevelView,
  hasMuteKey, isMuted, muteKeyFits, saidOf, choicePicture, pcPercentOf, keyIconOf,
} from './level-model.js';
import { nearestColour, pictureFor } from './model.js';

const WORD_MS = 3000;           // a failure is said on the control this long
const TURN_MS = 100;            // while a wheel of keys turns, what waits goes out this often
const BLIND_SAID = 'Turn to press keys';

/**
 * `kind` is 'wheel', 'slider' or 'one'; `blind` a wheel of keys. `store` is the app store (setLevel, turnKeys, choose);
 * `repaint()` asks the Deck to paint again, for the words that time out. Returns the control: `el` (its element),
 * `kind`, `blind`, `update(macro, state, { online })` (state: the PC's MacroState, undefined when not known yet),
 * `letGo()` (a finger on it lets go), `stop()` and `reset()` (another PC).
 */
export function createLevel({ id, kind, blind = false, store, repaint }) {
  let macro = null, read = { value: null, word: null, chosen: null, missing: [] }, online = false, away = true;
  let said = '';   // why a dimmed program cannot be read (OBS closed): the wheel's word, a scenes button's spoken label
  const view = createLevelView();   // what a wheel or a slider shows: the device's own value, or the PC's
  let shown = 0;                    // the value a wheel or slider shows now
  let lastState;                    // the PC's state as the Deck last gave it
  let lastSent = null;              // the last whole percent sent
  let failure = null, failTimer = null;   // { word, key } said on the control for 3 s
  let pick = null;                  // the output the person chose, shown until the PC says so (one of a few)
  let pos = 0;                      // a wheel of keys: where it is, without an end
  let turnTimer = null;
  let muted = false;                // a wheel of an app button: its program says the input is muted
  let muteKey = null;               // ...and its square key, at the wheel's left (drawn only where it fits)
  const grow = globalThis.ResizeObserver ? new ResizeObserver(() => paintMute()) : null;   // the card changes size

  // ---- sending: one value on the way at a time, the newest waiting one goes next
  const setter = createSetSender({
    send: (v) => store.setLevel(id, v),
    onAnswer: (answer) => {
      if (!answer.ok) {
        failure = { word: failWord(answer.code, kind), key: null };
        clearTimeout(failTimer);
        failTimer = setTimeout(() => { failure = null; repaint(); }, WORD_MS);
      }
      view.answered(answer, setter.busy(), lastState);
      repaint();
    },
  });
  const turns = createTurnSender({
    send: (n) => store.turnKeys(id, n),
    onAnswer: (answer) => {
      if (!answer.ok) {
        failure = { word: failWord(answer.code, kind), key: null };
        clearTimeout(failTimer);
        failTimer = setTimeout(() => { failure = null; repaint(); }, WORD_MS);
      }
    },
  });
  const counter = stepCounter(0);
  function ensureTurning() {
    if (turnTimer !== null) return;
    turnTimer = setInterval(() => {
      turns.pump();
      if (!turns.busy() && !(wheelEl?.grabbing?.())) { clearInterval(turnTimer); turnTimer = null; }
    }, TURN_MS);
  }
  // a control that cannot be read or is out of reach takes no turn: it stays where it is
  function write(v) {
    if (blind) {
      if (!online || read.word !== null) return;
      pos = v;
      const steps = counter.move(v);
      if (steps) { turns.add(steps); ensureTurning(); }
      return;
    }
    if (!online || away) return;
    // the PC gets whole percents, and only when they change: a turn that rests does not send the same number again
    const whole = Math.round(v * 100) / 100;
    if (whole === lastSent) { view.moved(v); shown = v; present(); return; }
    lastSent = whole;
    view.wrote(v);
    shown = v;
    setter.push(whole);
    present();
  }

  // ---- the parts of each kind, made once
  const name = h('span', { class: 'nm' });
  const icon = h('span', { class: 'ic' });
  const num = h('b', { class: 'num' });
  let wheelEl = null, sliderEl = null, keys = [], keyChoices = '', block = null;
  let card;
  if (kind === 'wheel') {
    wheelEl = wheel({
      label: '', notches: 10, free: blind, numbered: !blind,
      get: () => (blind ? pos : shown),
      set: write,
      quiet: () => ({ muted: away || muted, away }),
      text: (v) => (blind ? BLIND_SAID : away ? (read.word ?? '') : percentText(v)),
    });
    if (blind) {
      card = h('div', { class: 'ctl blind', role: 'group' }, h('div', { class: 'h' }, icon, name, num), wheelEl);
    } else {
      muteKey = button({ icon: 'microphone', square: true, color: 'slate', title: 'Mute', tap: pressMute });
      muteKey.hidden = true;
      card = h('div', { class: 'ctl wheelctl', role: 'group' }, h('div', { class: 'h' }, name, num), h('div', { class: 'vol' }, muteKey, wheelEl));   // the mute key shows the picture: the name has the room
    }
  } else if (kind === 'slider') {
    sliderEl = fader({
      label: '', wheel: true,
      get: () => shown,
      set: write,
      text: (v) => (away ? (read.word ?? '') : percentText(v)),
    });
    sliderEl.classList.add('level');
    card = h('div', { class: 'ctl slider' }, h('div', { class: 'h' }, icon, name, num), sliderEl);
  } else {
    block = h('div', { class: 'one', role: 'radiogroup' });
    card = block;
  }
  card.dataset.kind = kind;
  card.dataset.id = id;
  // a finger on the card is not a swipe between pages: only the page's own pointer starts those
  card.addEventListener('pointerdown', (e) => e.stopPropagation());
  grow?.observe(card);

  // ---- the value a wheel or slider shows, the words and the number
  function sync(m, state, opts) {
    macro = m;
    online = opts.online;
    lastState = state;
    muted = isMuted(m, state);
    read = readOf(m, state, { gone: state?.gone ?? [] });
    said = saidOf(state);
    if (said) read = { ...read, word: kind === 'one' ? null : said };
    if (kind !== 'one') {
      // a finger on it, or a turn of its own on its way: the PC does not move it then
      const held = wheelEl ? wheelEl.grabbing() || wheelEl.moving() : sliderEl.grabbing();
      shown = view.show({ value: read.value, state, held, online, busy: setter.busy() });
      // with nothing of ours on the way, the PC's number is what it has: a turn to that same number must still go out
      if (!view.pending() && read.value !== null) lastSent = Math.round(read.value * 100) / 100;
      away = !online || read.word !== null || (!blind && read.value === null);
    } else {
      away = !online || read.word !== null || Boolean(said);
    }
  }

  /** The Deck calls this on each paint with the PC's macro and its state (undefined: not known yet). */
  function update(m, state, opts) {
    sync(m, state, opts);
    const label = m.label || m.id;
    setText(name, label);
    drawLogo(icon, opts?.art ?? null, pictureFor(m));
    const colour = nearestColour(m.color);
    card.dataset.c = colour;
    card.classList.toggle('away', away);
    if (kind === 'one') return paintOne(m, label, colour);
    (wheelEl ?? sliderEl).setAttribute('aria-label', label);
    (wheelEl ?? sliderEl).setAttribute('aria-disabled', String(away));
    sliderEl?.classList.toggle('nolen', away);
    (wheelEl ?? sliderEl).update();
    present();
    paintMute();
  }

  // what the card shows of the value: the number, or the PC's word for why there is none; a failure says its two words
  function present() {
    let text = '';
    if (failure) text = failure.word;
    else if (!online) text = '';
    else if (read.word) text = read.word;
    else if (muted) text = 'Muted';
    else if (!blind && (read.value !== null || view.pending())) text = (!view.pending() && pcPercentOf(lastState)) || percentText(shown);
    setText(num, blind ? '' : text);
    num.classList.toggle('bad', Boolean(failure));
    num.classList.toggle('soft', Boolean(read.word) || Boolean(failure) || muted);
    // a number is claimed only for what can be read: not playing, not here and not known yet have a word, no number
    if (wheelEl) { wheelEl.say(); if (away || blind) wheelEl.removeAttribute('aria-valuenow'); }
    else { sliderEl.update(); if (away) sliderEl.removeAttribute('aria-valuenow'); }
  }

  // ---- one of a few: a block of keys, the chosen one lit; a tap chooses (a Choose request)
  function paintOne(m, label, colour) {
    const choices = m.choices ?? [];
    const sig = choices.map((c) => `${c.id}\n${c.label}\n${c.icon}`).join('\n');
    if (sig !== keyChoices) {
      keyChoices = sig;
      keys = choices.map((c) => deckKey({ id: c.id, name: c.label, color: colour, icon: choicePicture(c, m), state: 'ready' }, { tap: () => chooseOne(c.id) }));
      block.replaceChildren(...keys);
    }
    block.style.setProperty('--parts', Math.max(1, choices.length));
    block.setAttribute('aria-label', label);
    if (pick !== null && read.chosen === pick) pick = null;
    const chosen = pick ?? read.chosen;
    choices.forEach((c, i) => {
      const gone = read.missing.includes(c.id);
      const isOn = !gone && c.id === chosen;
      let word = '';
      if (!online) word = '';
      else if (failure && failure.key === c.id) word = failure.word;
      else if (read.word) word = read.word;
      else if (gone) word = 'Not connected';
      else word = '';   // the chosen one is lit; the others say nothing: the name is the whole key
      keys[i].update({
        id: c.id, name: c.label, color: colour, icon: choicePicture(c, m),
        // every output that can be chosen has its lamp, dark until it is the one chosen; one not connected has none
        state: isOn ? 'on' : 'ready', lamp: !gone, word, time: '', say: said, away: !online || gone || read.word !== null || Boolean(said),
      });
      keys[i].setAttribute('role', 'radio');
      keys[i].setAttribute('aria-checked', String(isOn));
    });
  }
  function chooseOne(choice) {
    if (!online || away) return;
    if (read.missing.includes(choice)) return;
    pick = choice;
    repaint();
    store.choose(id, choice).then((answer) => {
      if (answer.ok) return repaint();
      pick = null;
      failure = { word: failWord(answer.code, 'one'), key: choice };
      clearTimeout(failTimer);
      failTimer = setTimeout(() => { failure = null; repaint(); }, WORD_MS);
      repaint();
    });
  }

  // the mute key of an app button: its tap runs the button (the program mutes or opens the input); a refusal says why for 3 s
  function pressMute() {
    if (!online || away) return;
    store.runMacro(id).then((answer) => {
      if (!answer.ok) say(answer.message || failWord(answer.code, kind));
    });
  }
  function say(word) {
    failure = { word, key: null };
    clearTimeout(failTimer);
    failTimer = setTimeout(() => { failure = null; repaint(); }, WORD_MS);
    repaint();
  }
  // the key follows the mute and the PC's state; it is drawn only where the wheel keeps the drawing's width
  function paintMute() {
    if (!muteKey || !macro) return;
    grow?.observe(card);
    const shown = keyIconOf(macro), crossed = muted ? crossedOf(shown) : { icon: shown, slash: false };   // a mic wheel crosses its mic
    drawIcon(muteKey.querySelector('.ic'), crossed.icon);
    muteKey.classList.toggle('slashed', crossed.slash);
    muteKey.classList.toggle('hushed', muted);
    muteKey.setAttribute('aria-pressed', String(muted));
    muteKey.setAttribute('aria-disabled', String(away));
    muteKey.setAttribute('aria-label', `${muted ? 'Open' : 'Mute'} ${macro.label || macro.id}`);
    muteKey.hidden = !muteKeyFits(macro, lastState, card.clientWidth);
    if (muteKey.hidden) return;
    // the key is as high as the wheel, from the wheel's top; it is drawn only where it stays clear of the head line
    const wheelBox = (wheelEl ?? sliderEl).getBoundingClientRect(), head = card.querySelector('.h').getBoundingClientRect();
    muteKey.style.height = `${Math.round(wheelBox.height)}px`;
    const key = muteKey.getBoundingClientRect(), box = card.getBoundingClientRect();
    muteKey.hidden = !(wheelBox.height > 0 && key.top >= head.bottom && key.bottom <= box.bottom);
  }

  /** A finger on it lets go now (the device turned, the page was left): what it has is kept and sent. */
  function letGo() {
    if (kind === 'one') return;
    (wheelEl ?? sliderEl)?.letGo?.();
  }
  /** The page is shut: nothing keeps turning. */
  function stop() {
    clearInterval(turnTimer);
    turnTimer = null;
    clearTimeout(failTimer);
    failure = null;
    grow?.disconnect();
  }
  /** Another PC: nothing of the old one stays on the control. */
  function reset() {
    view.reset(); shown = 0; pick = null; pos = 0; failure = null; lastSent = null;
    counter.move(0);
  }

  return { el: card, kind, blind, id, update, letGo, stop, reset, chooseOne };
}
