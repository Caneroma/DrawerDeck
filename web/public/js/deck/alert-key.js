// One alert as a row (the "key" of an alert): its picture in the colour of where it comes from, its words, and the time
// beside them, or "+N" for the others at the front of the row. A waiting alert is amber and lit; the others are sunk and
// grey. A tap is passed on as it is; deck/alerts-sheet.js says what a tap does. Words come from deck/alert-words.js.
import { h, drawIcon, drawLogo, press, button } from '../look/core.js';
import { alertWords, alertWordsShort, alertTime, alertLook, isDiscordAlert } from './alert-words.js';

/** How often a key counts its words and time again while it is on the screen: a meeting's minutes go down without a new list. */
export const REFRESH_MS = 15_000;

/** One alert: its picture in the colour of where it comes from (alertLook: a chat's program, coral for a failure), its words in
 *  the light text, and the time beside them in the soft colour. `time: false` leaves the time out (the row's wide key). A
 *  waiting alert is amber and lit. `short` takes the shorter words (alertWordsShort). `onTap(alert)` runs on a tap. The words
 *  and the time are counted again every REFRESH_MS while the key is on the screen, on the PC's clock as the page knows it
 *  (`pcNow` is the clock the key starts from). `onShow(alert)` gives a Discord alert its key at the right, which opens Discord
 *  on the PC; the row is then a pair of keys. */
export function alertKey(alert, { pcNow = Date.now(), time = true, short = false, onTap = () => {}, onShow = null } = {}) {
  const offset = pcNow - Date.now();
  const look = alertLook(alert);
  const pic = h('span', { class: 'ic', 'aria-hidden': 'true' });
  drawLogo(pic, look.logo ?? null, look.icon, 'plate');
  const word = h('span', { class: 'x' });
  const when = h('span', { class: 'q' });
  const el = h('button', { type: 'button', class: 'al' + (alert.needsYou ? ' hot' : '') }, pic, word);
  el.style.setProperty('--b', look.colour);
  press(el, { tap: () => onTap(alert) });
  function paint(now) {
    word.textContent = short ? alertWordsShort(alert, now) : alertWords(alert, now);
    const text = time ? alertTime(alert.sinceMs, now) : '';
    if (text) {
      when.textContent = text;
      if (!when.parentNode) el.append(when);
    } else if (when.parentNode) {
      when.remove();
    }
    el.setAttribute('aria-label', [word.textContent, text].filter(Boolean).join(', '));
  }
  paint(pcNow);
  const timer = setInterval(() => {
    if (!el.isConnected) {
      clearInterval(timer);
      return;
    }
    paint(Date.now() + offset);
  }, REFRESH_MS);
  if (!onShow || !isDiscordAlert(alert)) return el;
  const show = button({ icon: 'app-window', title: 'Open Discord', color: 'violet', cls: 'alshow', tap: () => onShow(alert) });
  return h('div', { class: 'alrow' }, el, show);
}
