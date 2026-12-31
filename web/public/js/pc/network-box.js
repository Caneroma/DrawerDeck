// The Network box of the PC page (beside Battery): the two rates in Mbit/s with their small graphs, the link's word, one sentence
// with its lamp, and Test speed, which opens the sheet (pc/speed-sheet.js). Built once; only text, classes and points change.
// The rules are in network-model.js. Tested by the model tests; the look in the pictures.
import { h, setText, button } from '../look/core.js';
import { networkOf, graphPoints } from './network-model.js';
import { sparkOf } from './parts.js';

/** Returns { el, paint(kept, reading, offsetMs) }. `kept` is the kept news (deck/kept.js: system and graph), `reading` the PC's
 *  NetworkReading (the store's network, its own stream); `onTest()` opens the sheet. */
export function createNetworkBox({ onTest }) {
  const link = h('span', { class: 'netlink', hidden: true });
  const column = (name, arrow) => {
    const num = h('b', { class: 'big num nnum' }), unit = h('span', { class: 'sl nunit' }, 'Mbit/s');
    const spark = sparkOf();
    const el = h('div', { class: `ncol ${name}`, role: 'group', 'aria-label': name }, h('p', {}, h('span', { class: 'arr', 'aria-hidden': 'true' }, arrow), num, unit));
    return { el, num, spark };
  };
  const down = column('Download', '↓'), up = column('Upload', '↑');
  const sparks = h('div', { class: 'nsparks', 'aria-hidden': 'true' }, down.spark.el, up.spark.el);
  const lamp = h('i', { class: 'dot', 'aria-hidden': 'true' });
  const words = h('span', { class: 'nwords' });
  const line = h('p', { class: 'nline', hidden: true }, lamp, words);
  const test = button({ label: 'Test speed', tap: () => onTest() });
  test.classList.add('ntest');
  const el = h('div', { class: 'well stat net' }, h('div', { class: 'sthead' }, h('span', { class: 'sl' }, 'Network'), link),
    h('div', { class: 'ncols' }, down.el, up.el), sparks, line, test);
  let lastLamp = '';

  return {
    el,
    paint(kept, reading, offsetMs = 0) {
      const v = networkOf(kept.system, reading, { offsetMs });
      setText(down.num, v.down);
      setText(up.num, v.up);
      for (const { num } of [down, up]) num.toggleAttribute('data-long', num.textContent.length > 3);   // 1250: smaller, in the same room
      setText(link, v.link);
      link.hidden = !v.link;
      down.spark.set(graphPoints(kept.graph?.down ?? []));
      up.spark.set(graphPoints(kept.graph?.up ?? []));
      setText(words, v.words);
      line.hidden = !v.words;
      if (lastLamp !== v.lamp) { line.dataset.lamp = v.lamp; lastLamp = v.lamp; }
    },
  };
}
