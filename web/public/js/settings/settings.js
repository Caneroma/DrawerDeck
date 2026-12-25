// The Settings sheet: Full screen, Home screen, pointer speed, the PC's name and Disconnect. It opens from the gear and from #/settings,
// and closes with x, a pull down, a tap beside it, Esc or the Back key. It does not need the PC, so Disconnect works
// while the PC is away. Tested in web/test/settings/settings.test.js (the speed rules) and home-screen.test.js (the rules of the row).
import { h, button, fader, toggle, sheet, setText } from '../look/core.js';
import { HOME_GUIDES, HOME_NOTES, watchHomeScreen } from './home-screen.js';
import { askSheet } from '../deck/ask.js';
import { touchpadPrefs } from '../pages/touchpad-prefs.js';
import { MIN_SENSITIVITY, MAX_SENSITIVITY } from '../pages/gestures-constants.js';
import { copy } from '../ui/copy.js';

const RANGE = MAX_SENSITIVITY - MIN_SENSITIVITY;
const clamp01 = (v) => Math.min(1, Math.max(0, v));
// the fader's 0..1 is the pointer speed from 0.5 to 2.5, in steps of a tenth
export const sensitivityAt = (v) => Math.round((MIN_SENSITIVITY + clamp01(v) * RANGE) * 10) / 10;
export const faderAt = (sensitivity) => clamp01((sensitivity - MIN_SENSITIVITY) / RANGE);

const row = (label, control) => h('div', { class: 'setrow' }, h('span', { class: 't16' }, label), control);

/** Makes the Settings sheet. `root` is where sheets open; `fullscreen` is { supported, active(), set(on), onChange(fn) } where
 *  onChange returns its unsubscribe; `homeScreen` is watchHomeScreen()'s controller, made at page start; `onClose()` runs however
 *  the sheet closes. Returns { open(), close() }: open() says whether it opened now. */
export function createSettings({ root, store, fullscreen, homeScreen = watchHomeScreen(), onClose = () => {} }) {
  let shutSheet = null;     // the sheet's close, while it is open
  let shutGuide = null;     // the home screen guide's close, while it is open
  let quiet = false;        // Settings closes for the guide without telling the shell, which would move the hash
  let unsubscribes = [];
  let shutQuestion = () => {};

  const pcName = () => store.getState().hostName?.trim() || copy.header.unnamedPc;

  function shut() {
    shutSheet?.();
  }

  // The guide takes the place of Settings: the browser's menu, where its steps point, is not there in full screen, so it is left first.
  function openGuide(way) {
    if (fullscreen.active()) fullscreen.set(false);
    quiet = true;
    shut();
    quiet = false;
    const title = 'Put DrawerDeck on your home screen';
    const steps = HOME_GUIDES[way].map(([words, picture], i) => {
      const sign = h('span', { class: 'sign', 'aria-hidden': 'true' });
      if (picture) sign.innerHTML = picture;   // our own picture, never text from the PC
      return h('li', {}, h('span', { class: 'n num' }, String(i + 1)), h('span', {}, words), picture ? sign : null);
    });
    shutGuide = sheet(root, title, h('div', { class: 'how' },
      h('h2', {}, title),
      h('p', { class: 'soft' }, 'Then you open it with one tap.'),
      h('ol', {}, steps),
      HOME_NOTES[way] ? h('p', { class: 'soft' }, HOME_NOTES[way]) : null,
      button({ label: 'Got it', color: 'blue', lit: true, tap: () => shutGuide?.() })), {
      onClose: () => {
        shutGuide = null;
        onClose();   // as Settings: from #/settings the hash goes back to the Deck
      },
    });
  }

  function addToHome() {
    if (homeScreen.add()) return;   // the browser's own question, no guide
    const way = homeScreen.way();
    if (way === 'apple' || way === 'android') openGuide(way);
  }

  function askDisconnect() {
    shut();   // the question takes the place of the sheet; Cancel brings the page back, as the Deck's questions do
    shutQuestion = askSheet({
      root,
      question: `Disconnect from ${pcName()}?`,
      note: 'To connect again you need the code on the PC.',
      action: 'Disconnect',
      onGo: () => store.forget(),
    });
  }

  function open() {
    if (shutSheet || shutGuide) return false;
    const name = h('span', { class: 'pc-name soft' });
    const speed = fader({
      label: 'Pointer speed',
      get: () => faderAt(touchpadPrefs.get().sensitivity),
      set: (v) => touchpadPrefs.set({ sensitivity: sensitivityAt(v) }),
      text: (v) => `${sensitivityAt(v).toFixed(1)}x`,
    });
    const rows = [];
    if (fullscreen.supported) {
      const full = toggle({ label: 'Full screen', get: () => fullscreen.active(), set: (on) => fullscreen.set(on) });
      rows.push(row('Full screen', full));
      unsubscribes.push(fullscreen.onChange(() => full.update()));
    }
    // no row where the page already runs from the home screen; it goes when the browser reports the install
    const homeRow = homeScreen.way() === 'none' ? null : row('Home screen', button({ label: 'Add', tap: addToHome }));
    if (homeRow) rows.push(homeRow);
    rows.push(row('Pointer speed', speed), row('PC', name));
    const paintName = () => setText(name, pcName());
    paintName();
    unsubscribes.push(store.subscribe(paintName), touchpadPrefs.subscribe(() => speed.update()));
    unsubscribes.push(homeScreen.subscribe(() => { if (homeScreen.way() === 'none') homeRow?.remove(); }));
    const body = h('div', { class: 'set' },
      h('div', { class: 'set-head' }, h('h2', {}, 'Settings'), button({ icon: 'x', square: true, title: 'Close', tap: shut })),
      rows,
      button({ label: 'Disconnect', color: 'coral', cls: 'disc', tap: askDisconnect }));
    shutSheet = sheet(root, 'Settings', body, {
      onClose: () => {
        shutSheet = null;
        for (const off of unsubscribes) off();
        unsubscribes = [];
        if (!quiet) onClose();
      },
    });
    return true;
  }

  return { open, close: () => { shut(); shutGuide?.(); } };
}
