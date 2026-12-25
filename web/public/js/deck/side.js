// The tablet Deck's side column: the PC's readings two by two, the AI chats at work, and one box with a line per AI limit.
// It shows what the PC page shows, shortly, from the same parts (pc/parts.js). CSS hides the column everywhere but on a tablet.
import { h, setText, button } from '../look/core.js';
import { createReadings, paintLimit } from '../pc/parts.js';
import { limitsOf, limitLines, aiService } from '../pc/model.js';
import { sideRowsOf } from './chats-model.js';
import { createChatKeys } from './chats.js';
import { limitsFit } from './side-fit.js';

/** `kept` holds the last news the PC sent (deck/kept.js). paint({ system, usage, pcNow, online, chatList }) says what the PC
 *  allows, the PC's clock now, whether it is there and the AI chats (views, deck/chats-model.js); the column is hidden when
 *  it allows neither and there are no chats. `onPc()` leads to the PC page, for the chats that do not fit. */
export function createSide({ kept, onPc = () => {} }) {
  const readings = createReadings();
  const head = h('h3', {}, 'AI chats');
  const chatKeys = createChatKeys({ tap: () => onPc() });
  const more = button({ label: '+0', cls: 'chatmore', tap: () => onPc() });
  const chatList = h('div', { class: 'chatlist' });
  const chatBox = h('div', { class: 'well chatbox', hidden: true }, head, chatList);
  const lh = h('h3', {}, 'AI limits');
  const lim = h('div', { class: 'well lim' }, lh);
  const el = h('div', { class: 'side', hidden: true }, readings.el, chatBox, lim);
  let sig = '', lines = [];
  let limitsWanted = false;   // the PC allows the limits and the column has the page for them
  // the room the column has: the box is shown whole when its heading and two lines fit after the readings and the chats
  // Without chats the box is as it always was (it scrolls in the room there is); the fit only decides with chats shown.
  function fitLimits() {
    if (!limitsWanted) { lim.hidden = true; return; }
    lim.hidden = false;
    if (chatBox.hidden) return;
    const cs = getComputedStyle(el), box = getComputedStyle(lim);
    const gap = parseFloat(cs.rowGap) || 0;
    const pad = parseFloat(box.paddingTop) + parseFloat(box.paddingBottom);
    const above = [readings.el, chatBox].filter((x) => !x.hidden);
    const room = el.clientHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom)
      - above.reduce((sum, x) => sum + x.offsetHeight, 0) - gap * above.length;
    const fits = limitsFit({ room, pad, head: lh.offsetHeight, rows: lines.map((l) => l.el.offsetHeight), gap: parseFloat(box.rowGap) || 0 });
    lim.hidden = !fits;
  }
  new ResizeObserver(() => fitLimits()).observe(el);

  function makeLine(line) {
    const name = h('span', { class: 't14' }, line.name);
    if (line.used === undefined) {   // no numbers: why
      const note = h('p', { class: 'sl' });
      return { note, el: h('div', { class: 'lrow note' }, h('div', { class: 'lline' }, name), note) };
    }
    const used = h('span', { class: 'num' }), meter = h('div', { class: 'meter' }, h('i'));
    return { used, meter, el: h('div', { class: 'lrow', 'data-ai': aiService(line.id) }, h('div', { class: 'lline' }, name, used), meter, h('p', { class: 'sl' }, line.period)) };
  }
  function paintLimits(pcNow) {
    lim.hidden = false;
    const list = limitLines(limitsOf(kept.usage, pcNow));
    // made again only when the lines or their words change; the box keeps its place while numbers move
    const now = JSON.stringify(list.map((l) => [l.key, l.name, l.period]));
    if (now !== sig) {
      sig = now;
      lines = list.map(makeLine);
      lim.replaceChildren(lh, ...lines.map((l) => l.el));
    }
    list.forEach((line, i) => {
      const l = lines[i];
      if (l.note) return setText(l.note, line.note);
      l.el.classList.toggle('old', line.old);
      setText(l.used, line.used);
      paintLimit(l.meter, line.percent, line.old);
    });
  }
  // the chats: up to three, or two and "N more" that leads to the PC page
  function paintChats(views, online) {
    chatBox.hidden = views.length === 0;
    if (views.length === 0) { chatKeys.arrange(chatList, []); return; }
    const { keys, rest } = sideRowsOf(views);
    setText(more.querySelector('.lb'), `${rest} more`);
    more.setAttribute('aria-label', `${rest} more AI ${rest === 1 ? 'chat' : 'chats'}, show all on the PC`);
    more.setAttribute('aria-disabled', String(!online));
    chatKeys.arrange(chatList, [...keys.map((v) => chatKeys.keyOf(v)), ...(rest ? [more] : [])]);
    chatKeys.prune(new Set(views.map((v) => v.id)));
  }

  function paint({ system, usage, pcNow, online, chatList: views = [] }) {
    el.hidden = !system && !usage && views.length === 0;
    el.classList.toggle('offline', !online);
    readings.el.hidden = !system;
    if (system) readings.paint(kept);
    limitsWanted = Boolean(usage);
    if (usage) paintLimits(pcNow);
    paintChats(views, online);
    fitLimits();
  }

  return { el, paint };
}
