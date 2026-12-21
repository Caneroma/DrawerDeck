import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  mediaScreenFor, listedPlayers, playerRowFor, resolvedActivePlayerId, playerStateLabel, isPlaying, titleText,
  isNewMediaSnapshot,
  MEDIA_UNAVAILABLE_DEFAULT,
} from '../../public/js/pages/media-state.js';

const PLAYER = (id, name, state = 'PLAYBACK_STATE_PLAYING') => ({ id, name, state });
const TRACK = { available: true, unavailableReason: '', title: 'Night Drive', artist: '', album: '', players: [PLAYER('spotify', 'Spotify')], activePlayerId: 'spotify', state: 'PLAYBACK_STATE_PLAYING' };

test('no snapshot yet is the loading screen', () => {
  assert.deepEqual(mediaScreenFor(null), { kind: 'loading' });
});

test('a host that cannot read media shows its reason, or the default text', () => {
  assert.deepEqual(mediaScreenFor({ ...TRACK, available: false, unavailableReason: 'No media service' }), { kind: 'unavailable', reason: 'No media service' });
  assert.deepEqual(mediaScreenFor({ ...TRACK, available: false, unavailableReason: '  ' }), { kind: 'unavailable', reason: MEDIA_UNAVAILABLE_DEFAULT });
});

test('a source with no title is nothing playing, and no source is listed for it', () => {
  // The bug this guards: a browser source with no media running used to show as a player.
  const idle = { ...TRACK, title: '', players: [PLAYER('chrome', 'Chrome', 'PLAYBACK_STATE_STOPPED')], activePlayerId: 'chrome' };
  assert.deepEqual(mediaScreenFor(idle), { kind: 'nothing' });
  assert.deepEqual(listedPlayers(idle), []);
  assert.equal(playerRowFor(idle).kind, 'none');
});

test('a title with no players is nothing playing, as the Android page shows it', () => {
  assert.deepEqual(mediaScreenFor({ ...TRACK, players: [] }), { kind: 'nothing' });
});

test('players without a name are never listed', () => {
  const media = { ...TRACK, players: [PLAYER('a', ''), PLAYER('b', '   '), PLAYER('spotify', 'Spotify')] };
  assert.deepEqual(listedPlayers(media).map((p) => p.id), ['spotify']);
});

test('one listed source shows its name as text, and several show a dropdown', () => {
  assert.deepEqual(playerRowFor(TRACK), { kind: 'text', label: 'Spotify' });
  const several = { ...TRACK, players: [PLAYER('spotify', 'Spotify'), PLAYER('browser', 'Browser', 'PLAYBACK_STATE_PAUSED')] };
  const row = playerRowFor(several);
  assert.equal(row.kind, 'dropdown');
  assert.deepEqual(row.entries.map((e) => [e.id, e.label, e.selected]), [['spotify', 'Spotify', true], ['browser', 'Browser', false]]);
});

test('the shown player is the host active id when listed, otherwise the first', () => {
  const players = [PLAYER('a', 'A'), PLAYER('b', 'B')];
  assert.equal(resolvedActivePlayerId(players, 'b'), 'b');
  assert.equal(resolvedActivePlayerId(players, 'zz'), 'a');
  assert.equal(resolvedActivePlayerId([], 'a'), null);
});

test('a blank title reads as Unknown title, and playing is read from the snapshot', () => {
  assert.equal(titleText(' '), 'Unknown title');
  assert.equal(titleText('Song'), 'Song');
  assert.equal(isPlaying(TRACK), true);
  assert.equal(isPlaying(null), false);
  assert.equal(playerStateLabel('PLAYBACK_STATE_PAUSED'), 'Paused');
  assert.equal(playerStateLabel('PLAYBACK_STATE_UNSPECIFIED'), 'Stopped');
});

test('an empty store is not a new snapshot, so the page does not loop before media arrives', () => {
  assert.equal(isNewMediaSnapshot(null, null, null, null), false);
  assert.equal(isNewMediaSnapshot(undefined, undefined, null, null), true);
});

test('a snapshot is new when its media object or its arrival time differs from the last one', () => {
  const media = { title: 'Track' };
  assert.equal(isNewMediaSnapshot(media, 100, null, null), true);
  assert.equal(isNewMediaSnapshot(media, 100, media, 100), false);
  assert.equal(isNewMediaSnapshot(media, 200, media, 100), true);
  assert.equal(isNewMediaSnapshot({ title: 'Track' }, 100, media, 100), true);
  assert.equal(isNewMediaSnapshot(null, null, media, 100), true);
});
