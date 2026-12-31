// The PC page: the PC's readings, its AI limits and its power buttons. One column on a phone; from 600 wide, rows.
// Built once; then only text, classes and styles change. The rules are in model.js, the question sheet in deck/ask.js.
// What the PC does not allow is not built or shown, and nothing is watched that the page does not show.
import { h, setText, deckKey, nameNodes } from '../look/core.js';
import { askSheet } from '../deck/ask.js';
import { openChatTap } from '../deck/chat-tap.js';
import { createRunMemory, keyView } from '../deck/model.js';
import { limitsOf, powerOf, powerOutcome, POWER, aiService, batteryOf } from './model.js';
import { createReadings, paintLimit } from './parts.js';
import { createChatKeys, createChatSay } from '../deck/chats.js';
import { chatOffWords, chatQuietWords } from '../deck/chats-model.js';
import { createNetworkBox } from './network-box.js';
import { openSpeedSheet } from './speed-sheet.js';

const CLOCK_MS = 30_000;          // "Resets in" goes on by itself while the page shows

/** Builds the PC page once inside `root`. `kept` holds the last news the PC sent (deck/kept.js), so the readings, the graphs
 *  and the limits are there when the page opens. show({ system, usage }) says what the PC allows: `system` the readings and
 *  the power buttons, `usage` the AI limits. hide() takes the streams off again. `chats` is the AI chats
 *  (deck/chats-watch.js), listed above the AI limits. */
export function createPc({ root, store, kept, chats }) {
  let showing = false;
  let flags = { system: false, usage: false };
  const watched = new Set();
  let unsubscribe = null;
  let clock = null;
  let shutAsk = () => {};
  let memory = createRunMemory();   // Sent and Failed on the power keys, as on the Deck's
  let deviceSeen;                   // the PC the memory belongs to: another PC starts with none
  let timer = null;               // for the next change the memory knows of
  const online = () => store.getState().connection === 'ready';

  const readings = createReadings({ watts: true });

  // ---- the Network box, after Disk: the rates, the sentence and Test speed, which opens the speed test sheet (pc/speed-sheet.js)
  let shutSpeed = null;            // the speed test sheet's close, while it is open
  const openSpeed = () => { if (!shutSpeed) shutSpeed = openSpeedSheet({ root, store, onClosed: () => { shutSpeed = null; } }); };
  const network = createNetworkBox({ onTest: openSpeed });

  // ---- the Battery box, beside it. Only a PC with a battery of its own has it; the box is hidden otherwise (it takes no
  // room, and Network is as wide as the page). Name, watts, percent and words come in that order for a screen reader.
  const wattsShown = h('span', { 'aria-hidden': 'true' }), wattsSaid = h('span', { class: 'sr-only' });
  const batteryBig = h('b', { class: 'big num' }), batteryMeter = h('div', { class: 'meter' }, h('i'));
  const batteryLine = h('p', { class: 'bat-line' }), batteryHealth = h('p', { class: 'sl bat-health', hidden: true });
  const battery = h('div', { class: 'well stat bat', hidden: true },
    h('div', { class: 'sthead' }, h('span', { class: 'sl' }, 'Battery'), h('span', { class: 'w' }, wattsShown, wattsSaid)),
    h('p', { class: 'bat-level' }, batteryBig), batteryMeter, h('div', { class: 'bat-words' }, batteryLine, batteryHealth));
  readings.el.append(network.el, battery);
  function paintBattery(system) {
    const b = batteryOf(system);
    battery.hidden = !b;
    network.el.classList.toggle('alone', !b);
    battery.classList.toggle('low', Boolean(b?.low));
    if (!b) return;
    setText(batteryBig, `${Math.round(b.percent)}%`);
    setText(wattsShown, b.watts);
    setText(wattsSaid, b.wattsSay);
    setText(batteryLine, b.line);
    batteryMeter.style.setProperty('--v', b.percent / 100);
    batteryMeter.classList.toggle('bad', b.low);
    setText(batteryHealth, b.health);
    batteryHealth.hidden = !b.health;
  }

  // ---- AI chats: each one in full, above the AI limits. A chat that waits is a button (its sheet: deck/chat-tap.js); the
  // others lie flat and cannot be pressed.
  // a chat that waits is a button (its sheet: deck/chat-tap.js); the others lie flat and cannot be pressed
  const chatKeys = createChatKeys({ full: true, tap: (v) => openChatTap({ root, store, program: v.name }), pressable: (v) => v.state === 'needs' });
  const say = createChatSay(root);
  const chatHead = h('h2', {}, 'AI chats');
  const offBox = () => { const b = h('b'), p = h('p'); return { el: h('div', { class: 'chat-off', hidden: true }, b, p), b, p }; };
  const chatOff = offBox();          // no right: above the chats
  const chatOffPrograms = offBox();  // programs switched off on the PC: under the chats that do show
  const chatQuiet = h('p', { class: 'well quiet soft', hidden: true });
  const chatGrid = h('div', { class: 'chatgrid' });
  const chatsBox = h('section', { class: 'chats', hidden: true }, chatHead, chatOff.el, chatQuiet, chatGrid, chatOffPrograms.el);
  function paintOff(box, words) {
    box.el.hidden = !words;
    if (words) { setText(box.b, words.head); setText(box.p, words.body); }
  }
  // the words under the chats: the right is off (how to switch it on), a program is switched off on the PC, the PC is away,
  // or nothing is working
  function paintChats(right, views, on, programs) {
    if (right !== 'given' && right !== 'missing') { chatsBox.hidden = true; chatKeys.arrange(chatGrid, []); return; }
    chatsBox.hidden = false;
    const off = chatOffWords(programs, right);
    paintOff(chatOff, right === 'missing' ? off : null);
    paintOff(chatOffPrograms, right === 'given' ? off : null);
    const words = right === 'missing' ? '' : !on ? 'AI chats show again when the PC is back.' : chatQuietWords(programs, right, views);
    setText(chatQuiet, words);
    chatQuiet.hidden = !words;
    chatKeys.arrange(chatGrid, views.map((v) => chatKeys.keyOf(v)));
    chatKeys.prune(new Set(views.map((v) => v.id)));
    say.update(views);
  }

  // ---- AI limits: one sunk box per provider. A box is rebuilt only when its own rows or name change.
  const aiHead = h('h2', {}, 'AI limits');
  const ai = h('div', { class: 'ai' }, aiHead);
  const limits = new Map();       // provider id -> { box, sig, rows, note }
  const sigOf = (p) => JSON.stringify([p.name, p.rows.map((r) => [r.key, r.name])]);
  function limitBox(p) {
    const rows = p.rows.map((row) => {
      const right = h('span', { class: 'num' }), meter = h('div', { class: 'meter' }, h('i')), reset = h('p', { class: 'sl' });
      return { right, meter, reset, el: h('div', { class: 'lrow' }, h('div', { class: 'lline' }, h('span', { class: 't14' }, row.name), right), meter, reset) };
    });
    // "From 12 minutes ago" sits beside the name when the numbers are out of date
    const ago = h('span', { class: 'sl', hidden: true });
    const head = h('div', { class: 'lhead' }, h('h3', {}, ...nameNodes(p.name)), ago);
    const note = h('p', { class: 'sl', hidden: true });
    const box = h('div', { class: 'well lim', 'data-ai': aiService(p.id) }, head, rows.map((r) => r.el), note);
    return { box, rows, note, ago, sig: sigOf(p) };
  }
  function paintLimits(s) {
    const list = limitsOf(kept.usage, Date.now() + s.pcClockOffsetMs);
    const ids = new Set();
    for (const p of list) {
      ids.add(p.id);
      let entry = limits.get(p.id);
      if (!entry || entry.sig !== sigOf(p)) {
        const next = limitBox(p);
        if (entry) entry.box.replaceWith(next.box);
        limits.set(p.id, next);
        entry = next;
      }
      // numbers out of date are grey: no warning colour on them
      entry.box.classList.toggle('old', p.ago !== null);
      setText(entry.ago, p.ago ?? '');
      entry.ago.hidden = p.ago === null;
      p.rows.forEach((row, i) => {
        const r = entry.rows[i];
        setText(r.right, row.used);
        paintLimit(r.meter, row.percent, p.ago !== null);
        setText(r.reset, row.reset);
        r.reset.classList.toggle('ahead', Boolean(row.ahead?.runsOut));   // a limit that runs out: the light colour
      });
      setText(entry.note, p.note ?? '');
      entry.note.hidden = !p.note;
    }
    for (const [id, entry] of limits) if (!ids.has(id)) { entry.box.remove(); limits.delete(id); }
    // the boxes in the PC's order; a box is moved only where it is not already
    let prev = aiHead;
    for (const p of list) {
      const box = limits.get(p.id).box;
      if (prev.nextElementSibling !== box) prev.after(box);
      prev = box;
    }
  }

  // ---- power: a tray of keys, as many columns as there are buttons (at least three). All but Lock ask first.
  const powerKeys = new Map();    // action -> its key, made once
  const powerGrid = h('div', { class: 'grid pc-power' });
  function powerView(p, away) {
    const base = { id: p.action, name: p.name, color: p.color, away, lamp: false, word: '', time: '', say: '' };
    return keyView(base, memory.look(p.action, Date.now()), p.icon);
  }
  for (const p of POWER) {
    const key = deckKey(powerView(p, false), { tap: () => pressPower(p) });
    key.hidden = true;
    powerKeys.set(p.action, key);
    powerGrid.append(key);
  }
  const powerBox = h('div', { class: 'pwr', hidden: true }, h('h2', {}, 'Power'), h('div', { class: 'tray' }, powerGrid));
  function pressPower(p) {
    if (!online()) return;
    memory.pressed(p.action);     // a new press clears the failure
    if (p.ask) shutAsk = askSheet({ root, question: p.ask, action: p.name, onGo: () => sendPower(p) });
    else sendPower(p);            // Lock asks nothing first
    paint();
  }
  // the line for screen readers, as on the Deck
  function announce(p, word) {
    const say = root.querySelector('.say');
    if (say) setText(say, `${p.name}, ${word}`);
  }
  function answered(p, outcome) {
    if (outcome === 'sent') { memory.sent(p.action, Date.now()); announce(p, 'Sent'); }
    if (outcome === 'failed') { memory.refused(p.action, 'Failed'); announce(p, 'Failed'); }
    paint();
  }
  function sendPower(p) {
    store.systemPower(p.action).then((result) => answered(p, powerOutcome(result)), () => answered(p, 'failed'));
  }
  function paintPower(s) {
    const list = flags.system ? powerOf(s) : [];
    const shown = new Set(list.map((p) => p.action));
    powerBox.hidden = list.length === 0;
    for (const p of POWER) {
      const key = powerKeys.get(p.action);
      key.hidden = !shown.has(p.action);
      if (shown.has(p.action)) key.update(powerView(p, !online()));
    }
    // four in a row, two in a row on a phone 339 px wide or less (the same rule as for the keys)
    const narrow = root.clientWidth > 0 && root.clientWidth <= 339;
    powerGrid.style.gridTemplateColumns = `repeat(${narrow ? 2 : Math.max(3, list.length)}, minmax(0, 1fr))`;
  }

  // ---- the page
  const el = h('section', { class: 'page p-pc', hidden: true }, readings.el, chatsBox, ai, powerBox);

  // another PC, or the same one after Disconnect: nothing of the old one stays on the power keys
  function onStore() {
    const s = store.getState();
    if (s.deviceId !== deviceSeen) {
      deviceSeen = s.deviceId;
      memory = createRunMemory();
    }
    paint();
  }

  function paint() {
    if (!showing) return;
    const s = store.getState(), on = online();
    el.classList.toggle('offline', !on);
    el.inert = !on;
    if (!on) shutAsk();          // the PC is away: a question about it closes
    readings.el.hidden = !flags.system;
    if (flags.system) {
      readings.paint(kept);
      paintBattery(kept.system);
      network.paint(kept, s.network, s.pcClockOffsetMs ?? 0);
    }
    ai.hidden = !flags.usage;
    if (flags.usage) paintLimits(s);
    paintChats(chats ? chats.right() : null, chats ? chats.views() : [], on, s.chatPrograms);
    paintPower(s);
    clearTimeout(timer);
    // the next change of a chat's shown time is waited for too, so that "Just now" turns into "1 min" on its own
    const waits = [memory.next(Date.now()), chats ? chats.nextChangeMs() : null].filter((ms) => ms !== null);
    timer = waits.length ? setTimeout(paint, Math.min(...waits)) : null;
  }

  function show(next = {}) {
    flags = { system: Boolean(next.system), usage: Boolean(next.usage) };
    if (!showing) {
      showing = true;
      el.hidden = false;
      say.reset();
      chats?.use('pc', true);
      unsubscribe = store.subscribe(onStore);
      clock = setInterval(paint, CLOCK_MS);
    }
    // the network reading is asked for only while the box is on the page (the PC may ask the internet then)
    for (const [stream, on] of [['system', flags.system], ['network', flags.system], ['usage', flags.usage]]) {
      if (on && !watched.has(stream)) { watched.add(stream); store.watch(stream); }
      else if (!on && watched.has(stream)) { watched.delete(stream); store.unwatch(stream); }
    }
    onStore();
  }

  function hide() {
    if (!showing) return;
    showing = false;
    unsubscribe?.();
    unsubscribe = null;
    clearInterval(clock);
    clock = null;
    clearTimeout(timer);
    timer = null;
    for (const stream of watched) store.unwatch(stream);
    watched.clear();
    chats?.use('pc', false);
    shutAsk();
    shutSpeed?.();
    el.hidden = true;
  }

  return { el, show, hide };
}
