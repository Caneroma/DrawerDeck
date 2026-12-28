// What an info tile says. It shows what the PC sends and never an invented number: a reading that is out of date or has no
// answer is dimmed and says so; a time in another city is counted by the device from its own clock; a line that says how long
// ago ("2 min ago") counts on from the PC's clock. Pure: tested without a page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { infoView, agoLine, cityTime, infoPictureOf } from '../../public/js/deck/info-model.js';

const PC = 1_800_000_000_000;   // the PC's clock, in ms
const minutes = (n) => n * 60_000;

test('a tile with no reading yet shows a dash and says there is no value yet, and claims nothing', () => {
  const v = infoView({ name: 'Disk', info: undefined, pcNow: PC, online: true });
  assert.equal(v.state, 'empty');
  assert.equal(v.value, '—');
  assert.equal(v.line, 'No value yet');
  assert.equal(v.meter, null);
  assert.equal(v.tick, false);
});

test('a new reading shows the PC\'s words and its meter, in the normal state', () => {
  const v = infoView({ name: 'Claude limit', info: { value: '43% used', line: 'Resets in 1 h 48 min', meter: 0.43, kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, online: true });
  assert.equal(v.state, 'ok');
  assert.equal(v.value, '43% used');
  assert.equal(v.line, 'Resets in 1 h 48 min');
  assert.equal(v.meter, 0.43);
  assert.equal(v.dim, false);
});

test('a value that needs a look is amber, with the warning state', () => {
  const v = infoView({ name: 'Disk', info: { value: '94%', line: 'Almost full', warn: true, kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, online: true });
  assert.equal(v.state, 'need');
  assert.equal(v.warn, true);
});

test('a reading that is out of date is dimmed and keeps the PC\'s line, "From 14:02"', () => {
  const v = infoView({ name: 'Launch', info: { value: '12 days', line: 'From 14:02', kind: 'INFO_KIND_OLD', atMs: PC - minutes(90) }, pcNow: PC, online: true });
  assert.equal(v.state, 'old');
  assert.equal(v.dim, true);
  assert.equal(v.line, 'From 14:02');
  assert.equal(v.tick, false, 'a time the PC wrote does not count on');
});

test('no answer is dimmed and shows the PC\'s words', () => {
  const v = infoView({ name: 'Time in Tokyo', info: { value: 'No answer', line: 'Last try 14:05', kind: 'INFO_KIND_NO_ANSWER', atMs: PC }, pcNow: PC, online: true });
  assert.equal(v.state, 'none');
  assert.equal(v.value, 'No answer');
  assert.equal(v.dim, true);
});

test('no answer with no words of its own says No answer', () => {
  const v = infoView({ name: 'Build', info: { value: '', line: '', kind: 'INFO_KIND_NO_ANSWER', atMs: PC }, pcNow: PC, online: true });
  assert.equal(v.value, 'No answer');
});

test('an empty value from the PC is a dash, never a number made up here', () => {
  const v = infoView({ name: 'Reviews', info: { value: '', line: '', kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, online: true });
  assert.equal(v.value, '—');
});

test('a line that says how long ago counts on from the PC\'s clock: "2 min ago" becomes "5 min ago" five minutes later', () => {
  const at = PC - minutes(2);
  assert.equal(agoLine('release, 2 min ago', at, PC), 'release, 2 min ago');
  assert.equal(agoLine('release, 2 min ago', at, PC + minutes(3)), 'release, 5 min ago');
  const v = infoView({ name: 'Build', info: { value: 'Failed', line: 'release, 2 min ago', warn: true, kind: 'INFO_KIND_OK', atMs: at }, pcNow: PC + minutes(3), online: true });
  assert.equal(v.line, 'release, 5 min ago');
  assert.equal(v.tick, true, 'the tile counts on while it is shown');
});

test('under a minute the line says just now; an hour and more in hours', () => {
  assert.equal(agoLine('done, 1 min ago', PC - 20_000, PC), 'done, just now');
  assert.equal(agoLine('done, 1 min ago', PC - minutes(125), PC), 'done, 2 h ago');
});

test('a line without a time of its own is kept as it is', () => {
  assert.equal(agoLine('Team call', PC - minutes(5), PC), 'Team call');
  assert.equal(agoLine('release, 2 min ago', 0, PC), 'release, 2 min ago', 'no time from the PC: nothing is counted');
});

test('a time in another city is counted by the device from its own clock, and it goes on', () => {
  const now = Date.UTC(2026, 11, 26, 8, 5);   // 08:05 in UTC
  assert.equal(cityTime('Asia/Tokyo', now), '17:05');
  assert.equal(cityTime('Europe/London', now), '08:05');
  const v = infoView({ name: 'Time in Tokyo', info: { value: '', line: 'Your time 14:05', zone: 'Asia/Tokyo', kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, nowMs: now, online: true });
  assert.equal(v.value, '17:05');
  assert.equal(v.line, 'Your time 14:05');
  assert.equal(v.tick, true);
});

test('a city the device does not know says No answer, not a time', () => {
  const v = infoView({ name: 'Time in Nowhere', info: { value: '', line: '', zone: 'Not/AZone', kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, nowMs: PC, online: true });
  assert.equal(v.state, 'none');
  assert.equal(v.value, '—');
  assert.equal(v.line, 'No answer');
});

test('out of reach the tile is dimmed, and its words stay as they were', () => {
  const v = infoView({ name: 'Disk', info: { value: '94%', line: 'Almost full', warn: true, kind: 'INFO_KIND_OK', atMs: PC }, pcNow: PC, online: false });
  assert.equal(v.dim, true);
  assert.equal(v.value, '94%');
});

test('the Internet info tile has the globe picture; the other info tiles have none of their own', () => {
  assert.equal(infoPictureOf('internet'), 'globe');
  assert.equal(infoPictureOf('disk'), null);
  assert.equal(infoPictureOf(undefined), null);
});

test('a line that only repeats the name of the tile is left out', () => {
  const same = infoView({ name: 'CI', info: { value: 'Failed: Page tests', line: 'ci', atMs: 0 } });
  assert.equal(same.line, '');
  assert.equal(same.value, 'Failed: Page tests');
  const other = infoView({ name: 'CI', info: { value: 'Failed', line: 'CI runs', atMs: 0 } });
  assert.equal(other.line, 'CI runs');
});
