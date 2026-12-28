// The name of a 1x1 key, put on its lines, and what its state is (deck/small.js decides the layout; the words are measured
// with the font the name is set in). Called only when the name, the kind of state or the tiles' size changes, never at
// every paint: deck.js keeps the last result.
import { h, wordsOf } from '../look/core.js';
import { fitRows, stateKind } from './small.js';

let measure = null;   // a canvas context: the width of a word in the name's font

/** The kind of state a key shows: 'none', 'lamp' (only On or Off) or 'word' (any other word, or a time). The time itself
 *  is not read: it changes every second, and nothing else about the key changes with it. */
export function stateKindOf(key) {
  const st = key.querySelector('.st');
  const time = st?.querySelector('.num')?.textContent ?? '';
  const word = [...(st?.children ?? [])].filter((c) => !c.classList.contains('num')).map((c) => c.textContent).join(' ');
  return stateKind({ word: word.trim(), time: time.trim() });
}

/** Puts the name of the 1x1 key `key` on `lines` lines (one or two), in a smaller step where a word needs it. Returns false
 *  when words had to be left off. */
export function setSmallName(key, lines) {
  const nm = key.querySelector('.nm');
  const words = wordsOf(nm.dataset.words ?? '').filter((part) => !/\s/.test(part));
  nm.style.fontSize = '';
  const style = getComputedStyle(nm);
  measure ??= document.createElement('canvas').getContext('2d');
  measure.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
  const width = (text) => measure.measureText(text).width;
  const fit = fitRows(words.map(width), { space: width(' '), dots: width('…'), room: nm.clientWidth, lines, size: parseFloat(style.fontSize) });
  if (fit.size < parseFloat(style.fontSize)) nm.style.fontSize = `${fit.size}px`;
  nm.replaceChildren(...fit.rows.map(({ ids, cut }) => h('span', { class: 'ln' }, ids.map((i) => words[i]).join(' ') + (cut ? '…' : ''))));
  return fit.rows.every((row) => !row.cut);
}
