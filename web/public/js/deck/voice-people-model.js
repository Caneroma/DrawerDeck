// The rules of the voice sheet for one person and for "You" (deck/voice-people.js is the screen): which face opens what, where the
// sheet goes when a person leaves, what a slider sends and what the words say. Pure: no DOM. Tested in
// web/test/deck/voice-people-model.test.js.

export const ME = 'You';          // the sheet's name for the PC's own person (the one with `me`)
export const HOLD_AT = 100, HOLD_RANGE = 3;   // a slider's tick at 100 holds lightly: 97 to 103 is 100
export const LEFT_MS = 3000;      // "Sam left." stays this long
export const ANSWER_HOLD_MS = 1500;   // a slider keeps its own value this long after the PC's answer, while the PC's number is not the same

/** A volume (0 to 200) with the hold at 100: what a slider sends and shows. */
export function heldVolume(v) {
  const n = Math.round(v);
  return Math.abs(n - HOLD_AT) <= HOLD_RANGE ? HOLD_AT : n;
}

/** The sheet's key of a person: 'You' for the PC's own person, else the PC's person id. */
export function sheetWhoOf(person) {
  return person?.me === true ? ME : String(person?.id ?? '');
}

/** The face a tap on a face of the tile opens: `index` into the tile's faces (people in the PC's order). */
export function openedBy(people = [], index) {
  const p = people[index];
  return p ? sheetWhoOf(p) : null;
}

/** The "+N" of the tile opens the first person who did not fit: the first face after the shown ones. */
export function firstNotShown(people = [], shown = 0) {
  return openedBy(people, shown);
}

/** Who the sheet goes to when `leftId` has left: the person in its place (or the last one), null when nobody is left to show. */
export function nextAfterLeave(before = [], after = [], leftId) {
  const at = before.findIndex((p) => sheetWhoOf(p) === leftId);
  if (after.length === 0) return null;
  const place = at < 0 ? 0 : Math.min(at, after.length - 1);
  return sheetWhoOf(after[place]);
}

/** A person's words under the name: "Talking", "Muted" or '' (talking wins over muted, as the tile's faces do). */
export function personStateWord(person) {
  return person?.talks === true ? 'Talking' : person?.muted === true ? 'Muted' : '';
}

/** The word of the mute key for a person: 'Mute', or 'Muted by you' while hushed. */
export function hushWordOf(hushed) {
  return hushed ? 'Muted by you' : 'Mute';
}

/** The volume's words: "62%". */
export function volumeText(v) {
  return `${Math.round(v)}%`;
}

/** "Back to 100%" is there only when the volume is not 100. */
export function backShown(v) {
  return Math.round(v) !== HOLD_AT;
}

/** The face's label: "Sam, talking, 100%" (the screen reader's words); "You" has no volume. */
export function faceLabelOf(person) {
  const state = personStateWord(person).toLowerCase();
  const me = person?.me === true;
  const name = me ? ME : String(person?.name ?? '');
  return [name, state, me ? '' : volumeText(person?.volume ?? HOLD_AT)].filter(Boolean).join(', ');
}

/** What the strip's faces are built from: they stay while it is the same (talk, mute, volume and picture change in place). */
export function stripSigOf(people = []) {
  return people.map((p) => [sheetWhoOf(p), p.name, p.me].join('|')).join(';');
}

/**
 * Whether a slider keeps showing the device's own value `own` (the number it sent) while the PC's number `pc` is not yet
 * the same: before any answer (`answeredAt` null), and at most ANSWER_HOLD_MS after the PC's last answer.
 */
export function keepsOwn({ own, pc, answeredAt, now }) {
  if (answeredAt == null) return true;
  return own !== pc && now - answeredAt <= ANSWER_HOLD_MS;
}

/** The word of the Push to Talk key: "On", or "Voice Activity" when off. */
export function switchWordOf(kind, on) {
  return on ? 'On' : 'Voice Activity';
}

/** The line that says a person left, for LEFT_MS. */
export function leftLineOf(name) {
  return `${String(name ?? '')} left.`;
}

/**
 * What a slider change sends: `target` is a person's id (the volume of one person, a SetVoicePerson), 'mic' (Input Volume, 0 to 100),
 * 'sound' (Output Volume, 0 to 200), or 'pushToTalk'. Returns the request's fields.
 */
export function changeOf(target, value) {
  if (target === 'mic') return { micLevel: Math.round(value) };
  if (target === 'sound') return { soundLevel: heldVolume(value) };
  if (target === 'pushToTalk') return { [target]: value === true };
  return { person: String(target), volume: heldVolume(value) };
}
