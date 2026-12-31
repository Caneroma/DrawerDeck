// The name of a 1x1 key, put on its lines, and what its state is (deck/small.js has the rules; the words are measured with
// the font the name is set in, at the size it has now). Called only when the name, the kind of state or the tiles' size
// changes, never at every paint: deck.js keeps the last result.
import { h, wordsOf } from '../look/core.js';
import { anyLongWord, fitRows, stateKind } from './small.js';

let measure = null;   // a canvas context: the width of a word in the name's font

/** The kind of state a key shows: 'none', 'lamp' (only On or Off) or 'word' (any other word, or a time). The time itself
 *  is not read: it changes every second, and nothing else about the key changes with it. */
export function stateKindOf(key) {
  const st = key.querySelector('.st');
  const time = st?.querySelector('.num')?.textContent ?? '';
  const word = [...(st?.children ?? [])].filter((c) => !c.classList.contains('num')).map((c) => c.textContent).join(' ');
  return stateKind({ word: word.trim(), time: time.trim() });
}

/** Puts the name of the 1x1 key `key` on `lines` lines (one or two) at the size it has now. Returns { whole, long }: `whole`
 *  is true when every word stands whole on its line (false when words had to be cut or a word is too long for the line),
 *  `long` is true when a single word is wider than its line. */
export function setSmallName(key, lines) {
  const nm = key.querySelector('.nm');
  const words = wordsOf(nm.dataset.words ?? '').filter((part) => !/\s/.test(part));
  const style = getComputedStyle(nm);
  measure ??= document.createElement('canvas').getContext('2d');
  measure.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
  const width = (text) => measure.measureText(text).width;
  const widths = words.map(width), room = nm.clientWidth;
  const fit = fitRows(widths, { space: width(' '), dots: width('…'), room, lines });
  nm.replaceChildren(...fit.rows.map(({ ids, cut }) => h('span', { class: 'ln' }, ids.map((i) => words[i]).join(' ') + (cut ? '…' : ''))));
  return { whole: fit.whole, long: anyLongWord(widths, room) };
}
