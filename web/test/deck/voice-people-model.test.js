// The rules of the voice sheet (deck/voice-people-model.js): the hold at 100, which face opens what, who the sheet goes to when
// somebody leaves, what a slider sends, and the words of the sheet.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  heldVolume, sheetWhoOf, openedBy, firstNotShown, nextAfterLeave, personStateWord, hushWordOf, volumeText, backShown,
  faceLabelOf, switchWordOf, leftLineOf, changeOf, keepsOwn, stripSigOf, ANSWER_HOLD_MS, ME,
} from '../../public/js/deck/voice-people-model.js';
import { voiceView } from '../../public/js/deck/voice-model.js';

const person = (id, extra = {}) => ({ id, name: id.toUpperCase(), talks: false, muted: false, me: false, volume: 100, hushed: false, ...extra });
const you = person('', { name: 'You', me: true });

test('a volume at 97 to 103 is 100 (the tick holds), other values stay as they are', () => {
  assert.equal(heldVolume(97), 100);
  assert.equal(heldVolume(100), 100);
  assert.equal(heldVolume(103), 100);
  assert.equal(heldVolume(96.4), 96);
  assert.equal(heldVolume(104), 104);
  assert.equal(heldVolume(140), 140);
});

test("a person's key is their id, and the PC's own person is 'You'", () => {
  assert.equal(sheetWhoOf(person('p-sam')), 'p-sam');
  assert.equal(sheetWhoOf(you), ME);
  assert.equal(ME, 'You');
});

test('a tap on a face opens that person, and "+N" opens the first one who did not fit', () => {
  const people = [you, person('p-sam'), person('p-alex'), person('p-mira'), person('p-jo')];
  assert.equal(openedBy(people, 0), 'You');
  assert.equal(openedBy(people, 1), 'p-sam');
  assert.equal(openedBy(people, 9), null);
  assert.equal(firstNotShown(people, 3), 'p-mira');
  assert.equal(firstNotShown(people, 5), null);
});

test('when somebody leaves, the sheet goes to the one in their place, the last one, or nobody', () => {
  const before = [you, person('p-sam'), person('p-alex'), person('p-mira')];
  const middle = [you, person('p-sam'), person('p-mira')];
  assert.equal(nextAfterLeave(before, middle, 'p-alex'), 'p-mira');
  const last = [you, person('p-sam'), person('p-alex')];
  assert.equal(nextAfterLeave(before, last, 'p-mira'), 'p-alex');
  assert.equal(nextAfterLeave(before, [], 'p-sam'), null);
  assert.equal(leftLineOf('Sam'), 'Sam left.');
});

test('what a slider sends: the Input Volume (0 to 100), the Output Volume and a person (0 to 200, held at 100), Push to Talk', () => {
  assert.deepEqual(changeOf('mic', 64.4), { micLevel: 64 });
  assert.deepEqual(changeOf('sound', 99), { soundLevel: 100 });
  assert.deepEqual(changeOf('sound', 120), { soundLevel: 120 });
  assert.deepEqual(changeOf('p-sam', 140), { person: 'p-sam', volume: 140 });
  assert.deepEqual(changeOf('p-sam', 101), { person: 'p-sam', volume: 100 });
  assert.deepEqual(changeOf('pushToTalk', 0), { pushToTalk: false });
});

test('the words: Talking or Muted under the name, "Mute" or "Muted by you", "Back to 100%" only off 100', () => {
  assert.equal(personStateWord(person('p-sam', { talks: true })), 'Talking');
  assert.equal(personStateWord(person('p-lee', { muted: true })), 'Muted');
  assert.equal(personStateWord(person('p-ren')), '');
  assert.equal(hushWordOf(false), 'Mute');
  assert.equal(hushWordOf(true), 'Muted by you');
  assert.equal(volumeText(62.4), '62%');
  assert.equal(backShown(100), false);
  assert.equal(backShown(140), true);
});

test('the face says who, how they are and how loud: "Sam, talking, 100%"', () => {
  assert.equal(faceLabelOf(person('p-sam', { name: 'Sam', talks: true })), 'Sam, talking, 100%');
  assert.equal(faceLabelOf(person('p-kit', { name: 'Kit', muted: true, volume: 140 })), 'Kit, muted, 140%');
  assert.equal(faceLabelOf(you), 'You');
});

test('Push to Talk says On, or Voice Activity when it is off', () => {
  assert.equal(switchWordOf('pushToTalk', false), 'Voice Activity');
  assert.equal(switchWordOf('pushToTalk', true), 'On');
});

test('a tile with the sound makes its faces buttons on the 4 by 2 tile only', () => {
  const voice = { state: 'VOICE_STATE_IN_CHANNEL', channel: 'Gaming', server: 'Night Owls', sinceMs: 0, people: [you], sound: { micLevel: 50, soundLevel: 100, pushToTalk: false } };
  assert.equal(voiceView({ voice, kind: 'tile' }).editable, true);
  assert.equal(voiceView({ voice, kind: 'small' }).editable, false);
  assert.equal(voiceView({ voice, kind: 'side' }).editable, false);
  assert.equal(voiceView({ voice: { ...voice, sound: undefined }, kind: 'tile' }).editable, false);
});

test('the strip keeps its faces while talk, mute, volume and picture change; the people, their order or names make it new', () => {
  const people = [you, person('p-sam', { name: 'Sam' }), person('p-kit', { name: 'Kit' })];
  const sig = stripSigOf(people);
  assert.equal(stripSigOf([you, { ...people[1], talks: true, muted: true, volume: 140, picture: 'pic-1' }, people[2]]), sig);
  assert.notEqual(stripSigOf([you, people[2], people[1]]), sig, 'the order');
  assert.notEqual(stripSigOf([you, { ...people[1], name: 'Sammy' }, people[2]]), sig, 'a name');
  assert.notEqual(stripSigOf([people[1], people[2]]), sig, 'a person who left');
});

test('a slider keeps its own value until the PC\'s number is the same, at most 1.5 s after the PC\'s answer', () => {
  assert.equal(ANSWER_HOLD_MS, 1500);
  assert.equal(keepsOwn({ own: 80, pc: 60, answeredAt: null, now: 9999 }), true, 'no answer yet: a value on the way');
  assert.equal(keepsOwn({ own: 80, pc: 60, answeredAt: 1000, now: 2400 }), true, '1.4 s after the answer, the PC says 60');
  assert.equal(keepsOwn({ own: 80, pc: 60, answeredAt: 1000, now: 2600 }), false, 'after 1.5 s it shows the PC');
  assert.equal(keepsOwn({ own: 80, pc: 80, answeredAt: 1000, now: 1100 }), false, 'the PC has the same number');
});
