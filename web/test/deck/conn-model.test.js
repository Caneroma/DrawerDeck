// A connection's tile says what the PC sends: its tone (the picture's colour, and the outline for waits and failed), its rows and
// whether the PC can open the page. A device without the right sees "Off on this device" and nothing of the reading; a PC
// that predates the tone, the rows and the can-open flag shows the tile as before. Pure: tested without a page.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { connectionView, connectionPicture, isConnectionKind, toneOf, rowLookOf, namedIn, CONNECTION_PICTURES, PICTURE_COLOUR } from '../../public/js/deck/conn-model.js';

const PC = 1_800_000_000_000;   // the PC's clock, in ms
const minutes = (n) => n * 60_000;
const view = (info, extra = {}) => connectionView({ name: 'Pull requests', picture: 'git-pull-request', info, pcNow: PC, nowMs: PC, ...extra });

test('the connection kinds are the ten the PC names, each with its picture', () => {
  assert.deepEqual(Object.keys(CONNECTION_PICTURES), ['pulls', 'reviews', 'release', 'workflow', 'inbox', 'meeting', 'today', 'chats', 'newest_chat', 'alert']);
  assert.deepEqual(Object.values(CONNECTION_PICTURES), ['git-pull-request', 'eye', 'rocket-launch', 'lightning', 'chat-circle-dots', 'calendar-blank', 'calendar-check', 'chats', 'list', 'bell']);
  for (const kind of Object.keys(CONNECTION_PICTURES)) assert.equal(isConnectionKind(kind), true, kind);
  for (const kind of ['disk', 'limit', 'build', 'days', 'city', 'script', '']) assert.equal(isConnectionKind(kind), false, kind);
});

test('a button with a picture of its own shows it; else the picture of its kind', () => {
  assert.equal(connectionPicture({ infoOf: 'release', icon: '' }), 'rocket-launch');
  assert.equal(connectionPicture({ infoOf: 'release', icon: ':flag' }), 'flag');
  assert.equal(connectionPicture({ infoOf: 'alert' }), 'bell');
  assert.equal(connectionPicture({ infoOf: 'nothing-known', icon: '' }), 'star');
});

test('each tone the PC sends is known by its enum name or its number; the others are none', () => {
  assert.deepEqual(
    ['INFO_TONE_GOOD', 'INFO_TONE_WAITS', 'INFO_TONE_FAILED', 'INFO_TONE_RUNNING', 'INFO_TONE_LATER'].map(toneOf),
    ['good', 'waits', 'failed', 'running', 'later'],
  );
  assert.deepEqual([1, 2, 3, 4, 5].map(toneOf), ['good', 'waits', 'failed', 'running', 'later']);
  assert.equal(toneOf('INFO_TONE_UNSPECIFIED'), '');
  assert.equal(toneOf(0), '');
  assert.equal(toneOf('INFO_TONE_SOMETHING_NEW'), '', 'a tone a newer PC sends is no tone here');
});

test('good is green, waits amber and failed coral; running and later keep the soft colour of the page', () => {
  assert.deepEqual(PICTURE_COLOUR, { good: '#4FD69A', waits: '#FFBE55', failed: '#FF7A66' });
});

test('good: the tone is good, no outline', () => {
  const v = view({ value: '3', line: 'All pass', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_GOOD', atMs: PC });
  assert.equal(v.state, 'ok');
  assert.equal(v.tone, 'good');
  assert.equal(v.outline, '');
});

test('waits: amber, with an outline (the tile and its line take the colour)', () => {
  const v = view({ value: '2', line: 'Waits for your approval', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_WAITS', atMs: PC });
  assert.equal(v.tone, 'waits');
  assert.equal(v.outline, 'waits');
  assert.equal(v.line, 'Waits for your approval', 'the words say it too');
});

test('failed: coral, with an outline', () => {
  const v = view({ value: '3', line: '1 failed', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_FAILED', atMs: PC });
  assert.equal(v.tone, 'failed');
  assert.equal(v.outline, 'failed');
});

test('running: the ordinary look (no tone colour, no outline), and a meter', () => {
  const v = view({ value: '0.3.0', line: 'Building, 2 of 5', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_RUNNING', meter: 0.4, atMs: PC });
  assert.equal(v.tone, 'running');
  assert.equal(v.outline, '');
  assert.equal(v.meter, 0.4);
});

test('later: soft, no outline', () => {
  const v = view({ value: 'Not yet', line: '', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_LATER', atMs: PC });
  assert.equal(v.tone, 'later');
  assert.equal(v.outline, '');
});

test('no tone: everything stays as it is today, and a warning is amber', () => {
  assert.equal(view({ value: '2', line: '2 open', kind: 'INFO_KIND_OK', atMs: PC }).tone, '');
  const warned = view({ value: '94%', line: 'Almost full', warn: true, kind: 'INFO_KIND_OK', atMs: PC });
  assert.equal(warned.tone, 'waits', 'warn is amber without a tone');
  assert.equal(warned.outline, 'waits');
  assert.equal(view({ value: '2', line: '', kind: 'INFO_KIND_OK', tone: 'INFO_TONE_GOOD', warn: true, atMs: PC }).tone, 'good', 'a tone wins over warn');
});

test('the tone of an out of date or unanswered reading is not shown: its words are dimmed instead', () => {
  const old = view({ value: '3', line: 'From 14:02', kind: 'INFO_KIND_OLD', tone: 'INFO_TONE_FAILED', atMs: PC - minutes(90) });
  assert.equal(old.state, 'old');
  assert.equal(old.dim, true);
  assert.equal(old.outline, '');
  const none = view({ value: '', line: 'Last try 14:05', kind: 'INFO_KIND_NO_ANSWER', atMs: PC });
  assert.equal(none.state, 'none');
  assert.equal(none.dim, true);
});

test('a reading with no value of its own is left out, and its line stays', () => {
  const v = view({ value: '', line: 'Sign in on the PC', kind: 'INFO_KIND_NO_ANSWER', atMs: PC });
  assert.equal(v.value, '');
  assert.equal(v.line, 'Sign in on the PC');
});

test('no answer with no words says No answer', () => {
  assert.equal(view({ value: '', line: '', kind: 'INFO_KIND_NO_ANSWER', atMs: PC }).value, 'No answer');
});

test('"Off on this device" comes with nothing of the reading: no value, no rows, no tone, the name dimmed', () => {
  const v = view({ value: '', line: 'Off on this device', kind: 'INFO_KIND_OLD', tone: 'INFO_TONE_FAILED', rows: [{ title: 'owner/x', line: 'x', tone: 'INFO_TONE_FAILED' }], rowsTitle: 'Pull requests', opens: true, atMs: 0 });
  assert.equal(v.state, 'off');
  assert.equal(v.value, '');
  assert.equal(v.line, 'Off on this device');
  assert.equal(v.dim, true);
  assert.deepEqual(v.rows, []);
  assert.equal(v.opens, false);
  assert.equal(v.tone, '');
});

test('no reading yet: a dash and "No value yet"', () => {
  const v = view(undefined);
  assert.equal(v.state, 'empty');
  assert.equal(v.value, '—');
  assert.equal(v.line, 'No value yet');
});

test('rows: their titles, lines and tones; at most ten, and a row with an unknown tone is plain', () => {
  const rows = Array.from({ length: 12 }, (_, i) => ({ title: `owner/x #${i}`, line: 'Checks pass', tone: 'INFO_TONE_GOOD' }));
  const v = view({ value: '12', line: '', kind: 'INFO_KIND_OK', rows, rowsTitle: 'Pull requests', rowsHint: 'Tap to open', opens: true, atMs: PC });
  assert.equal(v.rows.length, 10);
  assert.deepEqual(v.rows[0], { title: 'owner/x #0', line: 'Checks pass', tone: 'good' });
  assert.equal(v.rowsTitle, 'Pull requests');
  assert.equal(v.rowsHint, 'Tap to open');
  assert.equal(v.opens, true);
  assert.equal(view({ value: '1', line: '', kind: 'INFO_KIND_OK', rows: [{ title: 'a', line: 'b', tone: 'INFO_TONE_SOMETHING_NEW' }], atMs: PC }).rows[0].tone, '');
});

test('no rows: nothing opens, even when the PC says it can', () => {
  const v = view({ value: '2', line: '', kind: 'INFO_KIND_OK', opens: true, atMs: PC });
  assert.deepEqual(v.rows, []);
  assert.equal(v.opens, false);
});

test('the title of the rows is the tile name when the PC sends none', () => {
  const v = view({ value: '1', line: '', kind: 'INFO_KIND_OK', rows: [{ title: 'a', line: 'b' }], atMs: PC });
  assert.equal(v.rowsTitle, 'Pull requests');
  assert.equal(v.rowsHint, '');
});

test('an older PC: no tone, no rows, no can-open flag: the tile shows the reading as before', () => {
  const v = view({ value: '3', line: '1 failed', kind: 'INFO_KIND_OK', atMs: PC });
  assert.equal(v.state, 'ok');
  assert.equal(v.tone, '');
  assert.equal(v.outline, '');
  assert.deepEqual(v.rows, []);
  assert.equal(v.opens, false);
  assert.equal(v.value, '3');
  assert.equal(v.line, '1 failed');
});

test('a line that says how long ago counts on, also while it reads the same: the tile is painted again', () => {
  const same = view({ value: '1', line: 'From 2 min ago', kind: 'INFO_KIND_OK', atMs: PC - minutes(2) });
  assert.equal(same.line, 'From 2 min ago');
  assert.equal(same.tick, true);
  assert.equal(view({ value: '1', line: '1 failed', kind: 'INFO_KIND_OK', atMs: PC }).tick, false, 'a line with no time does not count on');
});

test('a line that says how long ago counts on, and the tile counts on with it', () => {
  const v = view({ value: '1', line: 'From 2 min ago', kind: 'INFO_KIND_OK', atMs: PC - minutes(2) }, { pcNow: PC + minutes(3) });
  assert.equal(v.line, 'From 5 min ago');
  assert.equal(v.tick, true);
});

test('the meter is kept between 0 and 1, and not set when the PC sends none', () => {
  assert.equal(view({ value: '1', line: '', kind: 'INFO_KIND_OK', meter: 1.7, atMs: PC }).meter, 1);
  assert.equal(view({ value: '1', line: '', kind: 'INFO_KIND_OK', atMs: PC }).meter, null);
});

test('the view keeps the tile\'s name and picture, and says when the PC is away', () => {
  const v = connectionView({ name: 'drawer-shop', picture: 'rocket-launch', info: undefined, pcNow: PC, nowMs: PC, online: false });
  assert.equal(v.name, 'drawer-shop');
  assert.equal(v.picture, 'rocket-launch');
  assert.equal(v.offline, true);
});

test('a row\'s picture and class for each tone, a plain one for none', () => {
  assert.deepEqual(rowLookOf('good'), { icon: 'check-circle', cls: 'ok' });
  assert.deepEqual(rowLookOf('waits'), { icon: 'hand-palm', cls: 'wait' });
  assert.deepEqual(rowLookOf('failed'), { icon: 'warning', cls: 'bad' });
  assert.deepEqual(rowLookOf('running'), { icon: 'arrow-clockwise', cls: 'run' });
  assert.deepEqual(rowLookOf('later'), { icon: 'dots-three', cls: 'todo' });
  assert.deepEqual(rowLookOf(''), { icon: 'dots-three', cls: '' });
});

test('a tile is named in an alert when its words are in the alert\'s words, whole words only', () => {
  assert.equal(namedIn('drawer-shop', 'drawer-shop 0.3.0'), true);
  assert.equal(namedIn('Drawer-Shop', 'drawer-shop 0.3.0'), true, 'case does not count');
  assert.equal(namedIn('shop', 'drawer-shop 0.3.0'), false, 'not a part of a word');
  assert.equal(namedIn('drawer-shop', '0.3.0'), false, 'the alert names no project: no tile is certain');
  assert.equal(namedIn('', 'anything'), false);
});

test('a connection line that only repeats its name is left out', () => {
  const same = connectionView({ name: 'CI', info: { value: 'Failed: Page tests', line: 'CI', atMs: 0 } });
  assert.equal(same.line, '');
  const other = connectionView({ name: 'CI', info: { value: 'Running', line: '', atMs: 0 } });
  assert.equal(other.line, '');
  const kept = connectionView({ name: 'drawer-shop', info: { value: '0.3.0', line: 'Building, 2 of 5', atMs: 0 } });
  assert.equal(kept.line, 'Building, 2 of 5');
});
