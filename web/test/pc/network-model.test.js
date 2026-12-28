// The Network box of the PC page as data (pc/network-model.js): the rates in Mbit/s, the link's word, the sentence with its
// lamp, and the graph's points. No DOM. A PC that does not send `network` shows the two numbers only.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mbitOf, rateText, linkWord, networkOf, clockOf, graphPoints } from '../../public/js/pc/network-model.js';

const MBIT = 125_000;   // bytes per second in one Mbit/s
const RATES = { netRxBytesPerSec: 40 * MBIT, netTxBytesPerSec: 4 * MBIT };
const WORKS = { link: 'LINK_KIND_WIFI', state: 'NETWORK_STATE_WORKS', answerMs: 12, offlineSinceMs: 0 };

test('bytes per second become Mbit/s; a rate is whole from 10 on and one decimal below', () => {
  assert.equal(mbitOf(5 * MBIT), 5);
  assert.equal(mbitOf(40 * MBIT), 40);
  assert.ok(Number.isNaN(mbitOf(undefined)));
  assert.equal(rateText(40), '40');
  assert.equal(rateText(412.4), '412');
  assert.equal(rateText(9.5), '9.5');
  assert.equal(rateText(4), '4');
  assert.equal(rateText(0.04), '0');
  assert.equal(rateText(NaN), '–', 'nothing known yet');
});

test('the link is Wi-Fi or Cable, and nothing for another or no kind', () => {
  assert.equal(linkWord('LINK_KIND_WIFI'), 'Wi-Fi');
  assert.equal(linkWord('LINK_KIND_CABLE'), 'Cable');
  assert.equal(linkWord('LINK_KIND_OTHER'), '');
  assert.equal(linkWord(undefined), '');
});

test('a working internet says how long it takes to answer, with a green lamp', () => {
  const v = networkOf(RATES, WORKS);
  assert.equal(v.down, '40');
  assert.equal(v.up, '4');
  assert.equal(v.link, 'Wi-Fi');
  assert.equal(v.lamp, 'works');
  assert.equal(v.words, 'Internet works. It answers in 12 ms.');
});

test('a working internet with no time of answer says only that it works', () => {
  const v = networkOf(RATES, { link: 'LINK_KIND_CABLE', state: 'NETWORK_STATE_WORKS' });
  assert.equal(v.words, 'Internet works.');
  assert.equal(v.link, 'Cable');
});

test('a slow answer is amber and gives the time', () => {
  const v = networkOf(RATES, { link: 'LINK_KIND_WIFI', state: 'NETWORK_STATE_SLOW', answerMs: 240 });
  assert.equal(v.lamp, 'slow');
  assert.equal(v.words, 'Slow to answer: 240 ms.');
});

test('no internet says since when, in the phone\'s clock, and that the phone still reaches the PC', () => {
  const since = new Date(2026, 11, 28, 14, 2).getTime();
  const v = networkOf({ netRxBytesPerSec: 0, netTxBytesPerSec: 0 }, { link: 'LINK_KIND_WIFI', state: 'NETWORK_STATE_OFFLINE', offlineSinceMs: since });
  assert.equal(v.lamp, 'offline');
  assert.equal(v.words, 'No internet since 14:02. The phone still reaches your PC.');
  assert.equal(v.down, '0');
});

test('no time of the outage: the sentence leaves the time out', () => {
  const v = networkOf(RATES, { link: 'LINK_KIND_WIFI', state: 'NETWORK_STATE_OFFLINE', offlineSinceMs: 0 });
  assert.equal(v.words, 'No internet. The phone still reaches your PC.');
});

test('the time of the PC is read with the clock difference of the sign-in', () => {
  const pcSince = new Date(2026, 11, 28, 14, 2).getTime() + 3_600_000;   // the PC's clock is an hour ahead
  const v = networkOf(RATES, { state: 'NETWORK_STATE_OFFLINE', offlineSinceMs: pcSince }, { offsetMs: 3_600_000 });
  assert.equal(v.words, 'No internet since 14:02. The phone still reaches your PC.');
  assert.equal(clockOf(pcSince, 3_600_000), '14:02');
});

test('an older PC with no network reading: the numbers only, no sentence, no kind', () => {
  const v = networkOf({ netRxBytesPerSec: 16 * MBIT, netTxBytesPerSec: 8 * MBIT }, null);
  assert.equal(v.down, '16');
  assert.equal(v.up, '8');
  assert.equal(v.words, '');
  assert.equal(v.lamp, '');
  assert.equal(v.link, '');
});

test('no system news at all: the rates are a dash', () => {
  const v = networkOf(null, null);
  assert.equal(v.down, '–');
  assert.equal(v.up, '–');
  assert.equal(v.words, '');
});

test('the graph is one line of the readings, scaled to the highest one of the window, and a gap is left out', () => {
  assert.equal(graphPoints([]), '');
  assert.equal(graphPoints([0, 0]), '0.0,100.0 100.0,100.0', 'nothing moves: the line stays at the foot');
  assert.equal(graphPoints([10, 5]), '0.0,0.0 100.0,50.0');
  assert.equal(graphPoints([10, null, 5]), '0.0,0.0 100.0,50.0', 'a gap is not drawn');
});
