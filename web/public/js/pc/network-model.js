// The Network box of the PC page as data: the two rates in Mbit/s, the link's word, the one sentence with its lamp, and the
// points of the two graphs. Pure, no DOM. The PC sends the rates in bytes a second and the internet's state (`network`, from
// the system news) and its NetworkReading (STREAM_NETWORK); the sentence and its words are made here. A PC that sends no reading
// gives the numbers only.
// Tested in web/test/pc/network-model.test.js.

const DASH = '–';          // an en dash: nothing known yet
const MBIT_BYTES = 125_000;  // bytes a second in one Mbit/s
const MIN_SCALE = 1;       // the graphs are scaled to at least 1 Mbit/s, so a quiet line stays at the foot

const finite = (x) => Number.isFinite(x);
const oneDecimal = (x) => x.toFixed(1).replace(/\.0$/, '');
/** A rate in Mbit/s: whole from 10 on, one decimal below ("40", "9.5", "0"); a dash when unknown. */
export function rateText(mbit) {
  if (!finite(mbit)) return DASH;
  return mbit >= 10 ? String(Math.round(mbit)) : oneDecimal(mbit);
}

/** Bytes a second as Mbit/s (NaN when the PC gave none). */
export function mbitOf(bytesPerSec) {
  return finite(bytesPerSec) ? (bytesPerSec * 8) / 1_000_000 : NaN;
}

/** The word for the link: "Wi-Fi" or "Cable"; '' for another kind or none. */
export function linkWord(link) {
  return { LINK_KIND_WIFI: 'Wi-Fi', LINK_KIND_CABLE: 'Cable', 2: 'Wi-Fi', 1: 'Cable' }[link] ?? '';
}

const pad = (n) => String(n).padStart(2, '0');
/** The time of day of a PC time in ms, on this phone's clock ("14:02"). `offsetMs` is the PC's clock minus this phone's. */
export function clockOf(pcMs, offsetMs = 0) {
  const d = new Date(pcMs - offsetMs);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const SENTENCE = {
  works: (ms) => (finite(ms) ? `Internet works. It answers in ${Math.round(ms)} ms.` : 'Internet works.'),
  slow: (ms) => `Slow to answer: ${Math.round(ms)} ms.`,
  offline: (since, offset) => (since > 0
    ? `No internet since ${clockOf(since, offset)}. The phone still reaches your PC.`
    : 'No internet. The phone still reaches your PC.'),
};

/** The Network box: { down, up, link, lamp, words }. `system` is the system news (the rates), `net` the NetworkReading (or null).
 *  `lamp` is 'works', 'slow', 'offline' or '' (no reading); the words are '' then too. `offsetMs` is the PC's clock minus this
 *  phone's (the store's pcClockOffsetMs). */
export function networkOf(system, net, { offsetMs = 0 } = {}) {
  const state = net?.state;
  const kind = { NETWORK_STATE_WORKS: 'works', 1: 'works', NETWORK_STATE_SLOW: 'slow', 2: 'slow', NETWORK_STATE_OFFLINE: 'offline', 3: 'offline' }[state] ?? '';
  let words = '';
  if (kind === 'works') words = SENTENCE.works(net.answerMs);
  else if (kind === 'slow') words = SENTENCE.slow(net.answerMs);
  else if (kind === 'offline') words = SENTENCE.offline(Number(net.offlineSinceMs), offsetMs);
  return {
    down: rateText(mbitOf(system?.netRxBytesPerSec)),
    up: rateText(mbitOf(system?.netTxBytesPerSec)),
    link: linkWord(net?.link),
    lamp: kind,
    words,
  };
}

/** One graph's points in a 100 by 100 box, left to right, the highest reading of the window at the top. A gap (null) is
 *  left out, and the scale is at least MIN_SCALE so that a line of nothing stays at the foot. */
export function graphPoints(values) {
  const n = values.length;
  const top = Math.max(MIN_SCALE, ...values.filter(finite));
  return values
    .map((v, i) => (finite(v) ? `${(i * 100 / Math.max(1, n - 1)).toFixed(1)},${(100 - (v / top) * 100).toFixed(1)}` : null))
    .filter((p) => p !== null)
    .join(' ');
}
