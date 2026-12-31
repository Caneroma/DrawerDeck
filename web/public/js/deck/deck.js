// The Deck: the first screen. The readings, the page names and pages of buttons, the music bar under them, and how a
// press looks while it runs; on a tablet the readings and the AI limits are a column at the right (side.js). The rules
// are in model.js and player.js; the look comes from look/core.js.
import { h, setText, setWords, drawIcon, retryPictures, button, deckKey, sheet, menu, seg, slider, buzz, cancelPress, calm } from '../look/core.js';
import { createChatSay } from './chats.js';
import { createFailLine } from './fail-line.js';
import { offLineOf } from './chats-model.js';
import { createRow } from './row.js';
import { createHolding } from './holding.js';
import { askSheet } from './ask.js';
import { pagesOf, nearestColour, pictureFor, createRunMemory, LIST_WORDS, pressPlan, pressAnswer } from './model.js';
import { createStates, stateView } from './states.js';
import { createArtCache, keyArtOf, wantsArt } from './art-model.js';
import { arrangementOf, sizeOf } from './grid.js';
import { setSmallName, stateKindOf } from './small-name.js';
import { packedAfter, smallSteps } from './small.js';
import { createLevel } from './level.js';
import { createMicSlot } from './mic-slot.js';
import { createMicSound, micSlotOf, wantsMicLevel, levelOf, lampCountOf, quietView, slotRoomOf } from './mic-level-model.js';
import { levelKind, isBlind, saidOf } from './level-model.js';
import { createMusicTile } from './music-tile.js';
import { tileKindOf, tileSlotOf } from './tiles-model.js';
import { untilNextMinute } from '../pc/model.js';
import { createBarFollow } from './bar-follow.js';
import { createLimitsTile } from './limits-tile.js';
import { createTimerTile } from './timer-tile.js';
import { createTalkTile } from './talk-tile.js';
import { createInfoTile } from './info-tile.js';
import { infoPictureOf } from './info-model.js';
import { tapKindOf } from './info-tap-model.js';
import { openInfoSheet } from './info-sheet.js';
import { askOf, splitRows, isAppKey, appKeyView, askKeyOf } from './app-model.js';
import { createConnTile } from './conn-tile.js';
import { createVoiceTile } from './voice-tile.js';
import { openVoiceSheet } from './voice-sheet.js';
import { openVoicePeopleSheet } from './voice-people.js';
import { connectionPicture, namedIn } from './conn-model.js';
import { latestStepsRun, stepsView, sheetRows, sheetActions, notReadyRows, stepsSayOf, DONE_MS } from './steps-model.js';
import { openStepsSheet } from './steps-sheet.js';
import { openTimerSheet } from './timer-sheet.js';
import { TIMER_UP_PATTERN, createRinging, ringingOf, timerView, learnRinging } from './timer-model.js';
import { volumeRow, createCover, positionSlider, paintNowPlaying } from './music-parts.js';
import { createSide } from './side.js';
import { SIDE_EVENT } from './side-edit.js';
import { createDrawer } from './drawer.js';
import { followStart, followStep, HAND_MS } from './follow.js';
import { drawnAs, isBarred } from './barred-model.js';
import { followLine } from './follow-line.js';
import { followChoice } from '../settings/follow-choice.js';
import { enabledPages } from '../core/layout.js';
import { browserStorage } from '../core/persist.js';

const WATCHED = ['macros', 'system', 'media', 'usage', 'timers'];
const CLOCK_MS = 30_000;        // the numbers that are out of date turn so while one looks
const WAVE_MS = 900;
const TICK_MS = 250;            // the position in the tablet's music bar moves 4 times a second while it plays
const FIRST_FLAT_MS = 250;   // on first load the keys lie flat this long, then come up in a wave
const SAVED_PAGE = 'drawerdeck.page';
const HINT_MS = 1200;           // "Hold to stop" after a tap on a running script
const HINT = 'Hold to stop';
const COPY = {
  empty: 'No buttons here yet. You make them in DrawerDeck on the PC.',
};

// the boxes of the words in an element, text node by text node: what is drawn, not the blocks that hold it
const textRects = (el) => {
  const out = [], walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let node = walk.nextNode(); node; node = walk.nextNode()) {
    if (!node.textContent.trim()) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    out.push(...[...range.getClientRects()].filter((r) => r.width && r.height));
  }
  return out;
};

const countOf = (n) => (n === 1 ? '1 button' : (n || 'No') + ' buttons');

// the open page is remembered by name; a blocked storage just forgets it
function savedPage() {
  try { return localStorage.getItem(SAVED_PAGE); } catch { return null; }
}
function savePage(name) {
  try { localStorage.setItem(SAVED_PAGE, name); } catch { /* not kept this time */ }
}

// What a button's key shows: the run memory's view of it, and what the PC says about its state.
function viewOf(macro, look, online, known, pcNow) {
  const base = { id: macro.id, name: macro.label || macro.id, color: nearestColour(macro.color), away: !online, lamp: false, word: '', time: '', say: '' };
  return stateView(base, look, pictureFor(macro), macro, known, pcNow);
}

/** Builds the Deck once. `root` is the screen's root (it holds the sheets and the .say line); `store` is the app store;
 *  `kept` holds the last news the PC sent (deck/kept.js), so the readings and the music bar never start empty; `player` is
 *  the one player the Music page shares (made in ui/shell.js), so that the volume is the same on both. `chats` is the AI
 *  chats (deck/chats-watch.js); `onPc()` leads to the PC page. `ringing` is the page's registry of the timers that ring (the
 *  shell shares it with the header key); without one the Deck makes its own. */
export function createDeck({ root, store, kept, player, chats, onPc = () => {}, ringing: shared = null, follow = followChoice }) {
  let memory = createRunMemory();   // for the life of the page, so that a run's end is not lost on another tab
  let states = createStates();      // on, muted and running, as the PC says it
  let deviceSeen;                   // the PC the memory belongs to: another PC starts with none
  let showing = false;
  let unsubscribe = null;
  let timer = null;
  let clock = null;
  let waveTimer = null;
  let ticker = null;
  let first = true;               // still in the flat first load
  let lastOnline = false;
  let lastMacros = null;
  // a deck that follows the program in front (deck/follow.js): the rules' state, the hand's time, the fingers down, the line
  let followState = followStart();
  let handAt = -Infinity;          // when the person last changed the deck by hand: nothing moves by itself for 5 s after it
  let followWait = null;           // ms until a held move may go (deck/follow.js `wait`): the page wakes then, 250 ms while a hold is busy
  let fingers = 0;                 // fingers down on the Deck
  let frontWatched = false;        // the program in front is watched now (on show and Follow my PC on)
  // the mic's level (deck/mic-level-model.js): watched only while a mic button of the page in view is on, and its lamps
  // are painted on a timer only while it is watched (every 50 ms, 4 times a second with reduced motion)
  const micSound = createMicSound();
  const micSlots = new Map();     // macro id -> { slot, key, mode, n }: a mic key's slot, what it shows and its lamp count
  const micSaid = new Set();      // mic keys whose No sound was said since they were turned on
  let micLast = { shown: 0, quiet: false };   // the lamps' level and whether it is quiet, from the last step
  let micQuiet = false;           // the mic key says No sound now
  let micWatched = false;         // the level is watched now
  let voiceWatched = false;       // the Discord voice is watched now (a Voice tile is on a page, or its sheet is open)
  let voiceClose = null;          // the sheet of the voice channels, while it is open
  let voicePeopleClose = null;    // the sheet of the people of the channel (a face of the Voice tile), while it is open
  let micTimer = null;
  let micRefused = false;         // the PC refused the level on this connection: no second try until it connects again
  let micReady = false;           // the connection was ready at the last news
  let catalog = null;             // the PC's buttons, kept while the stream is off so the keys stay painted
  let shutAsk = () => {};
  let shutAll = () => {};
  const macroOf = new Map();      // macro id -> the latest macro
  const keyEls = new Map();       // macro id -> its key, made once
  const levelEls = new Map();     // macro id -> { sig, lv }: a wheel, slider or one of a few, made once per kind
  const tileEls = new Map();      // macro id -> { kind, tile }: the Music tile, made once per kind
  const bar = createBarFollow();  // the music bar follows the deck in view: hidden under a deck with a Music tile (deck/bar-follow.js)
  const wasState = new Map();     // macro id -> the state it was painted in, for the line for screen readers
  const hints = new Map();        // macro id -> until when its key says how to stop it
  // a button of several steps: the runs this device saw running or started, the PC's refusals, what each one shows and its sheet
  const stepsSeen = new Set();
  const stepsStarted = new Set();
  const stepsRefused = new Map();   // macro id -> the PC's sentence for a press it refused (NOT_READY), until the next press
  const stepsViews = new Map();     // macro id -> { view, rows, actions, run } as the Deck last painted it
  const connViews = new Map();      // macro id -> the view of a connection tile as the Deck last painted it (its rows are its sheet's)
  const appNotes = new Map();       // macro id -> { text, until } the PC's words for a refused tap on a button of another program
  const infoViews = new Map();      // macro id -> the info of a button of another program (OBS, Docker, Steam) as the Deck last painted it
  // a button's own picture from the PC (games, and any button with an icon hash and no icon): see art-model.js
  const artOf = createArtCache({
    fetchIcon: (id, hash) => store.getMacroIcon(id, hash),
    toUrl: (icon) => URL.createObjectURL(new Blob([icon.data], { type: icon.mime || 'image/png' })),
    release: (url) => URL.revokeObjectURL(url),
    online, paint,
  });
  let appSheet = null;              // { id, sheet } while the sheet of a button's rows is open
  const stepsAccepted = new Set();  // steps buttons whose press the PC accepted since the Deck last painted them: "Sent" is said once
  const stepsSaid = new Map();      // steps button -> the words the line last said for its steps (stepsSayOf)
  let stepsSheet = null;            // { id, sheet } while the sheet of a steps button is open
  let connSheet = null;             // { id, sheet } while the rows of a connection tile are open
  let stepsWait = null;             // ms until a Done ends: the Deck paints again then
  // the keys of the buttons that are held: down with the finger
  const holding = createHolding({
    hold: (id, again) => store.holdKeys(id, again),
    release: (id) => store.releaseKeys(id),
    lost: (id) => keyEls.get(id)?.letGo?.(),
    failed: (id) => { memory.refused(id, 'Failed'); paint(); },
  });
  // whatever is held comes up: the button cannot be seen any more, or cannot be trusted to hear the finger lift
  function letGo() {
    holding.upAll();
    cancelPress();
    letLevelsGo();
  }
  // a finger on a wheel or slider lets go: the device turned or the page was left, so nothing stays stuck
  function letLevelsGo() {
    for (const { lv } of levelEls.values()) lv.letGo();
    letTalksGo();
  }
  // a talk tile's finger lets the mic go as the keys do: the page is left, or the device turned, or the keys are moved about
  function letTalksGo() {
    for (const { tile } of tileEls.values()) tile.letGo?.();
  }
  // the same when the keys are only moved about, and nothing else that is being pressed is disturbed
  const letGoHeld = () => { if (holding.ids().length > 0) letGo(); letTalksGo(); };

  // ---- the strip: the row at the top of a phone (deck/row.js). Its cells are the PC's readings, the most urgent AI chat,
  // a running timer and the alerts, in the order and with the switches the device keeps (deck/row-model.js).
  // what rings on this device: one registry for the tile, the row and the side column (timer-model.js)
  const ringing = shared ?? createRinging({ changed: () => paint() });
  // the timers that ring now, by what the PC's list says: learned here once, the moment the list came
  function ringingNow(s) {
    const list = s.timers?.timers ?? [], at = s.timersAt ?? 0, t0 = performance.now();
    learnRinging(ringing, s.timers ? list : null, { receivedAt: at, nowAt: t0 });
    return ringingOf(list, ringing, { canRun: (s.scopes ?? []).includes('SCOPE_MACROS_RUN'), online: online(), receivedAt: at, nowAt: t0 });
  }
  const row = createRow({ root, store, kept, onPc, ringing, openTile: openTileFor });
  const say = createChatSay(root);
  const strip = h('div', { class: 'strip', role: 'group', 'aria-label': 'Readings, alerts, AI chats and timers' }, row.el);
  function paintStrip(s, ringNow) {
    if (!s) return;
    const on = online();
    const views = chats ? chats.views() : [];
    const allowed = enabledPages(s.layout);
    const pcNow = Date.now() + s.pcClockOffsetMs;
    row.paint(s, { pages: allowed, views, online: on, pcNow });
    say.update(views);
    strip.hidden = !allowed.includes('system') && !allowed.includes('usage') && views.length === 0 && !(s.alerts?.alerts ?? []).length && !ringNow.length;
    strip.classList.toggle('offline', !on);
  }

  // ---- the tablet's side column: the same news, shown at length
  const side = createSide({ root, kept, store, onPc, ringing, openTile: openTileFor, openVoice: () => openVoiceChannels() });
  function paintSide(s, ringNow) {
    const allowed = enabledPages(s.layout);
    const views = chats ? chats.views() : [];
    const alerts = s.alerts?.alerts ?? [];
    const running = (s.timers?.timers ?? []).filter((t) => t.state === 'TIMER_STATE_RUNNING' || t.state === 2);
    const shown = side.paint({
      system: allowed.includes('system'), usage: allowed.includes('usage'), pcNow: Date.now() + s.pcClockOffsetMs, online: online(),
      chatList: views, chatsOff: offLineOf(s.chatPrograms, s.chatsRight), alerts, timers: running, receivedAt: s.timersAt ?? 0, nowAt: performance.now(), ringList: ringNow, voice: s.voice ?? null,
    });
    el.classList.toggle('noside', shown.length === 0);   // the column shows nothing: the keys take the whole width
  }

  // ---- the pages of buttons: one panel per page name, moved by the finger
  const track = h('div', { class: 'track' });
  const pager = h('div', { class: 'pager offline' }, track);
  const panels = new Map();       // page name -> { panel, tray, grid, none, sig }
  let pageList = [];              // the pages on show, in the PC's order
  let namesSig = null;
  let target = 0;                 // the page in view
  let mine = savedPage();         // the open page by name: it stays open while pages come, go or move

  // the tiles are squares of the same size on every page (client.css, .panel): the short key is used on all of them,
  // because the normal key with a name of two lines and its state line does not fit a tile
  function makePanel() {
    const grid = h('div', { class: 'grid short' });
    const none = h('p', { class: 'none soft', hidden: true }, COPY.empty);
    const tray = h('div', { class: 'tray tight' }, grid, none);
    const panel = h('section', { class: 'panel' }, tray);
    return { panel, tray, grid, none, macros: [], data: null, sig: null };
  }
  function panelFor(name) {
    if (!panels.has(name)) panels.set(name, makePanel());
    return panels.get(name);
  }
  function keyFor(id) {
    if (!keyEls.has(id)) {
      keyEls.set(id, deckKey({ id, name: '', color: 'slate', icon: 'star', state: 'ready' }, {
        tap: () => pressId(id), hold: () => stopFor(id), keys: () => keysFor(id),
      }));
    }
    return keyEls.get(id);
  }
  // a wheel, slider or one of a few: made for its kind, and made again when the PC makes it another kind
  function levelFor(m) {
    const sig = levelKind(m) + (isBlind(m) ? ' blind' : '');
    let entry = levelEls.get(m.id);
    if (!entry || entry.sig !== sig) {
      entry?.lv.stop();
      entry = { sig, lv: createLevel({ id: m.id, kind: levelKind(m), blind: isBlind(m), store, repaint: () => paint() }) };
      levelEls.set(m.id, entry);
    }
    return entry.lv;
  }
  // the timer tile's tap: the list opens while the PC lets this device run buttons; an up timer is stopped at once
  const timerTap = (id, state) => {
    if (!canRun()) return;
    if (state === 'up') store.stopTimer(id);
    else openTimerSheet({ root, store, macroId: id });
  };
  const canRun = () => (store.getState().scopes ?? []).includes('SCOPE_MACROS_RUN');
  // the Music tile, the AI limits tile and the timer tile: made once per macro, and made again when the PC makes it another kind
  // a Voice tile is one slot for the 4 by 2 and another for the 2 by 1 (its look and its faces differ)
  const slotOf = (m) => (tileSlotOf(m) === 'voice' && sizeOf(m).high === 1 ? 'voice-small' : tileSlotOf(m));
  function tileFor(m) {
    const kind = slotOf(m);
    let entry = tileEls.get(m.id);
    if (!entry || entry.kind !== kind) {
      entry?.tile?.halt?.();
      entry?.tile?.dispose?.();
      const tile = kind === 'limits' ? createLimitsTile()
        : kind === 'timer' ? createTimerTile({ onTap: timerTap, onUp: () => buzz(TIMER_UP_PATTERN), ringing })
        : kind === 'talk' ? createTalkTile({ id: m.id, store, online })
        : kind === 'conn' ? createConnTile({ id: m.id, onOpen: openConnSheet })
        : kind === 'voice' || kind === 'voice-small' ? createVoiceTile({ kind: kind === 'voice' ? 'tile' : 'small', onOpen: openVoiceChannels, onFace: openVoicePeople, onJoin: (id) => store.joinVoice(id), onSet: (change) => store.setVoice(change), onPicture: (picture) => store.getVoicePicture(picture) })
        : kind === 'info' ? createInfoTile({ id: m.id, onTap: infoTap })
        : createMusicTile({ store, player, online, repaint: () => paint() });
      entry = { kind, tile };
      tileEls.set(m.id, entry);
    }
    return entry.tile;
  }
  const elementOf = (m) => (drawnAs(m) === 'level' ? levelFor(m).el : drawnAs(m) === 'tile' ? tileFor(m).el : keyFor(m.id));
  // A 1x1 key's name is put on its lines, and its state is always shown (deck/small.js has the rules; deck/small-name.js
  // measures). That is worked out only when the name, the kind of state (not its time) or the size of the tiles changes
  // (sizeGen counts the changes of size): a paint that changes nothing reads no layout.
  let sizeGen = 0;
  // whether what stands in the tile's face fits it: the cap is measured at its natural height (its flex column with no room
  // to share out), so that the picture's auto margin, which takes the free room, is not counted as content; a part still
  // opening (the state's line, 0 px until its transition runs) counts with the height its words need
  function naturalFits(key) {
    const cap = key.querySelector('.cap'), room = cap.offsetHeight;
    cap.style.height = 'auto';
    let need = cap.offsetHeight;
    for (const part of cap.children) need += Math.max(0, part.scrollHeight - part.offsetHeight);
    cap.style.height = '';
    return need <= room + 0.5;
  }
  function fitName(key) {
    const nm = key.querySelector('.nm');
    const kind = stateKindOf(key);
    const sig = `${nm.dataset.words}\n${kind}\n${sizeGen}\n${key.querySelector('.ic svg') ? 'pic' : ''}`;   // a picture that comes later is measured too
    if (key.dataset.fit === sig) return;
    if (!nm.clientWidth) return;   // not shown: measured when it is
    key.dataset.fit = sig;
    const name = nm.dataset.words;
    nm.style.fontSize = '';
    if (key.dataset.size !== '1x1') { key.classList.remove('packed'); delete nm.dataset.words; setWords(nm, name); return; }   // a wider key keeps its words
    fitSmall(key, key.offsetWidth >= 100);
  }
  // A 1x1 key shows its picture, its name on up to two lines and its state. What does not fit is made smaller in the order of
  // deck/small.js (smallSteps): the picture (18, then 16 px), then on a tablet the name (16, then 14 px), or on a phone the
  // packed layout (client.css, .key.packed) with its names 13, 12 and 11.5 px, and 11 and 10.5 px only when a single word is
  // too wide for its line. A word that still does not fit is cut with "…", and a name that still stands in two lines too
  // tall for the tile is put on one.
  function fitSmall(key, tablet) {
    const nm = key.querySelector('.nm'), svg = key.querySelector('.ic svg');
    key.classList.remove('packed');
    if (svg) svg.style.width = svg.style.height = '';
    const pic0 = svg ? parseFloat(getComputedStyle(svg).width) : 0, name0 = parseFloat(getComputedStyle(nm).fontSize);
    const steps = smallSteps({ pic0, name0, tablet });
    const apply = ({ pic, name, packed }) => { key.classList.toggle('packed', packed); if (svg) svg.style.width = svg.style.height = `${pic}px`; nm.style.fontSize = `${name}px`; };
    for (const step of steps) {   // packedAfter may add two smaller names to the end of the list
      apply(step);
      const fit = setSmallName(key, 2);
      if (fit.whole && naturalFits(key)) return;
      steps.push(...packedAfter(step, fit));
    }
    apply(steps.at(-1));
    setSmallName(key, 2);
    if (!naturalFits(key)) setSmallName(key, 1);
  }
  function fitAll() { sizeGen += 1; for (const key of keyEls.values()) fitName(key); }
  // The buttons in the order they are read (row by row when the PC arranged the page), each at its place and its size
  // (deck/grid.js). A page's buttons are put in its grid again only when their list, places or sizes change.
  function arrange(p) {
    const shown = arrangementOf(p.macros);
    const sig = shown.macros.map((m) => `${m.id} ${drawnAs(m)} ${levelKind(m) ?? tileKindOf(m) ?? ''} ${JSON.stringify([m.place, m.wide, m.high])}`).join('\n');
    if (p.sig !== sig) {
      p.sig = sig;
      letGoHeld();   // a key that is moved under a finger no longer hears it lift
      p.grid.replaceChildren(...shown.macros.map((m, n) => { const key = elementOf(m); key.style.setProperty('--n', n); return key; }));
    }
    for (const m of shown.macros) {
      const el = elementOf(m), at = shown.places?.get(m.id), size = sizeOf(m);
      el.dataset.size = `${size.wide}x${size.high}`;
      el.style.gridColumn = at ? `${at.column + 1} / span ${size.wide}` : `span ${size.wide}`;
      el.style.gridRow = at ? `${at.row + 1} / span ${size.high}` : `span ${size.high}`;
      // a button the person has not allowed yet (a deck from a file): the one check for every kind of button. It lies dim, says
      // so (client.css), and takes no touch: its element ignores the finger, and the press handlers see nothing.
      el.classList.toggle('barred', isBarred(m));
    }
  }
  function fill(p, macros) {
    p.macros = macros;
    const data = JSON.stringify(macros.map((m) => [m.id, levelKind(m), tileKindOf(m), m.choices?.length, m.place, m.wide, m.high, !!m.notAllowed]));
    if (p.data === data) return;
    p.data = data;
    arrange(p);
  }
  function setPanels() {
    pageList.forEach((page, i) => {
      const { panel } = panelFor(page.name);
      panel.inert = i !== target;
      panel.classList.toggle('far', Math.abs(i - target) > 1);
    });
  }
  // pages come, go and change places on the PC; the open one stays under the eye, or the one beside it if it went
  function syncPages(pages, loaded) {
    pageList = pages;
    const sig = pages.map((p) => p.name).join('\n');
    if (sig !== namesSig) {
      namesSig = sig;
      letGoHeld();
      shutAll();
      track.replaceChildren(...pages.map((p) => panelFor(p.name).panel));
      const i = pages.findIndex((p) => p.name === mine);
      const to = i < 0 ? Math.min(target, pages.length - 1) : i;
      const dx = (target - to) * swipe.width();
      target = to;
      // the placeholder page (no buttons yet) does not replace the one remembered
      if (pages.some((page) => page.macros.length > 0)) { mine = pages[to].name; savePage(mine); }
      swipe.shift(dx, to);
      setPanels();
    }
    for (const page of pages) {
      const p = panelFor(page.name);
      p.panel.setAttribute('aria-label', page.name);
      p.none.hidden = !(loaded && page.macros.length === 0);
      fill(p, page.macros);
    }
    namesAll.forEach((n) => { n.hidden = pages.length < 2 || !showing; });
    bar.set(pageList, target);
    paintNames();
  }

  // ---- the names of the pages, and every page at once. A tablet lists them under the button; a phone shows a sheet.
  function openAll(trigger) {
    letGo();
    if (root.clientWidth >= 900 && root.clientHeight > 480) {
      shutAll = menu(root, trigger, pageList.map((page, i) => ({ name: page.name, note: countOf(page.macros.length), chosen: i === target })), { label: LIST_WORDS.title, cols: 2, onPick: goTo });
      return;
    }
    const body = h('div', { class: 'all' }, h('h2', {}, LIST_WORDS.title), h('div', { class: 'allgrid' }, pageList.map((page, i) => {
      const el = button({ label: page.name, lit: i === target, cls: 'pgkey', tap: () => { shutAll(); goTo(i); } });
      el.querySelector('.cap').append(h('span', { class: 'cnt' }, countOf(page.macros.length)));
      if (i === target) el.setAttribute('aria-current', 'page');
      return el;
    })));
    shutAll = sheet(root, LIST_WORDS.title, body);
    const current = body.querySelector('[aria-current]'), box = body.parentElement;
    if (current && box) box.scrollTop = current.offsetTop - box.offsetTop - (box.clientHeight - current.offsetHeight) / 2;
  }
  // the page names come twice: under the readings (phone) and in the header (tablet); both show the one page state
  const allButton = () => {
    const b = button({ label: '+0', title: LIST_WORDS.all, cls: 'more', tap: () => openAll(b) });
    b.querySelector('.cap').append(h('span', { class: 'ic', icon: 'caret-down', 'aria-hidden': 'true' }));
    b.count = n => { b.querySelector('.lb').textContent = `+${n}`; b.setAttribute('aria-label', `${LIST_WORDS.all}, ${n} more`); };
    return b;
  };
  const pageNames = (cls) => {
    const names = seg({ items: () => pageList.map((p) => p.name), get: () => target, set: goTo, label: LIST_WORDS.title, all: allButton() });
    names.classList.add(cls);
    return names;
  };
  const namesSeg = pageNames('seg1');
  const names2 = pageNames('seg2');   // the header's row, for the tablet and the phone on its side
  names2.hidden = true;   // shown by syncPages, once the Deck shows
  const namesAll = [namesSeg, names2];
  const paintNames = () => { namesAll.forEach((n) => n.update()); paintSigns(); };
  // a deck with a program of its own (the PC's deck programs) shows the program's small sign on its tab
  function paintSigns() {
    const programs = new Set((catalog?.deckPrograms ?? []).map((d) => d.deck));
    for (const n of namesAll) [...n.row.querySelectorAll('button')].forEach((b, i) => {
      b.querySelector('.fsign')?.remove();
      if (!programs.has(pageList[i]?.name)) return;
      const sign = h('i', { class: 'fsign', 'aria-hidden': 'true' });
      drawIcon(sign, 'app-window');
      b.prepend(sign);
    });
  }

  function openPage(i) {
    target = i; mine = pageList[i].name; savePage(mine);
    setPanels();
    syncMicWatch();
    syncVoiceWatch();
  }
  function goTo(i) {
    handAt = Date.now();
    const far = Math.abs(i - target) > 1;
    openPage(i);
    if (!far) return swipe.go(i);
    swipe.jump(i); paintNames();   // further than the next page: it is just there, nothing rushes by
  }
  const swipe = slider(pager, track, {
    pages: () => pageList.length, at: () => target,
    turn: (i) => { handAt = Date.now(); openPage(i); },
    moving: (i) => namesAll.forEach((n) => n.place(i)),
    hold: (on) => { namesAll.forEach((n) => n.classList.toggle('dragging', on)); if (!on) { paintNames(); bar.settle(target); paint(); } },
  });

  const el = h('section', { class: 'page p-deck', hidden: true }, strip, namesSeg, pager, side.el);
  el.addEventListener('pointerdown', () => { fingers += 1; });
  for (const end of ['pointerup', 'pointercancel']) el.addEventListener(end, () => { fingers = Math.max(0, fingers - 1); });

  // why a press of this device failed (deck/fail-line.js): a line over the foot of the deck, its sheet on a tap
  const failLine = createFailLine({ page: el, root, keyOf: (id) => keyEls.get(id), labelOf: (id) => macroOf.get(id)?.label,
    hasSteps: (id) => (macroOf.get(id)?.stepNames?.length ?? 0) > 0, again: (id) => runMacro(id) });

  function online() { return store.getState().connection === 'ready'; }

  // ---- presses
  // `from` starts a button of several steps at that step (1 for the first); 0 is the first step too
  // `asked` is the question the person confirmed, word for word ("" when none): the PC refuses when it is not the question now
  function runMacro(id, confirmed, from = 0, asked = '') {
    failLine.hide();
    memory.pressed(id);
    stepsRefused.delete(id);
    states.press(id, Date.now());
    paint();
    store.runMacro(id, confirmed, from, asked).then((result) => {
      // a button of another program that the PC refuses says why on its key (the PC's words), for a moment
      if (!result.ok && result.message && macroOf.get(id)?.acts) {
        appNotes.set(id, { text: result.message, until: Date.now() + HINT_MS });
        setTimeout(paint, HINT_MS + 20);
      }
      memory.answered(id);
      // what the PC's answer means: an accepted press is started (the run shows when the list has it, never a failure); NOT_READY
      // keeps its sentence; a refusal because the button already runs is its own run's; any other refusal says Failed
      const answer = pressAnswer(result, memory.holds(id));
      if (answer === 'started') {
        memory.started(result.runId); stepsStarted.add(result.runId); vibrate();   // the run may have ended before this answer
        if ((macroOf.get(id)?.stepNames?.length ?? 0) > 0) { stepsAccepted.add(id); }
      } else if (answer === 'notready') stepsRefused.set(id, result.message || 'Not ready');
      else if (answer === 'failed') memory.refused(id, 'Failed');
      if (!result.ok) {
        states.refused(id);
        // refused while its script still runs: the PC is busy with it, so the key says how it is stopped
        if (macroOf.get(id)?.stoppable && memory.going(id)) hints.set(id, Date.now() + HINT_MS);
      }
      paint();
    });
  }
  // the one place that turns what ended into a vibration
  function vibrate() {
    for (const e of memory.events()) buzz(e.ok ? 20 : [30, 60, 30]);
  }
  function askFirst(id, from = 0) {
    letGo();
    const name = macroOf.get(id)?.label || id;
    shutAsk = askSheet({ root, question: `Run ${name}?`, action: name, onGo: () => runMacro(id, true, from) });
  }
  // the sheet of a button of several steps: while it runs, after a stop, and when its steps could not start
  function openSteps(id) {
    closeSteps();
    const sheet = openStepsSheet({
      root,
      title: macroOf.get(id)?.label || id,
      current: () => stepsViews.get(id),
      onStop: () => { store.stopMacro(id); paint(); },
      onFrom: (step) => (macroOf.get(id)?.confirm ? askFirst(id, step) : runMacro(id, false, step)),
      onClosed: () => { if (stepsSheet?.id === id) stepsSheet = null; },
    });
    stepsSheet = { id, sheet };
  }
  // the rows of a connection tile: its sheet (deck/info-sheet.js) shows them while the tile has rows, and the button's rows open it
  function connSheetOf(id) {
    const v = connViews.get(id);
    if (!macroOf.has(id) || !v || v.rows.length === 0) return null;
    return { title: v.rowsTitle, rows: v.rows, hint: v.rowsHint, opens: v.opens && canRun() };
  }
  // the sheet of the voice channels: the Voice is watched while it is open (syncVoiceWatch)
  function openVoiceChannels() {
    if (voiceClose) return;
    voiceClose = openVoiceSheet({ root, store, onClose: () => { voiceClose = null; syncVoiceWatch(); } });
    syncVoiceWatch();
  }
  // the sheet of a person (or You) of the channel: a face of the Voice tile opens it
  function openVoicePeople(who) {
    voiceClose?.();
    voicePeopleClose?.();
    voicePeopleClose = openVoicePeopleSheet({ root, store, who, onClose: () => { voicePeopleClose = null; syncVoiceWatch(); } });
    syncVoiceWatch();
  }
  // the Voice is watched while the Deck shows a Voice tile or a sheet of the Voice is open, and not otherwise
  function syncVoiceWatch() {
    const tile = [...pageList.flatMap((p) => p.macros ?? [])].some((m) => tileKindOf(m) === 'voice');
    const want = showing && (tile || voiceClose !== null || voicePeopleClose !== null);
    if (want === voiceWatched) return;
    voiceWatched = want;
    if (want) store.watch('voice');
    else store.unwatch('voice');
  }
  function openConnSheet(id) {
    if (connSheet?.id === id || !connSheetOf(id)) return;
    closeConn();
    const sheet = openInfoSheet({
      root, id,
      current: () => connSheetOf(id),
      open: (macroId) => store.openInfo(macroId),
      onClosed: () => { if (connSheet?.id === id) connSheet = null; },
    });
    connSheet = { id, sheet };
  }
  // ---- the buttons of other programs: a tap runs one (a question first when the PC sends one), a press on a list opens its rows
  function infoTap(id) {
    const kind = tapKindOf(infoViews.get(id), online());
    if (kind === 'sheet') return openAppSheet(id);
    if (kind !== 'act') return;
    const v = infoViews.get(id);
    if (!canRun() || !online() || v.info?.dimmed) return;   // the PC refuses a run of a dimmed button: nothing is sent
    const question = askOf(v.info);
    if (question) shutAsk = askSheet({ root, question, note: v.info?.askLine || undefined, action: askKeyOf(v.info), onGo: () => runMacro(id, true, 0, question) });
    else runMacro(id, false);
  }
  // the rows of a button: its sheet, a switch for each row the PC says a tap can change, and the keys of all of them
  function appSheetOf(id) {
    const v = infoViews.get(id);
    if (!macroOf.has(id) || !v || !v.rows) return null;
    const { switches, all } = splitRows(v.info.rows);
    return { title: v.info.rowsTitle || v.label, sub: v.info.line, rows: switches, all, hint: v.info.rowsHint, opens: false };
  }
  // `go(sheet)` runs a row on the sheet it opens (after a question's red key)
  function openAppSheet(id, go = null) {
    if (appSheet?.id === id || !appSheetOf(id)) return;
    closeApp();
    const sheet = openInfoSheet({
      root, id,
      current: () => appSheetOf(id),
      runRow: (rowId, confirmed, asked, can) => store.runRow(id, rowId, confirmed, asked, can),
      // the question replaces the rows' sheet (as a steps sheet's question does): the rows are opened again after it, by the red key
      // (and the row runs there, so a refusal shows in them) or by Cancel and a tap beside it
      askFirst: ({ question, action, go: again }) => {
        appSheet = null;
        shutAsk = askSheet({ root, question, action, onGo: () => openAppSheet(id, again), onClose: () => openAppSheet(id) });
      },
      onClosed: () => { if (appSheet?.id === id) appSheet = null; },
    });
    appSheet = { id, sheet };
    go?.(sheet);
  }
  function closeApp() {
    appSheet?.sheet.close();
    appSheet = null;
  }
  function closeConn() {
    connSheet?.sheet.close();
    connSheet = null;
  }
  // a release that waits for approval opens the tile of its project: the one release or workflow tile whose name is in the alert's
  // words, and only when it has rows. Else false, and the caller opens the alerts' sheet.
  function openTileFor(alert) {
    const hits = [...macroOf.values()].filter((m) => ['release', 'workflow'].includes(m.infoOf) && namedIn(m.label, alert?.name) && connSheetOf(m.id));
    if (hits.length !== 1) return false;
    openConnSheet(hits[0].id);
    return true;
  }
  function closeSteps() {
    stepsSheet?.sheet.close();
    stepsSheet = null;
  }
  // what a steps button shows: its newest run with steps, when this device saw it run (or started it); a refusal says so first
  function stepsOf(m, s, pcNow) {
    const run = latestStepsRun(s.macros?.runs, m.id);
    const seen = Boolean(run) && (stepsSeen.has(run.runId) || stepsStarted.has(run.runId));
    const shown = seen ? run : null;
    // the steps the PC sent with the button (stepNames) list the sheet of a press that could not start; a run that counts lists its own
    const view = stepsView({ run: shown, pcNow, seen, refused: stepsRefused.get(m.id) ?? '', names: m.stepNames ?? [] });
    const rows = shown ? sheetRows(shown) : view.state === 'notready' ? notReadyRows(m.stepNames ?? [], view.sentence) : [];
    const steps = { view, rows, actions: sheetActions(view), run: shown };
    stepsViews.set(m.id, steps);
    if (view.state === 'done') stepsWait = stepsWait === null ? Math.max(1, shown.finishedAtMs + DONE_MS - pcNow) : Math.min(stepsWait, Math.max(1, shown.finishedAtMs + DONE_MS - pcNow));
    return steps;
  }
  // the thin line along the foot of a steps key: how far its steps have come
  function paintSteps(key, steps) {
    const state = steps.view.state;
    key.classList.toggle('stp', state !== 'none');
    key.classList.toggle('stopped', state === 'stopped' && steps.view.lamp === true);
    key.classList.toggle('notready', state === 'notready');
    key.dataset.steps = state === 'none' ? '' : state;
    if (state === 'none') return;
    let prog = key.querySelector('.prog');
    if (!prog) {
      prog = h('span', { class: 'prog', 'aria-hidden': 'true' }, h('i'));
      key.querySelector('.cap')?.append(prog);
    }
    prog.style.setProperty('--p', `${Math.round(steps.view.progress * 100)}%`);
  }
  // what 0.6 s on the key does: ends the script that runs behind it
  function stopFor(id) {
    if (!macroOf.get(id)?.stoppable || !online() || !memory.going(id)) return null;
    return () => {
      hints.delete(id);
      store.stopMacro(id);
      paint();
    };
  }
  // a key that holds its keys puts them down at the touch; returns what lifting the finger does
  function keysFor(id) {
    if (!macroOf.get(id)?.holdsKeys || macroOf.get(id)?.notAllowed || !online()) return null;
    memory.pressed(id);      // an earlier failure is over
    memory.answered(id);
    const lift = holding.down(id);
    paint();
    return lift;
  }
  function pressId(id) {
    const macro = macroOf.get(id);
    if (macro?.notAllowed) return announce({ name: macro.label, say: 'Allow it on the PC first' });
    // a button of another program: its tap runs it, or opens its rows (infoTap)
    if (macro && (macro.acts || isAppKey(macro))) return infoTap(id);
    if (!macro || !online() || levelKind(macro)) return;
    // a steps button that runs, stopped or could not start: a tap opens its sheet (Stop, or Try again, Start over, Check again)
    const steps = stepsViews.get(id);
    if (steps && (steps.view.state === 'running' || steps.view.state === 'stopped' || steps.view.state === 'notready')) return openSteps(id);
    const plan = pressPlan({ isSwitch: macro.isSwitch, stoppable: macro.stoppable, going: memory.going(id), holds: memory.holds(id) });
    // a tap on a running script says how it is stopped; a running button does nothing, and one press is enough
    if (plan === 'hint') {
      hints.set(id, Date.now() + HINT_MS);
      paint();
      return;
    }
    if (plan === 'none') return;
    if (macro.confirm) return askFirst(id);
    runMacro(id, false);
  }

  // ---- the music bar: the same picture, position and volume as the Music page (deck/music-parts.js). The position
  // shows on a tablet only. A wide picture makes the tablet's cover wide; it is trimmed to fill it, so no box is named.
  const cover = createCover({ store, onShape: (ratio) => { cover.el.classList.toggle('wide', ratio != null && ratio > 1.3); return null; } });
  const ttl = h('b', { class: 'ttl' }), artist = h('span', { class: 'art soft' });
  // what the finger did shows at once: the PC answers later, and its news repaints the bar
  const dPrev = button({ icon: 'skip-back', square: true, title: 'Previous', tap: () => { player.previous(); paint(); } });
  const dPlay = button({ icon: 'play', square: true, color: 'cyan', title: 'Play', tap: () => { player.playPause(); paint(); } });
  const dNext = button({ icon: 'skip-forward', square: true, title: 'Next', tap: () => { player.next(); paint(); } });
  const vol = volumeRow({ player, away: () => !online() });
  const pos = positionSlider({ player, changed: () => paintPos() });
  pos.gone.classList.add('soft');
  pos.left.classList.add('soft');
  const dpos = h('div', { class: 'dpos' }, pos.gone, pos.el, pos.left);
  const row1 = h('div', { class: 'row1' }, cover.el, h('div', { class: 'info' }, ttl, artist), dPrev, dPlay, dNext);
  const dock = h('div', { class: 'dock', hidden: true }, row1, dpos, vol.el);
  // the bar is a drawer: its tab is the first thing in the bar, and the bar's rows are what is shut away when it is down
  const drawer = createDrawer({ dock, storage: browserStorage(), onChange: () => paint() });
  const barRows = [row1, dpos, vol.el];
  // no slider when there is no length; its room stays, so that nothing beside it moves. It runs on its own only while
  // it can be seen; a turn of the device shows or hides it, which the observer tells.
  function paintPos() {
    const v = player.view();
    dpos.classList.toggle('nolen', !v.duration);
    pos.update(v);
    const run = showing && v.playing && v.duration > 0 && online() && dpos.offsetWidth > 0;
    if (run && ticker === null) ticker = setInterval(paintPos, TICK_MS);
    else if (!run && ticker !== null) { clearInterval(ticker); ticker = null; }
  }
  new ResizeObserver(() => { if (showing) paintPos(); }).observe(dpos);
  function paintDock() {
    const v = player.view(), on = online();
    dock.hidden = !(showing && v.shown) || bar.hidden;
    el.classList.toggle('nodock', dock.hidden);
    dock.classList.toggle('offline', !on);
    drawer.playing({ playing: v.playing, online: on });
    // what is shut away cannot be reached; the pictures are asked for only while the bar is open
    for (const part of barRows) part.inert = !on || !drawer.isOpen();
    // the words, the picture and the buttons are the same paint as the Music tile's (deck/music-parts.js)
    paintNowPlaying(v, { ttl, artist, cover, showCover: drawer.isOpen(), prev: dPrev, play: dPlay, next: dNext });
    vol.update();
    paintPos();
  }

  // ---- the mic's level: the slot of a mic key, the timer that lights its lamps, and the watch that feeds it
  const visibleNow = () => globalThis.document?.visibilityState !== 'hidden';
  const inView = (key) => key.offsetParent !== null && !key.closest('.panel[inert]');
  // a mic button of the page in view that is on: the level is watched for it, and only then
  function micOnHere(now) {
    return (pageList[target]?.macros ?? []).some((m) => m.showsMicLevel && states.of(m.id, now)?.on === true);
  }
  function syncMicWatch() {
    const now = Date.now();
    const want = wantsMicLevel({ showing, visible: visibleNow(), online: online(), micOn: micOnHere(now) }) && !micRefused;
    if (want === micWatched) return;
    micWatched = want;
    if (want) {
      store.watch('micLevel');
      micTimer = setInterval(micTick, calm() ? 250 : 50);
    } else {
      clearInterval(micTimer);
      micTimer = null;
      store.unwatch('micLevel');
      micSound.step(null, now);
      micLast = { shown: 0, quiet: false };
      micQuiet = false;
    }
  }
  // one step of the level: the lamps of the mic keys in view move; a change of No sound paints the keys again
  function micTick() {
    const next = micSound.step(levelOf(store.getState()), Date.now());
    micLast = next ?? { shown: 0, quiet: false };
    if (micLast.quiet !== micQuiet) { micQuiet = micLast.quiet; paint(); return; }
    for (const mic of micSlots.values()) {
      if (mic.mode === 'on' && inView(mic.key)) mic.slot.paint(micLast.shown, mic.n);
    }
  }
  // a mic button: its slot shows the level while the mic is on and the PC says one, dark while it is muted, and is left
  // out for an older PC, away or a state not known; a quiet mic says No sound
  function micPaint(m, key, view, on, online, level) {
    const mode = micSlotOf({ shows: true, online, on, level });
    let mic = micSlots.get(m.id);
    if (!mic) {
      mic = { slot: createMicSlot(key.querySelector('.cap')), key, mode, n: 5 };   // the count is set when the tile is measured (fitSlot)
      micSlots.set(m.id, mic);
    }
    mic.key = key;
    mic.mode = mode;
    mic.slot.show(mode !== 'none');
    mic.slot.paint(mode === 'on' ? micLast.shown : 0, mic.n);
    return mode === 'on' && micQuiet ? quietView(view) : view;
  }
  // a mic key's slot: its lamps (five on a tile of 84 px and more, three under it, ten on a wide key), and on a 1 by 1 tile
  // whether it has room: it is left out where it would reach the lower edge of the face or the words of the name or state
  // (deck/mic-level-model.js). Measured when the tile's size, its name or state, or the slot's mode changes, not at every paint.
  function fitSlot(m, key) {
    const mic = micSlots.get(m.id);
    const tile = key.offsetWidth;
    if (!mic || !tile) return;
    const sig = [tile, key.dataset.fit, key.dataset.state, mic.mode, key.dataset.size].join('\n');
    if (key.dataset.slotFit === sig) return;
    key.dataset.slotFit = sig;
    const n = lampCountOf(sizeOf(m).wide, tile);
    if (n !== mic.n) {
      mic.n = n;
      mic.slot.paint(mic.mode === 'on' ? micLast.shown : 0, n);
    }
    key.classList.remove('noslot');
    if (mic.slot.el.hidden || key.dataset.size !== '1x1') return;
    const box = mic.slot.el.getBoundingClientRect(), face = key.querySelector('.cap')?.getBoundingClientRect();
    if (!box.height || !face) return;
    const words = [key.querySelector('.nm'), key.querySelector('.st')].filter(Boolean).flatMap(textRects);
    key.classList.toggle('noslot', !slotRoomOf({ slot: box, face, words }));
  }

  // ---- paint: the one place that changes the screen
  function announce(key) {
    const say = root.querySelector('.say');
    if (say && key.say) setText(say, `${key.name}, ${key.say}`);
  }
  function paint() {
    const ringNow = ringingNow(store.getState());   // learned even when the Deck is not shown: the 30 seconds start with the list
    if (!showing) return;
    const now = Date.now(), on = online(), s = store.getState();
    stepsWait = null;
    // the runs of several-steps buttons that the PC shows running are news this device saw
    for (const run of s.macros?.runs ?? []) if (run.steps?.length && run.state === 'MACRO_RUN_STATE_RUNNING') stepsSeen.add(run.runId);
    if (on !== lastOnline) {
      lastOnline = on;
      if (!on) { shutAsk(); shutAll(); closeSteps(); closeConn(); closeApp(); }
      if (on && !first) wave();
    }
    pager.classList.toggle('offline', !on || first);

    const shown = pagesOf(catalog);
    const pages = shown.length ? shown : [{ name: 'Buttons', macros: [] }];
    macroOf.clear();
    for (const page of shown) for (const m of page.macros) macroOf.set(m.id, m);
    syncPages(pages, catalog !== null);
    follows(s);
    for (const id of holding.ids()) if (!macroOf.get(id)?.holdsKeys) { holding.up(id); keyEls.get(id)?.letGo?.(); }
    for (const id of [...keyEls.keys()]) if (!macroOf.has(id)) { keyEls.delete(id); wasState.delete(id); hints.delete(id); stepsViews.delete(id); stepsSaid.delete(id); }
    for (const id of [...connViews.keys()]) if (!macroOf.has(id)) connViews.delete(id);
    for (const id of [...infoViews.keys()]) if (!macroOf.has(id)) infoViews.delete(id);
    for (const [id, { lv }] of [...levelEls]) if (!macroOf.has(id)) { lv.stop(); levelEls.delete(id); }
    for (const [id, { tile }] of [...tileEls]) if (!macroOf.has(id)) { tile.halt?.(); tile.dispose?.(); tileEls.delete(id); }
    for (const id of [...micSlots.keys()]) if (!macroOf.has(id)) { micSlots.delete(id); micSaid.delete(id); }
    let limitsTick = null;   // ms until the PC's clock shows a new minute, when a limits tile shows a time
    const stateOf = new Map((s.macros?.states ?? []).map((st) => [st.macroId, st]));
    for (const page of shown) for (const m of page.macros) {
      // a button not allowed yet is drawn as a plain key: its own kind is let go and not built (deck/barred-model.js)
      if (isBarred(m)) {
        const lvl = levelEls.get(m.id), t = tileEls.get(m.id);
        if (lvl) { lvl.lv.stop(); levelEls.delete(m.id); }
        if (t) { t.tile.halt?.(); t.tile.dispose?.(); tileEls.delete(m.id); }
      } else if (drawnAs(m) === 'level') {
        // a level of a program that is closed (dimmed by the PC) lies flat, as a key does
        const dimmed = stateOf.get(m.id)?.info?.dimmed === true;
        const lv = levelFor(m);
        // a dimmed one that says why (OBS closed) is still online for its word
        lv.update(m, stateOf.get(m.id), { online: on && (!dimmed || saidOf(stateOf.get(m.id)) !== ''), art: wantsArt(m) ? artOf(m) : null });
        lv.el.classList.toggle('dimmed', dimmed);
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'music') { tileFor(m).paint(page.name === pageList[target]?.name); continue; }
      if (drawnAs(m) === 'tile' && tileSlotOf(m) === 'conn') {
        connViews.set(m.id, tileFor(m).paint({ name: m.label, picture: connectionPicture(m), info: stateOf.get(m.id)?.info, pcNow: now + s.pcClockOffsetMs, online: on, wide: sizeOf(m).wide > 1 }));
        continue;
      }
      // a button of another program: a key, lit, running, waiting or dimmed as the PC says; a list of rows has an arrow
      if (!isBarred(m) && isAppKey(m)) {
        const info = stateOf.get(m.id)?.info;
        const rowsOf = (info?.rows?.length ?? 0) > 0;
        infoViews.set(m.id, { info, label: m.label, acts: m.acts === true, rows: rowsOf });
        const key = keyFor(m.id);
        key.classList.add('app');
        key.classList.toggle('opens', rowsOf);
        if (rowsOf && !key.querySelector('.go')) key.querySelector('.cap').append(h('span', { class: 'go', 'aria-hidden': 'true', icon: 'caret-down' }));
        if (!rowsOf) key.querySelector('.go')?.remove();
        const note = appNotes.get(m.id);
        const said = note && note.until > now ? note.text : null;
        key.update({ icon: pictureFor(m), color: nearestColour(m.color), ...appKeyView({ macro: m, info, online: on, pcNow: now + s.pcClockOffsetMs, icon: pictureFor(m) }), ...(said ? { word: said, say: said } : {}) });
        fitName(key);
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'info') {
        const info = stateOf.get(m.id)?.info;
        infoViews.set(m.id, { info, label: m.label, acts: m.acts === true, rows: false });
        tileFor(m).paint({ name: m.label, picture: infoPictureOf(m.infoOf), info, pcNow: now + s.pcClockOffsetMs, online: on, acts: m.acts === true, art: artOf(m) });
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'voice') {
        // a device the PC sends no Voice to: the button's own words say why ("Off on this device"), when it says so
        const info = stateOf.get(m.id)?.info;
        const note = (info?.dimmed === true || info?.kind === 'INFO_KIND_OLD') ? (info.line ?? '') : '';
        tileFor(m).paint({ voice: s.voice ?? null, pcNow: now + s.pcClockOffsetMs, online: on, note });
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'talk') {
        const mic = stateOf.get(m.id);
        tileFor(m).paint({ on: mic?.state === 'SWITCH_STATE_ON', closedByLink: mic?.closedByLink === true, mutes: m.heldMutes === true });
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'timer') {
        const entry = (s.timers?.timers ?? []).find((t) => t.macroId === m.id);
        tileFor(m).paint({ macroId: m.id, entry, receivedAt: s.timersAt ?? 0, nowAt: performance.now(), online: on, canRun: canRun(), seen: page.name === pageList[target]?.name });
        continue;
      }
      if (drawnAs(m) === 'tile' && tileKindOf(m) === 'limits') {
        const pcNow = now + s.pcClockOffsetMs;
        tileFor(m).paint({ provider: m.limitsOf, usage: kept.usage, pcNow, allowed: enabledPages(s.layout).includes('usage'), label: m.label });
        limitsTick = untilNextMinute(pcNow);
        continue;
      }
      const key = keyFor(m.id), look = { ...memory.look(m.id, now), failedAtMs: memory.failedAt(m.id) };
      let view = viewOf(m, look, on, states.of(m.id, now), now + s.pcClockOffsetMs);
      if (on && (hints.get(m.id) ?? 0) > now && memory.going(m.id)) view = { ...view, word: HINT, time: '', say: HINT };
      else hints.delete(m.id);
      const steps = stepsOf(m, s, now + s.pcClockOffsetMs);
      if (steps.view.state !== 'none') view = { ...view, state: 'ready', icon: pictureFor(m), word: steps.view.word, time: '', say: steps.view.word, lamp: false };
      // a button of a deck added from a file that is not allowed yet: dimmed, and the PC refuses it (docs/features/decks-follow-and-file.md)
      if (m.notAllowed) view = { ...view, away: true, state: 'ready', word: 'Not allowed yet', time: '', lamp: false, say: 'Not allowed yet' };
      if (m.showsMicLevel) view = micPaint(m, key, view, states.of(m.id, now)?.on ?? null, on, levelOf(s));
      else micSlots.get(m.id)?.slot.show(false);
      key.update({ ...view, art: keyArtOf(artOf, m, view, pictureFor(m), steps.view.state) });
      fitName(key);
      if (m.showsMicLevel) fitSlot(m, key);
      paintSteps(key, steps);
      // the words of a steps button reach the line once (deck/steps-model.js stepsSayOf); a press accepted says "Sent" first
      if (steps.view.state !== 'none' || stepsAccepted.has(m.id)) {
        const said = stepsSayOf(stepsSaid.get(m.id) ?? null, steps.view, stepsAccepted.delete(m.id));
        stepsSaid.set(m.id, said.next);
        if (said.say) announce({ name: m.label, say: said.say });
      } else stepsAccepted.delete(m.id);
      const was = wasState.get(m.id);
      if (was !== view.state) {
        wasState.set(m.id, view.state);
        if (view.state === 'sent' || view.state === 'done' || view.state === 'failed' || view.say === 'Stopped') announce(view);
        // a switch that changes under the eye is said too, not one that only appears
        else if (m.isSwitch && view.word && !view.quiet && (was === 'on' || was === 'off')) announce({ ...view, say: view.word });
      }
      // No sound is said once after the mic was turned on; sound coming back says nothing, and nothing is said again while it is on
      if (m.showsMicLevel) {
        if (view.state !== 'on') micSaid.delete(m.id);
        else if (view.quiet && !micSaid.has(m.id)) { micSaid.add(m.id); announce(view); }
      }
    }
    if (stepsSheet) {
      const cur = stepsViews.get(stepsSheet.id);
      if (!cur || cur.actions.length === 0) closeSteps();
      else stepsSheet.sheet.refresh();
    }
    connSheet?.sheet.refresh();   // the rows of a connection tile follow its reading; the sheet closes when the tile is gone
    appSheet?.sheet.refresh();    // the rows of a button of another program follow its state the same way
    paintStrip(s, ringNow);
    paintSide(s, ringNow);
    paintDock();
    syncMicWatch();
    syncVoiceWatch();
    schedule(now, limitsTick);
  }
  // one timer, for the next change the memory knows of; nothing ticks otherwise
  function schedule(now, limitsTick = null) {
    clearTimeout(timer);
    timer = null;
    // a chat's shown time changes by the minute: the page wakes for it, so "Just now" turns into "1 min" on its own
    const waits = [memory.next(now), states.next(now), chats?.nextChangeMs() ?? null, row.nextMs(), side.nextMs(), limitsTick, stepsWait, followWait, ...[...hints.values()].map((until) => Math.max(1, until - now))].filter((ms) => ms !== null);
    if (waits.length) timer = setTimeout(paint, Math.min(...waits));
  }
  function wave() {
    pager.classList.add('wave');
    clearTimeout(waveTimer);
    waveTimer = setTimeout(() => pager.classList.remove('wave'), WAVE_MS);
  }

  function onStore() {
    if (!showing) return;
    const s = store.getState();
    if (s.deviceId !== deviceSeen) {
      // another PC, or the same one after "Forget this PC": nothing of the old one stays on the keys
      deviceSeen = s.deviceId;
      micRefused = false;
      holding.lost();
      cancelPress();
      memory = createRunMemory();
      states = createStates();
      for (const { lv } of levelEls.values()) lv.reset();
      catalog = null;
      lastMacros = null;
      stepsSeen.clear();
      stepsStarted.clear();
      stepsRefused.clear();
      stepsViews.clear();
      closeSteps();
    }
    if (s.macros && s.macros !== lastMacros) {
      lastMacros = s.macros;
      retryPictures();
      catalog = s.macros;
      const now = Date.now();
      const known = new Set((s.macros.macros ?? []).map((m) => m.id));
      memory.update(s.macros.runs ?? [], now, now + s.pcClockOffsetMs, known);
      for (const f of memory.takeFailures()) failLine.show(f.macroId, f.fault);
      states.update(s.macros, now, now + s.pcClockOffsetMs);
      vibrate();
    }
    // out of reach, nothing it said counts until it says it again
    if (s.connection !== 'ready') {
      closeSteps();
      states.stale();
      // the PC closes a talk tile's mic itself when the connection ends: nothing is sent, the tile lets its finger go
      for (const { tile } of tileEls.values()) tile.lost?.();
      // the connection is gone: the PC lets held keys go by itself, and the buttons come up
      if (holding.ids().length > 0) { holding.lost(); cancelPress(); }
    }
    // the PC does not know the mic level (an older PC refuses the stream): no message, and no second try until it connects again
    if (s.watchErrors?.micLevel !== undefined) micRefused = true;
    if (s.connection === 'ready' && !micReady) micRefused = false;
    micReady = s.connection === 'ready';
    paint();
  }

  // out of sight (another app, the lock screen): nothing stays held behind it
  const onHidden = () => { if (document.visibilityState === 'hidden') letGo(); };
  const AWAY_EVENTS = ['pagehide', 'blur'];
  function listen(on) {
    const how = on ? 'addEventListener' : 'removeEventListener';
    globalThis.document?.[how]('visibilitychange', onHidden);
    globalThis.document?.[how]('freeze', letGo);
    for (const type of AWAY_EVENTS) globalThis[how]?.(type, letGo);
    globalThis[how]?.('resize', letLevelsGo);   // a turn of the device: a finger on a wheel lets go, nothing stays stuck
    globalThis[how]?.('resize', fitAll);        // a turn changes the size of a tile: its name is measured again
    globalThis[how]?.(SIDE_EVENT, paint);       // the right side changed (Settings or its own sheet): the keys take the room it leaves
    globalThis.document?.[how]('visibilitychange', syncMicWatch);   // the screen seen or not: the level is watched only while it is
  }

  setTimeout(() => { first = false; if (lastOnline) wave(); paint(); }, FIRST_FLAT_MS);

  function show() {
    if (showing) return;
    showing = true;
    lastMacros = null;
    el.hidden = false;
    drawer.show();
    say.reset();
    chats?.use('deck', true);
    unsubscribe = store.subscribe(onStore);
    clock = setInterval(() => paint(), CLOCK_MS);
    globalThis.requestAnimationFrame?.(fitAll);   // shown now: the names are measured once the page is laid out
    for (const stream of WATCHED) store.watch(stream);
    syncVoiceWatch();
    syncFrontWatch();
    listen(true);
    onStore();
  }
  function hide() {
    if (!showing) return;
    letGo();
    listen(false);
    drawer.hide();
    hints.clear();
    showing = false;
    unsubscribe?.();
    unsubscribe = null;
    for (const stream of WATCHED) store.unwatch(stream);
    syncFrontWatch();
    syncMicWatch();   // not shown any more: the level is let go
    if (voiceWatched) { voiceWatched = false; store.unwatch('voice'); }
    chats?.use('deck', false);
    for (const { lv } of levelEls.values()) lv.stop();
    for (const { tile } of tileEls.values()) tile.halt?.();
    memory.rest();
    states.stale();
    vol.halt();   // a roll that is still on ends here: the Music page shows the same number
    clearTimeout(timer);
    timer = null;
    clearInterval(clock);
    clock = null;
    clearInterval(ticker);
    ticker = null;
    el.hidden = true;
    dock.hidden = true;
    names2.hidden = true;   // the header's names belong to the Deck only
    shutAsk();
    shutAll();
    closeSteps();
  }

  // ---- a deck that follows the program in front of the PC (deck/follow.js): the rules say what, these carry it out
  // the program in front is watched only while the Deck is on show and Follow my PC is on
  function syncFrontWatch() {
    const want = showing && follow.on();
    if (want === frontWatched) return;
    frontWatched = want;
    if (want) store.watch('front');
    else { store.unwatch('front'); followState = followStart(); }
  }
  follow.subscribe(() => { syncFrontWatch(); paint(); });
  function follows(s) {
    const now = Date.now(), busy = fingers > 0 || holding.ids().length > 0 || root.querySelector('.sheet, .scrim') !== null;
    const r = followStep(followState, {
      on: follow.on() && showing, linked: online(), front: s.front ?? null, pages: pageList.map((p) => p.name),
      current: pageList[target]?.name ?? '', handAt, now, busy,
    });
    followState = r.state;
    followWait = followState.wait ? (busy ? 250 : Math.max(1, handAt + HAND_MS - now)) : null;
    const act = r.act, i = act ? pageList.findIndex((p) => p.name === act.deck) : -1;
    if (!act || i < 0) return;
    if (act.kind === 'glow') return glowTab(i);
    // after this paint: the slide may paint again when it ends, and a paint does not start inside another
    queueMicrotask(() => {
      if (!showing) return;
      openPage(i);
      if (act.quick || calm()) swipe.jump(i); else swipe.go(i);
      paintNames();
      if (act.line) followLine.show(act.line);
    });
  }
  // the tab of a deck glows once (a move it could not make, or the way back that waited)
  function glowTab(i) {
    for (const n of namesAll) {
      const b = n.row.querySelectorAll('button')[i];
      if (!b) continue;
      b.classList.remove('glow');
      void b.offsetWidth;
      b.classList.add('glow');
    }
  }

  // a change to what rings, from the shell's registry: the Deck paints again only while it is on show
  const repaint = () => { if (showing) paint(); };
  return { el, dock, names2, show, hide, interrupt: letGo, repaint };
}
