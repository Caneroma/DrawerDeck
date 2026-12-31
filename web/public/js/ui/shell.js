// The app shell: the DrawerDeck frame (header, the Deck, the Music, Touchpad and PC pages, tabs), the connect page
// before a PC is paired, and the Settings sheet. Tabs go by hash: #/ Deck, #/music, #/touch, #/pc; an unknown hash
// goes to the Deck. Pages never touch the shell: they receive the store and the kept news.
import { el } from './dom.js';
import { routeHash } from './router.js';
import { pagesFromLayout } from './status.js';
import { createJoin } from '../join/join.js';
import { createAway } from '../join/away.js';
import { AWAY_MS, CONNECT_HASH, awayShown, bootWaits, joinRoute } from '../join/model.js';
import { bindFullscreenButton, fullscreenCapability } from './fullscreen.js';
import { press as oldPress } from './press.js';
import { iconElement } from './icons-dom.js';
import { copy } from './copy.js';
import { createDeck } from '../deck/deck.js';
import { createKept } from '../deck/kept.js';
import { createPlayer } from '../deck/player.js';
import { createMusic } from '../music/music.js';
import { createTouch } from '../touch/touch.js';
import { createPc } from '../pc/pc.js';
import { createSettings } from '../settings/settings.js';
import { createKeepAwake } from '../settings/keep-awake.js';
import { h, drawIcon, press, button, buzz } from '../look/core.js';
import { createChats } from '../deck/chats-watch.js';
import { createAlertFeed } from '../core/alerts.js';
import { createAskFeed } from '../core/asks.js';
import { pendingAsks } from '../deck/answer-model.js';
import { TABS, tabFromHash, hashFor, tabShown } from './frame.js';
import { createClock } from './clock.js';
import { createCalm, createCalmChoice } from './calm.js';
import { createFresh, quietNow, watchHands } from '../core/fresh.js';
import { createTall } from './tall.js';
import { createRinging, learnRinging } from '../deck/timer-model.js';
import { createRingHead } from './ring-head.js';
import { ringHeadOnPage, ringHeadList, ringHeadView, stopRinging, createTimerWatch, switchPage, settingsFocusTarget } from './ring-head-model.js';
import { onAirLine } from './on-air-model.js';
import { openOnAirSheet } from './on-air-sheet.js';
import { createSignChoice } from './on-air-sign.js';
import { followLine } from '../deck/follow-line.js';

export function mountShell({ root, store, homeScreen, win = globalThis.window, doc = globalThis.document }) {
  root.classList.add('new');
  const fsNode = el('button', { className: 'icon-btn fs-btn', attrs: { type: 'button', id: 'fullscreen-toggle', hidden: true } },
    iconElement('enter_full'), iconElement('exit_full'));
  oldPress(fsNode);
  const fullscreen = bindFullscreenButton(fsNode, doc);
  const fsSupported = fullscreenCapability(doc).supported;
  // the page for connecting: one column, shown instead of the screen when no PC is known, or on Connect again
  const joinHost = h('div', { class: 'join-host', hidden: true });
  const join = createJoin({ store });
  joinHost.append(join.el);
  const away = createAway({ onAgain: () => { win.location.hash = CONNECT_HASH; }, onConnect: () => store.connect() });

  // the last news the PC sent, given to the Deck and the Music page, so that going between them never flashes empty
  const kept = createKept(store);
  // one player for the Deck and the Music page: a volume moved on one is what the other shows, also before the PC confirms it
  const player = createPlayer({ store, media: () => kept.media ?? null, mediaAt: () => kept.mediaAt, mediaEnd: () => kept.mediaEnd });
  // the AI chats: watched only while the Deck or the PC page is on screen, and a change to asking or done vibrates then
  const chats = createChats({ store, kept, vibrate: buzz });
  // the PC's alerts: watched while the page is seen, on every page (core/alerts.js)
  createAlertFeed({ store }).start();
  // the AI chats' asks, which a device answers: watched while the page is seen and not under the calm clock (core/asks.js)
  const asks = createAskFeed({ store });
  asks.start();
  // the PC page is where every chat stands in full; it is the way on from the strip, when the PC tab is shown
  const goPc = () => { if (tabShown('pc', lastAllowed)) win.location.hash = hashFor('pc'); };
  // the timers that ring on this device: one registry for the Deck and the key in the header (deck/timer-model.js)
  const ringing = createRinging({ changed: () => { deck.repaint(); paintHead(); } });
  const deck = createDeck({ root, store, kept, player, chats, onPc: goPc, ringing });
  const music = createMusic({ store, player });
  const touch = createTouch({ store });
  const pc = createPc({ root, store, kept, chats });
  const hostName = h('h1', { class: 'top-name' });
  const linkDot = h('i', { class: 'dot' }), linkText = h('span', { class: 'lw', 'aria-live': 'polite' });   // the line is read once when its words change
  const linkCaret = h('span', { class: 'caret', hidden: true });   // the arrow after "Cannot see", which opens the sheet
  drawIcon(linkCaret, 'caret-down');
  // opened after this tap is over, so the tap's own clicks do not land on the sheet that opens under them
  const gear = button({ icon: 'gear-six', square: true, title: 'Settings', tap: () => setTimeout(openSettings, 0), cls: 'gear-top' });
  // the device's time, left of Settings (at the right end where the Settings button is not in the header); it is kept only while the page is on show
  const timeNode = h('time', { class: 'now', role: 'none' });
  const clock = createClock({ node: timeNode, doc });
  // the tablet's Settings sits at the foot of the rail, and the header shows the page names (the Deck's second row)
  const gearRail = button({ icon: 'gear-six', square: true, title: 'Settings', tap: () => setTimeout(openSettings, 0), cls: 'gear-rail' });
  // the ringing timer's key, between the PC's name and the clock, on the Music, Touchpad and PC pages (ui/ring-head.js)
  const headKey = createRingHead({
    onTap: (ids) => stopRinging(ids, { ringing, store }),
    onGone: () => settingsFocusTarget({ gearShown: gear.getClientRects().length > 0, gear, rail: gearRail }).focus(),
    announce: (text) => { say.textContent = text; },
  });
  // the line under the PC's name: the connection's words, or what is on air (paintLink); a tap on it opens the On air sheet
  const link = h('p', { class: 'link soft' }, linkDot, linkText, linkCaret);
  const top = h('header', { class: 'top' }, h('div', { class: 'who' }, hostName, link), headKey.el, deck.names2, timeNode, gear);
  let shutOnAir = null;
  const openOnAir = () => { if (!shutOnAir) shutOnAir = openOnAirSheet({ root, store, onClosed: () => { shutOnAir = null; } }); };
  press(link, { tap: () => { if (link.classList.contains('air')) openOnAir(); } });
  link.addEventListener('keydown', (e) => {
    if ((e.key === 'Enter' || e.key === ' ') && link.classList.contains('air')) { e.preventDefault(); openOnAir(); }
  });

  let activeTab = 'deck';
  const tabEls = TABS.map((tab) => {
    const iEl = h('span', { class: 'ic' });
    const elTab = press(h('button', { type: 'button', class: 'tab', 'data-id': tab.id }, iEl, h('span', {}, tab.label)), { tap: () => { win.location.hash = tab.hash; } });
    return { tab, iEl, el: elTab };
  });
  // a chat that asks, marked on the PC tab where the strip is not on show (a phone on its side has no strip)
  const pcNeeds = h('span', { class: 'nlamp', hidden: true }, h('i', { class: 'lamp' }));
  tabEls[3].el.append(pcNeeds);
  const nav = h('nav', { class: 'tabs' }, tabEls.map((t) => t.el), gearRail);
  const say = h('p', { class: 'say', role: 'status' });
  const screen = h('div', { class: 'screen' }, top, away.el, h('main', { class: 'view' }, deck.el, music.el, touch.el, pc.el), deck.dock, nav, say);
  // the loading screen of index.html stays where it is, over everything, so that its animation goes on (paintBoot)
  let boot = root.querySelector('.ld'), started = false;
  screen.inert = Boolean(boot);
  // the full screen button is not shown in the frame: the Settings sheet clicks it, which needs no place on the page
  root.append(screen, joinHost);

  // The Settings sheet reads and changes full screen through this; it follows the real state, also after Esc or Back.
  const fullscreenControl = {
    supported: fsSupported,
    active: () => Boolean(doc.fullscreenElement || doc.webkitFullscreenElement),
    set: (on) => { if (on !== fullscreenControl.active()) fsNode.click(); },
    onChange: (fn) => {
      doc.addEventListener('fullscreenchange', fn);
      doc.addEventListener('webkitfullscreenchange', fn);
      return () => {
        doc.removeEventListener('fullscreenchange', fn);
        doc.removeEventListener('webkitfullscreenchange', fn);
      };
    },
  };
  // the screen stays on while the PC is connected; the switch is in Settings (the first row)
  const keepAwake = createKeepAwake({ doc, nav: win.navigator });
  // the calm clock: after five minutes without a touch the page is covered by a dim clock. While it covers, the pages behind
  // take their streams off; the song and the chats stay watched by the clock itself. Waking shows the tab again.
  const calmChoice = createCalmChoice();
  // the Settings switch "Large On air sign": the calm clock shows On air in place of the time (ui/on-air-sign.js)
  const signChoice = createSignChoice();
  let calmCovered = false;   // the calm clock covers the page now (the header key is not shown then)
  // the page's watch on the timers, counted: the Deck watches its own (deck/deck.js), the calm clock its own
  const timerWatch = createTimerWatch(store);
  const calm = createCalm({
    root,
    store,
    chats,
    player,
    choice: calmChoice,
    sign: signChoice,
    onCover: () => { calmCovered = true; deck.hide(); music.hide(); touch.hide(); pc.hide(); asks.setCovered(true); syncTimerWatch(); paintHead(); },
    onWake: () => { calmCovered = false; asks.setCovered(false); if (!onJoin) showTab(activeTab); syncTimerWatch(); paintHead(); },
  });
  const settings = createSettings({
    root,
    store,
    fullscreen: fullscreenControl,
    homeScreen,
    keepAwake,
    calm: calmChoice,
    sign: signChoice,
    onClose: () => { if (win.location.hash === '#/settings') win.location.hash = routeHash(''); },
  });

  let onJoin = false;
  let lastRouteKey = null;
  let pairingSeen = false;

  function enterJoin() {
    if (onJoin) return;
    onJoin = true;
    clock.stop();
    calm.stop();   // the connect page is never covered
    deck.hide();
    music.hide();
    touch.hide();
    pc.hide();
    joinHost.hidden = false;
    screen.hidden = true;
    syncTimerWatch();
    paintHead();
  }

  function leaveJoin() {
    if (!onJoin) return;
    onJoin = false;
    join.leave();   // the camera of "Scan code" does not run behind another page
    joinHost.hidden = true;
    screen.hidden = false;
    store.dropConnectWord();   // what the page said is old news when it is opened again
    syncTimerWatch();
    paintHead();
  }

  // the header key and the timers' watch: on the three pages, while the PC is connected and this device is paired (ui/ring-head-model.js)
  function onRingPage() {
    const state = store.getState();
    return ringHeadOnPage({ tab: activeTab, covered: calmCovered, joining: onJoin, online: state.connection === 'ready', paired: Boolean(state.deviceId) });
  }
  function syncTimerWatch() { timerWatch.sync(onRingPage()); syncOnAir(); }
  // On air is watched on every page while the app is on screen and the device may read the PC's system (SYSTEM_READ); the calm
  // clock watches it itself while it covers the page (ui/calm.js)
  let onAirWatched = false;
  function syncOnAir() {
    const state = store.getState();
    const want = !onJoin && !calmCovered && Boolean(state.deviceId) && (state.scopes ?? []).includes('SCOPE_SYSTEM_READ') && doc.visibilityState !== 'hidden';
    if (want === onAirWatched) return;
    onAirWatched = want;
    if (want) store.watch('onAir');
    else store.unwatch('onAir');
  }
  doc.addEventListener('visibilitychange', syncOnAir);
  // what rings: the registry learns the moment each timer went up (here too, so the 30 seconds do not wait for the Deck)
  function learnTimers(state) {
    learnRinging(ringing, state.timers ? state.timers.timers : null, { receivedAt: state.timersAt ?? 0, nowAt: performance.now() });
  }
  function paintHead() {
    const state = store.getState(), nowAt = performance.now();
    const list = ringHeadList(state.timers?.timers, ringing, { receivedAt: state.timersAt ?? 0, nowAt });
    headKey.paint(ringHeadView({
      list, online: state.connection === 'ready', canRun: (state.scopes ?? []).includes('SCOPE_MACROS_RUN'), onPage: onRingPage(),
    }), { nowAt });
    // where the key stands: in the place of the PC's name when it does not fit, and on the Touchpad of a phone on its side
    headKey.place({ top, touchSide: activeTab === 'touch' && Boolean(win.matchMedia?.('(min-width: 481px) and (max-height: 480px)').matches) });
  }
  win.addEventListener('resize', paintHead);

  // A known PC that answers while the join page is open shows the Deck by itself. Only the page's own hash is changed.
  function settleHash(state) {
    if (Boolean(state.deviceId) && state.connection === 'ready' && !state.pairing && win.location.hash === CONNECT_HASH) {
      win.history.replaceState(null, '', hashFor('deck'));
    }
  }

  // The box that says the PC does not answer: after AWAY_MS without a connection to a known PC, not on the join page.
  let lostAt = null, awayTimer = null, awayOn = false;
  function paintAway(state) {
    const hasPc = Boolean(state.deviceId), ready = state.connection === 'ready', now = Date.now();
    // Disconnect on the PC shows the box at once: nothing will connect until "Connect again"
    const disconnected = state.connectWord === 'disconnected';
    if (!hasPc || ready) lostAt = null;
    else if (lostAt === null) lostAt = now;
    const due = disconnected || awayShown({ hasPc, ready, lostAt, now });
    const on = due && !onJoin;
    away.setDisconnected(disconnected);
    if (on !== awayOn) {
      awayOn = on;
      away.el.hidden = !on;
      root.classList.toggle('is-away', on);
    }
    clearTimeout(awayTimer);
    awayTimer = null;
    if (lostAt !== null && !due) awayTimer = setTimeout(() => paintAway(store.getState()), lostAt + AWAY_MS - now + 5);
    paintBoot(state, due);
  }

  // Takes the loading screen away, once, when there is nothing to wait for any more. Not before the store has started.
  function paintBoot(state, due) {
    if (!boot || !started) return;
    if (bootWaits({ hasPc: Boolean(state.deviceId), onJoin, connection: state.connection, due })) return;
    boot.remove();
    boot = null;
    screen.inert = false;
  }

  function openSettings() {
    if (settings.open()) {   // the sheet covers the Touchpad page and the Deck
      touch.interrupt();
      deck.interrupt();
    }
  }

  function closeSettings() {
    settings.close();
  }

  // Shows a tab: each tab is one of the new pages; the pages the PC does not allow are not shown.
  function showTab(tab) {
    activeTab = tab;
    // the new page's watch on the timers begins before the old page lets its own go (ui/ring-head-model.js switchPage)
    switchPage({
      watch: timerWatch,
      wantNext: onRingPage(),
      hide: () => {
        if (tab !== 'music') music.hide();
        if (tab !== 'touch') touch.hide();
        if (tab !== 'pc') pc.hide();
        if (tab !== 'deck') deck.hide();
      },
      show: () => {
        if (tab === 'deck') {
          deck.show();
        } else if (tab === 'music') {
          music.show();
        } else if (tab === 'touch') {
          touch.show({ touchpad: lastAllowed.includes('touchpad'), keyboard: lastAllowed.includes('keyboard') });
        } else if (tab === 'pc') {
          pc.show({ system: lastAllowed.includes('system'), usage: lastAllowed.includes('usage') });
        }
      },
    });
    paintTabs();
    paintHead();
  }

  let lastAllowed = [];
  function paintTabs() {
    const sideways = Boolean(win.matchMedia?.('(min-width: 481px) and (max-height: 480px)').matches);
    const asking = chats.views().some((v) => v.state === 'needs' && !v.away) || pendingAsks(store.getState().chatAsks).length > 0;
    pcNeeds.hidden = !(asking && activeTab !== 'pc' && (activeTab !== 'deck' || sideways));
    if (pcNeeds.hidden) tabEls[3].el.removeAttribute('aria-label');
    else tabEls[3].el.setAttribute('aria-label', 'PC, an AI chat is waiting for your answer');
    for (const { tab, iEl, el: elTab } of tabEls) {
      const on = tab.id === activeTab;
      elTab.hidden = !tabShown(tab.id, lastAllowed);
      elTab.classList.toggle('on', on);
      if (on) elTab.setAttribute('aria-current', 'page'); else elTab.removeAttribute('aria-current');
      drawIcon(iEl, on ? tab.icon : tab.icon + ':o');
    }
  }

  function route() {
    const state = store.getState();
    settleHash(state);
    const hash = win.location.hash;
    if (joinRoute({ hasPc: Boolean(state.deviceId), hash, pairing: state.pairing })) {
      closeSettings();
      enterJoin();
      join.paint(state);
      paintAway(state);
      return;
    }
    leaveJoin();
    clock.start();
    calm.start();
    lastAllowed = pagesFromLayout(state.layout);
    if (hash.startsWith('#pair=')) return;
    if (hash === '#/settings') {
      openSettings();
    } else {
      closeSettings();
    }
    const tab = hash === '#/settings' ? activeTab : tabFromHash(hash);
    const usable = tabShown(tab, lastAllowed) ? tab : 'deck';
    showTab(usable);
    const wanted = hashFor(usable);
    if (hash !== '#/settings' && hash !== wanted) win.history.replaceState(null, '', wanted);
    paintAway(state);
  }

  function renderChrome(state) {
    const paired = Boolean(state.deviceId);
    root.classList.toggle('is-pairing', !paired);
    const online = state.connection === 'ready';
    setTextIfChanged(hostName, (state.hostName ?? '').trim() || copy.header.unnamedPc);
    // the PC ended this device's connection: nothing looks for it until "Connect again", so the line does not say it does
    const word = online ? copy.header.connected : state.connectWord === 'disconnected' ? copy.header.disconnected : copy.header.looking;
    paintLink(state, word);
    return { paired, ids: paired ? pagesFromLayout(state.layout) : [] };
  }
  // the connection's words, or what is on air while the PC is there (ui/on-air-model.js); a tap opens the On air sheet
  // "Follows OBS Studio" for 3 s in place of the rest (deck/follow-line.js); the On air line comes back after it
  function paintLink(state, word) {
    const online = state.connection === 'ready';
    const follow = online ? followLine.current() : null;
    const air = follow ? null : onAirLine(state.onAir, { online });
    setTextIfChanged(linkText, follow ?? (air ? air.words : word));
    linkDot.classList.toggle('off', !online);
    linkDot.classList.toggle('air', air?.lamp === 'on');
    linkDot.classList.toggle('hollow', air?.lamp === 'muted');
    linkDot.classList.toggle('unseen', air?.lamp === 'unknown');
    link.classList.toggle('unseen', air?.lamp === 'unknown');
    linkCaret.hidden = air?.lamp !== 'unknown';
    link.classList.toggle('air', Boolean(air));
    if (air) { link.setAttribute('role', 'button'); link.setAttribute('tabindex', '0'); }
    else { link.removeAttribute('role'); link.removeAttribute('tabindex'); }
  }
  function setTextIfChanged(node, text) {
    if (node.textContent !== text) node.textContent = text;
  }

  function onStoreChange() {
    const state = store.getState();
    learnTimers(state);
    syncTimerWatch();
    paintHead();
    keepAwake.connected(state.connection === 'ready' && Boolean(state.deviceId));
    const chrome = renderChrome(state);
    // a link being connected is in the history, so that Back can end it (see onPop)
    // pushed only when the address is not that page yet, so that one Back press leaves a page with a code pasted there
    if (state.pairing && !pairingSeen && win.location.hash !== CONNECT_HASH) win.history.pushState(null, '', CONNECT_HASH);
    pairingSeen = state.pairing;
    // a link that cannot be read, opened by a device with a known PC: it stays on the join page like any other result
    if (state.connectWord === 'bad-link' && chrome.paired && win.location.hash !== CONNECT_HASH) win.history.pushState(null, '', CONNECT_HASH);
    settleHash(state);
    const hash = win.location.hash;
    const joinNow = joinRoute({ hasPc: chrome.paired, hash, pairing: state.pairing });
    const key = `${chrome.paired}|${chrome.ids.join(',')}|${joinNow}`;
    if (key !== lastRouteKey) {
      lastRouteKey = key;
      route();
    } else if (joinNow) {
      join.paint(state);
      paintAway(state);
    } else {
      paintTabs();
      paintAway(state);
    }
  }

  // Back while a link is being connected ends the connection and keeps the join page, as Cancel does.
  function onPop() {
    if (join.back()) return;   // the device's Back ends "Scan code" first
    if (!store.getState().pairing) return;
    store.cancelPairing();
    win.history.replaceState(null, '', CONNECT_HASH);
    route();
  }

  win.addEventListener('hashchange', route);
  win.addEventListener('popstate', onPop);
  store.subscribe(onStoreChange);
  followLine.subscribe(() => renderChrome(store.getState()));
  // a page of an older build than the PC's loads again at a quiet moment (core/fresh.js); read when it opens and each
  // time the connection comes back. A failed read changes nothing.
  const hands = watchHands(win, doc);
  const fresh = createFresh({
    read: () => fetch('version.json', { cache: 'no-store' }).then((r) => { if (!r.ok) throw new Error('version'); return r.json(); }),
    reload: () => win.location.reload(),
    quiet: () => quietNow({ doc, store, hands }),
  });
  let wasReady = false;
  store.subscribe(() => {
    const ready = store.getState().connection === 'ready';
    if (ready && !wasReady) fresh.connected();
    wasReady = ready;
  });
  fresh.start();
  // an iPhone from the Home Screen whose page is one status bar too short asks for the whole screen (ui/tall.js), once
  createTall({ win, doc }).start();
  onStoreChange();
  fullscreen.refresh();
  return {
    /** Called once the store has started: what it knows now says whether there is a PC to wait for. */
    started() {
      started = true;
      onStoreChange();   // the store tells its listeners a moment later: without this the connect page still counts as shown
    },
    destroy() {
      win.removeEventListener?.('hashchange', route);
      win.removeEventListener?.('popstate', onPop);
      clearTimeout(awayTimer);
      clock.destroy();
      calm.destroy();
      win.removeEventListener?.('resize', paintHead);
      timerWatch.sync(false);
      headKey.paint(null);
      chats.destroy();
      asks.stop();
      doc.removeEventListener('visibilitychange', syncOnAir);
      if (onAirWatched) store.unwatch('onAir');
      onAirWatched = false;
      deck.hide();
      music.hide();
      touch.hide();
      pc.hide();
      leaveJoin();
      closeSettings();
    },
  };
}
