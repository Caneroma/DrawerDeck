// The mic's lamps and words, from the level the PC sends: how many lamps are lit, how the quiet falls, when "No sound"
// is said, and when the level is watched at all. Pure: tested here, drawn by deck/mic-slot.js and deck/deck.js.
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { lampsLit, lampTone, createMicSound, micSlotOf, wantsMicLevel, levelOf, lampCountOf, quietView, slotRoomOf } from '../../public/js/deck/mic-level-model.js';

test('lamps lit follow the loudness: none below .1, at least one above, all of them at 1; 5 on a tile, 10 on a wide key', () => {
  assert.equal(lampsLit(0, 5), 0);
  assert.equal(lampsLit(0.1, 5), 0, 'exactly .1 is not heard');
  assert.equal(lampsLit(0.11, 5), 1);
  assert.equal(lampsLit(0.5, 5), 3, 'ceil(.5 * 5)');
  assert.equal(lampsLit(0.5, 10), 5);
  assert.equal(lampsLit(1, 5), 5);
  assert.equal(lampsLit(1, 10), 10);
  assert.equal(lampsLit(7, 10), 10, 'a level above 1 lights all of them, no more');
});

test('a tile of 84 px and more has five lamps; a smaller 1 by 1 tile three, and a key two wide ten, whatever the words', () => {
  assert.equal(lampCountOf(1, 96), 5);
  assert.equal(lampCountOf(1, 84), 5);
  assert.equal(lampCountOf(1, 78.5), 3, 'a phone of 390 wide');
  assert.equal(lampCountOf(1, 66), 3, 'a phone of 360 wide');
  assert.equal(lampCountOf(2, 66), 10);
  assert.equal(lampCountOf(1), 5, 'no tile measured yet: the usual five');
});

test('the last lamp of three is amber; of five and ten the last two', () => {
  assert.equal(lampTone(0, 3), 'on');
  assert.equal(lampTone(1, 3), 'on');
  assert.equal(lampTone(2, 3), 'hot');
  assert.equal(lampsLit(0.9, 3), 3);
});

test('the last two lamps are amber, the others green', () => {
  assert.equal(lampTone(0, 5), 'on');
  assert.equal(lampTone(2, 5), 'on');
  assert.equal(lampTone(3, 5), 'hot');
  assert.equal(lampTone(4, 5), 'hot');
  assert.equal(lampTone(7, 10), 'on');
  assert.equal(lampTone(8, 10), 'hot');
  assert.equal(lampTone(9, 10), 'hot');
});

test('loud shows at once and quiet falls by .17 for each 50 ms, so a slower paint falls the same way', () => {
  const s = createMicSound();
  assert.deepEqual(s.step(0.8, 0), { shown: 0.8, quiet: false });
  assert.equal(s.step(0, 50).shown, 0.8 - 0.17);
  assert.ok(Math.abs(s.step(0, 100).shown - (0.8 - 0.34)) < 1e-9);
  const later = createMicSound();
  later.step(0.8, 0);
  assert.equal(later.step(0, 250).shown, 0, 'five 50 ms steps in one 250 ms step: the fall is the same, and it stops at 0');
});

test('No sound comes after more than 5 s of nothing heard, counted from the first level, and is left at once when something is heard', () => {
  const s = createMicSound();
  s.step(0, 0);
  assert.equal(s.step(0, 5000).quiet, false, 'five seconds is not more than five');
  assert.equal(s.step(0, 5050).quiet, true);
  assert.equal(s.step(0.5, 5100).quiet, false, 'heard: back at once');
  assert.equal(s.step(0, 5200).quiet, false, 'the count starts again from what was heard');
  assert.equal(s.step(0, 10_150).quiet, false, 'the count runs from what was heard last, at 5.2 s');
  assert.equal(s.step(0, 10_250).quiet, true);
});

test('a level that is not set resets the count: the next level starts it again', () => {
  const s = createMicSound();
  s.step(0, 0);
  assert.equal(s.step(undefined, 3000), null, 'nothing is claimed without a level');
  assert.equal(s.step(0, 6000).quiet, false, 'counted from this level, not from the first one');
  assert.equal(s.step(0, 11_050).quiet, true);
});

test('the lamps are drawn for a switch that is on with a level; muted keeps the slot dark; nothing else gets one', () => {
  assert.equal(micSlotOf({ shows: true, online: true, on: true, level: 0.2 }), 'on');
  assert.equal(micSlotOf({ shows: true, online: true, on: true, level: 0 }), 'on', 'a level of 0 is a level');
  assert.equal(micSlotOf({ shows: true, online: true, on: true, level: undefined }), 'none', 'the PC cannot read the mic: today\'s button');
  assert.equal(micSlotOf({ shows: true, online: true, on: false, level: undefined }), 'off', 'muted: the slot is there and dark');
  assert.equal(micSlotOf({ shows: true, online: true, on: null, level: 0.2 }), 'none', 'a state not known yet');
  assert.equal(micSlotOf({ shows: false, online: true, on: true, level: 0.2 }), 'none', 'an older PC: no slot');
  assert.equal(micSlotOf({ shows: true, online: false, on: false, level: undefined }), 'none', 'away: today\'s button');
});

test('the level is watched only while the Deck is in view, the screen is seen, the PC is there and a mic button of the page is on', () => {
  const all = { showing: true, visible: true, online: true, micOn: true };
  assert.equal(wantsMicLevel(all), true);
  assert.equal(wantsMicLevel({ ...all, showing: false }), false, 'another page, or the calm clock');
  assert.equal(wantsMicLevel({ ...all, visible: false }), false, 'the screen is hidden');
  assert.equal(wantsMicLevel({ ...all, online: false }), false);
  assert.equal(wantsMicLevel({ ...all, micOn: false }), false, 'muted, or no mic button on this page');
});

test('levelOf reads the number the PC sent, and null when it claims none', () => {
  assert.equal(levelOf({ micLevel: { level: 0.3 } }), 0.3);
  assert.equal(levelOf({ micLevel: {} }), null);
  assert.equal(levelOf({ micLevel: null }), null);
  assert.equal(levelOf({}), null);
});

test('No sound is the amber face of an on mic, said as its words, and the mic stays on: the view keeps its state', () => {
  const on = { id: 'mic', name: 'Mic', color: 'green', state: 'on', lamp: true, word: 'On', say: 'On', icon: 'microphone', warn: false };
  assert.deepEqual(quietView(on), { ...on, quiet: true, color: 'amber', word: 'No sound', say: 'No sound' });
  assert.equal(on.state, 'on', 'the view it was given is not changed');
});

test('a slot is left out when it would reach the lower edge of the face or touch the words', () => {
  // the face is 0 to 66 high; the slot is 28 to 75 (a 1 by 1 phone tile): it runs past the face
  assert.equal(slotRoomOf({ slot: { left: 53, right: 68, top: 28, bottom: 75 }, face: { bottom: 66 }, words: [] }), false);
  // a tile of 96 px: the slot ends 21px above the face's edge, and the words are far to the left
  assert.equal(slotRoomOf({ slot: { left: 73, right: 88, top: 28, bottom: 75 }, face: { bottom: 96 }, words: [{ left: 9, right: 40, top: 60, bottom: 74 }] }), true);
  // the words reach the slot
  assert.equal(slotRoomOf({ slot: { left: 53, right: 68, top: 28, bottom: 75 }, face: { bottom: 96 }, words: [{ left: 30, right: 60, top: 60, bottom: 74 }] }), false);
});
