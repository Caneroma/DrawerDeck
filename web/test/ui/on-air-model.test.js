// On air as data (ui/on-air-model.js): the line under the PC's name, the rows of the On air sheet and the mute button's words.
// The connection's own words win (the line is null while the PC is away). No DOM.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { onAirLine, onAirRows, muteWords, showsMute } from '../../public/js/ui/on-air-model.js';

const since = new Date(2026, 11, 28, 14, 2).getTime();
const use = (program, ms = since) => ({ program, sinceMs: ms });
const air = (over = {}) => ({ mic: [], camera: [], micMuted: false, ...over });

test('nothing on air: no line, so the header keeps "Connected"', () => {
  assert.equal(onAirLine(air(), { online: true }), null);
  assert.equal(onAirLine(null, { online: true }), null);
});

test('the mic in use is "Mic is on" with the red lamp, the camera "Camera is on", both "Mic and camera are on"', () => {
  assert.deepEqual(onAirLine(air({ mic: [use('Discord')] }), { online: true }), { words: 'Mic is on', lamp: 'on', kind: 'mic' });
  assert.deepEqual(onAirLine(air({ camera: [use('Chrome')] }), { online: true }), { words: 'Camera is on', lamp: 'on', kind: 'camera' });
  assert.deepEqual(onAirLine(air({ mic: [use('Discord')], camera: [use('Chrome')] }), { online: true }), { words: 'Mic and camera are on', lamp: 'on', kind: 'both' });
});

test('a muted mic with no camera is "Mic is muted" with a hollow ring; with a camera the camera is said', () => {
  assert.deepEqual(onAirLine(air({ mic: [use('Discord')], micMuted: true }), { online: true }), { words: 'Mic is muted', lamp: 'muted', kind: 'muted' });
  assert.deepEqual(onAirLine(air({ mic: [use('Discord')], camera: [use('Chrome')], micMuted: true }), { online: true }), { words: 'Camera is on', lamp: 'on', kind: 'camera' });
});

test('the connection\'s own words win: while the PC is away there is no On air line', () => {
  assert.equal(onAirLine(air({ mic: [use('Discord')] }), { online: false }), null);
});

test('the sheet has a row for each program: its name and the time it started on this phone\'s clock', () => {
  const rows = onAirRows(air({ mic: [use('Discord')], camera: [use('Chrome', since + 8 * 60_000)] }), { offsetMs: 0 });
  assert.deepEqual(rows, [
    { label: 'Mic', text: 'Discord, since 14:02' },
    { label: 'Camera', text: 'Chrome, since 14:10' },
  ]);
});

test('a program with no name is "A program", and the PC\'s clock difference is taken off the time', () => {
  const offset = 60_000 * 60;   // the PC is an hour ahead of this phone
  const rows = onAirRows(air({ mic: [use('', since + offset)] }), { offsetMs: offset });
  assert.deepEqual(rows, [{ label: 'Mic', text: 'A program, since 14:02' }]);
});

test('the mute key: "Mute my mic", or "Unmute my mic" once muted; it is there while the mic is in use or muted', () => {
  assert.equal(muteWords(false), 'Mute my mic');
  assert.equal(muteWords(true), 'Unmute my mic');
  assert.equal(showsMute(air({ mic: [use('Discord')] })), true);
  assert.equal(showsMute(air({ micMuted: true })), true);
  assert.equal(showsMute(air({ camera: [use('Chrome')] })), false, 'a camera alone has no mic to mute');
  assert.equal(showsMute(null), false);
});

test('the PC cannot see the mic or the camera and nothing else is on air: the line says so, amber, with no lamp of use', () => {
  assert.deepEqual(onAirLine({ mic: [], camera: [], micUnknown: true, cameraUnknown: true }), { words: 'Cannot see mic and camera', lamp: 'unknown', kind: 'unknown' });
  assert.equal(onAirLine({ mic: [], camera: [], micUnknown: true }).words, 'Cannot see the mic');
  assert.equal(onAirLine({ mic: [], camera: [], cameraUnknown: true }).words, 'Cannot see the camera');
});

test('when something is on air that line stands, and the rows add the one the PC cannot see', () => {
  const air = { mic: [], camera: [{ program: 'Zoom', sinceMs: 0 }], cameraUnknown: false, micUnknown: true };
  assert.deepEqual([onAirLine(air).words, onAirLine(air).lamp], ['Camera is on', 'on']);
  assert.deepEqual(onAirRows(air).at(-1), { label: 'Mic', text: 'cannot tell' });
});
