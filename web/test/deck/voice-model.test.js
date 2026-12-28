// The Voice tile's rules (deck/voice-model.js): what each state of the PC's Discord shows, the faces, the time, the join buttons and
// the sheet's servers. Invented names only.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { voiceView, voiceStatusOf, serversOf, colourOfName, initialOf, whoLineOf, VOICE_COLOURS } from '../../public/js/deck/voice-model.js';
import { discordWordsOf } from '../../public/js/deck/alert-words.js';
import { talkingPeople, voiceOf, voiceState, DISCORD_KEYS } from '../../public/js/core/mock-voice.js';

const people = (...names) => names.map((name, i) => ({ name, talks: i === 0, muted: false, me: false }));
const inGaming = (n = 3, extra = {}) => ({
  state: 'VOICE_STATE_IN_CHANNEL', channel: 'Gaming', server: 'Night Owls', sinceMs: 1_000_000, people: people(...Array.from({ length: n }, (_, i) => `P${i}`)),
  muted: false, deafened: false, channels: [{ id: 'g', name: 'Gaming', server: 'Night Owls', inside: n, here: true }, { id: 'w', name: 'Work', server: 'Studio Crew', inside: 2, here: false }], ...extra,
});

test('each state of the PC\'s Discord has its words and its dim', () => {
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_CLOSED' } }).title, 'Discord is closed');
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_NOT_CONNECTED' } }).title, 'Connect Discord on the PC');
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_LOOKING' } }).title, 'Looking for Discord');
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_ALONE', channels: [] } }).title, 'Not in a voice channel');
  for (const s of ['closed', 'notconn', 'looking']) assert.equal(voiceStatusOf({ state: { closed: 1, notconn: 2, looking: 3 }[s] }) === 'wait', false);
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_CLOSED' } }).off, true);
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_ALONE' } }).off, false);
  assert.equal(voiceView({ voice: null }).status, 'wait', 'nothing known yet');
});

test('in a channel: the name, the server, the time, every face (the tile fits them to its width) and no +N from the model', () => {
  const v = voiceView({ voice: inGaming(9), kind: 'tile', pcNow: 1_000_000 + 754_000 });
  assert.equal(v.title, 'Gaming');
  assert.equal(v.server, 'Night Owls');
  assert.equal(v.time, '12:34');
  assert.equal(v.faces.length, 9);
  assert.equal(v.rest, 0, 'the tile counts its own +N');
  assert.equal(v.faces[0].talks, true);
  const small = voiceView({ voice: inGaming(9), kind: 'small', pcNow: 1_000_000 });
  assert.equal(small.faces.length, 3);
  assert.equal(small.rest, 0, 'a 2 by 1 tile has no +N');
  assert.equal(small.server, '');
  assert.equal(voiceView({ voice: inGaming(5), kind: 'side' }).subline, 'Night Owls, 5 inside');
});

test('mute and deafen show what Discord has; leave is there only in a channel; joins only with none', () => {
  const muted = voiceView({ voice: inGaming(2, { muted: true, deafened: true }) });
  assert.deepEqual([muted.mute.word, muted.mute.colour, muted.mute.lit], ['Muted', 'coral', false]);
  assert.deepEqual([muted.deaf.word, muted.deaf.colour], ['Deafened', 'coral']);
  const open = voiceView({ voice: inGaming(2) });
  assert.deepEqual([open.mute.word, open.deaf.word], ['Mic on', 'Sound on'], 'open: the words say the mic and the sound are on');
  assert.equal(muted.leave.enabled, true);
  const alone = voiceView({ voice: { state: 'VOICE_STATE_ALONE', channels: [
    { id: 'g', name: 'Gaming', server: 'N', inside: 9, here: false }, { id: 'w', name: 'Work', server: 'S', inside: 2, here: false }, { id: 'l', name: 'Lounge', server: 'N', inside: 4, here: false },
  ] } });
  assert.deepEqual(alone.joins.map((j) => j.name), ['Gaming', 'Work'], 'the first two channels are the last two used');
  assert.equal(alone.leave.enabled, false);
  assert.equal(voiceView({ voice: inGaming(2) }).joins.length, 0);
});

test('a face has one colour and one letter for a name, and the sheet groups the channels by server', () => {
  assert.equal(colourOfName('Sam'), colourOfName('Sam'));
  assert.ok(VOICE_COLOURS.includes(colourOfName('Ana')));
  assert.equal(initialOf('  sam'), 'S');
  assert.equal(initialOf(''), '?');
  // the first letter or digit wins over a sign in front of it; without one, the first character
  assert.equal(initialOf('~Mira'), 'M');
  assert.equal(initialOf('[AFK] Jo'), 'A');
  assert.equal(initialOf('7 Seas'), '7');
  assert.equal(initialOf('!!'), '!');
  const servers = serversOf([
    { id: 'a', name: 'Gaming', server: 'Night Owls', inside: 9, here: true },
    { id: 'b', name: 'Work', server: 'Studio Crew', inside: 0, here: false },
    { id: 'c', name: 'Lounge', server: 'Night Owls', inside: 4, here: false },
  ]);
  assert.deepEqual(servers.map((s) => s.server), ['Night Owls', 'Studio Crew']);
  assert.deepEqual(servers[0].rows.map((r) => r.line), ['You are in', '4 inside']);
  assert.equal(servers[1].rows[0].line, 'Nobody inside');
  assert.equal(whoLineOf([{ name: 'A' }, { name: 'B' }]), 'A and B');
  assert.equal(whoLineOf([1, 2, 3, 4, 5].map((n) => ({ name: `N${n}` }))), 'N1, N2, N3 and 2 more');
});

test('a Discord alert shows the sentence the PC sends as name, as it is', () => {
  assert.equal(discordWordsOf({ name: 'Sam mentioned you', what: 'mentioned' }), 'Sam mentioned you');
  assert.equal(discordWordsOf({ name: 'Message from Alex', what: 'says' }), 'Message from Alex');
  assert.equal(discordWordsOf({ name: 'Sam mentioned you: Are you on tonight?', what: 'mentioned' }), 'Sam mentioned you: Are you on tonight?');
  assert.equal(discordWordsOf({ name: '', what: 'says' }), 'Discord');
});

test('the pretended Discord: the picture has the keys, the presses are the PC\'s, and the talk goes by turns', () => {
  const picture = voiceState('voice', Date.now());
  assert.equal(picture.voice.state, 'VOICE_STATE_IN_CHANNEL');
  assert.equal(picture.macros.macros.find((m) => m.id === 'voice').wide, 4);
  assert.equal(DISCORD_KEYS['dc-mute'], 'mute');
  assert.equal(voiceState('nothing'), null);
  const talked = talkingPeople(voiceOf({ status: 'VOICE_STATE_IN_CHANNEL', channel: 'gaming', sinceMs: 1 }), () => 0);
  assert.equal(talked.people.filter((p) => p.talks).length, 1);
  assert.ok(talked.people.every((p) => !p.muted || !p.talks), 'a muted person does not talk');
});

test('a closed Discord shows the Open Discord key (the whole 2 by 1 tile is that key); no other state shows it', () => {
  assert.equal(voiceView({ voice: voiceOf({ status: 'VOICE_STATE_CLOSED' }), kind: 'tile' }).open, true);
  assert.equal(voiceView({ voice: voiceOf({ status: 'VOICE_STATE_CLOSED' }), kind: 'small' }).open, true);
  for (const status of ['VOICE_STATE_NOT_CONNECTED', 'VOICE_STATE_LOOKING', 'VOICE_STATE_ALONE', 'VOICE_STATE_IN_CHANNEL']) {
    assert.equal(voiceView({ voice: voiceOf({ status }), kind: 'tile' }).open, false, status);
  }
  assert.equal(voiceView({ voice: null, kind: 'tile' }).open, false);
});

test('with "Who is in my channel" off: no count, no faces and no "nobody inside" on any Discord view', () => {
  const voice = inGaming(3, { peopleHidden: true });
  for (const kind of ['tile', 'small', 'side']) {
    const view = voiceView({ voice, kind });
    assert.deepEqual(view.faces, [], kind);
    assert.equal(view.rest, 0, kind);
    assert.equal(view.title, 'Gaming', kind);
    assert.doesNotMatch(view.subline, /\d|inside/, kind);
  }
  assert.equal(voiceView({ voice, kind: 'side' }).subline, 'Night Owls');
  const servers = serversOf(voice.channels, true);
  assert.deepEqual(servers.map((s) => s.server), ['Night Owls', 'Studio Crew']);
  for (const { rows } of servers) for (const row of rows) assert.equal(row.line, '');
  const shown = voiceView({ voice: inGaming(3), kind: 'side' });
  assert.equal(shown.subline, 'Night Owls, 3 inside');
  assert.equal(shown.faces.length, 3);
  assert.equal(serversOf(inGaming(3).channels)[0].rows[0].line, 'You are in');
});

test('a device the PC sends no Voice to shows the button\'s own words in the middle, and no key', () => {
  const view = voiceView({ voice: null, kind: 'tile', note: 'Off on this device' });
  assert.equal(view.title, 'Off on this device');
  assert.equal(view.open, false);
  assert.equal(voiceView({ voice: null, kind: 'small' }).title, '');   // without words it stays an empty frame
});

test('with "Mic and sound" off on the PC: no Mic and no Sound key; with "Join and leave" off: no Leave, no Join, the name opens nothing', () => {
  const micOff = voiceView({ voice: { ...inGaming(2), muteOff: true } });
  assert.equal(micOff.mute.shown, false);
  assert.equal(micOff.deaf.shown, false);
  assert.equal(micOff.leave.shown, true);
  assert.equal(micOff.opens, true);
  const joinOff = voiceView({ voice: { ...inGaming(2), joinOff: true } });
  assert.equal(joinOff.leave.shown, false);
  assert.equal(joinOff.opens, false);
  assert.equal(joinOff.mute.shown, true);
  assert.deepEqual(joinOff.joins, []);
  const alone = voiceView({ voice: { state: 'VOICE_STATE_ALONE', joinOff: true, channels: [{ id: 'w', name: 'Work', here: false }] } });
  assert.deepEqual(alone.joins, [], 'no Join keys while joining is off');
  assert.equal(voiceView({ voice: { state: 'VOICE_STATE_ALONE', channels: [{ id: 'w', name: 'Work' }] } }).joins.length, 1);
  assert.equal(voiceView({ voice: inGaming(2) }).mute.shown, true, 'shown when the switch is on');
});
