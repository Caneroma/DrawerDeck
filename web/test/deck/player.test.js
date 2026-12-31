import { test, mock } from 'node:test';
import assert from 'node:assert/strict';
import { createPlayer } from '../../public/js/deck/player.js';

// A store with the same calls as store.js; tests move the PC's news by setting a new media object.
function fakeStore(state) {
  const s = { ...state };
  const log = [];
  const mediaLog = [];
  return {
    log,
    mediaLog,
    getState: () => s,
    set: (patch) => Object.assign(s, patch),
    mediaControl: (request) => { log.push(['media', request.action]); mediaLog.push({ ...request }); return Promise.resolve({ ok: true }); },
    setVolume: (percent) => { log.push(['volume', percent]); return Promise.resolve({ ok: true }); },
    setMute: (flag) => { log.push(['mute', flag]); return Promise.resolve({ ok: true }); },
  };
}

const media = (over = {}) => ({
  available: true, unavailableReason: '', title: 'Night Drive', artist: 'DrawerDeck', artworkId: '',
  state: 'PLAYBACK_STATE_PLAYING', players: [{ id: 'spotify', name: 'Spotify', state: 'PLAYBACK_STATE_PLAYING' }],
  canControl: true, canNext: true, canPrevious: true, volume: 0.5, muted: false, ...over,
});

// A player on a fake clock; the timers of the volume are mocked too.
function setup(state = {}) {
  let t = 1000;
  const store = fakeStore({ connection: 'ready', layout: null, media: media(), ...state });
  const player = createPlayer({ store, now: () => t });
  return { store, player, clock: { now: () => t, advance: (ms) => { t += ms; mock.timers.tick(ms); } } };
}

test('view: a track that plays shows its title, artist and all three buttons', () => {
  const { player } = setup();
  const v = player.view();
  assert.equal(v.kind, 'track');
  assert.equal(v.title, 'Night Drive');
  assert.equal(v.artist, 'DrawerDeck');
  assert.equal(v.playing, true);
  assert.deepEqual(v.can, { play: true, previous: true, next: true, seek: false, skip: false, shuffle: false, repeat: false });
  assert.equal(v.volume, 0.5);
  assert.equal(v.muted, false);
  assert.equal(v.artworkId, '');
});

test('view: nothing playing says so, the buttons cannot be pressed, and the volume still works', () => {
  const { player, store } = setup({ media: media({ title: '', players: [] }) });
  const v = player.view();
  assert.equal(v.title, 'Nothing playing');
  assert.equal(v.artist, '');
  assert.deepEqual(v.can, { play: false, previous: false, next: false, seek: false, skip: false, shuffle: false, repeat: false });
  player.setVolume(0.25);
  assert.deepEqual(store.log, [['volume', 25]]);
});

test('view: hidden when the PC has no media and no volume, or when the page is off on the PC', () => {
  assert.equal(setup({ media: media({ available: false, volume: undefined }) }).player.view().shown, false);
  assert.equal(setup({ media: media({ available: false }) }).player.view().shown, true);
  const off = [{ id: 'media', enabled: false }, { id: 'usage', enabled: true }];
  assert.equal(setup({ layout: off }).player.view().shown, false);
});

test('playPause: sends the opposite of what shows, and shows it at once until the PC says something new', () => {
  const { player, store } = setup();
  player.playPause();
  assert.deepEqual(store.log, [['media', 'MEDIA_ACTION_PAUSE']]);
  assert.equal(player.view().playing, false);
  store.set({ media: media({ state: 'PLAYBACK_STATE_PAUSED' }) });
  assert.equal(player.view().playing, false);
  store.set({ media: media({ state: 'PLAYBACK_STATE_PLAYING' }) });
  assert.equal(player.view().playing, true);
});

test('playPause, previous and next do nothing when the button cannot be pressed', () => {
  const { player, store } = setup({ media: media({ title: '', players: [] }) });
  player.playPause(); player.previous(); player.next();
  assert.deepEqual(store.log, []);
});

test('previous and next send their action when the PC allows them', () => {
  const { player, store } = setup({ media: media({ canPrevious: false }) });
  player.previous(); player.next();
  assert.deepEqual(store.log, [['media', 'MEDIA_ACTION_NEXT']]);
});

test('toggleMute: shows the new state at once, and the PC news takes over after the hold', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup();
    player.toggleMute();
    assert.deepEqual(store.log, [['mute', true]]);
    assert.equal(player.view().muted, true);
    clock.advance(700);
    store.set({ media: media({ muted: false }) });
    assert.equal(player.view().muted, false);
  } finally { mock.timers.reset(); }
});

test('setVolume: sends the percent at once and shows it', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store } = setup();
    player.setVolume(0.8);
    assert.deepEqual(store.log, [['volume', 80]]);
    assert.equal(player.view().volume, 0.8);
  } finally { mock.timers.reset(); }
});

test('setVolume: at most 15 sends a second, and the last value is always sent', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup();
    player.setVolume(0.1);                  // sent at once
    player.setVolume(0.2);                  // too soon: waits for the rest of the 66 ms
    player.setVolume(0.3);
    player.setVolume(0.4);
    assert.deepEqual(store.log.map((e) => e[1]), [10]);
    clock.advance(70);
    assert.deepEqual(store.log.map((e) => e[1]), [10, 40]);
  } finally { mock.timers.reset(); }
});

test('setVolume: while it moves and for 600 ms after, news from the PC do not move it back', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup();
    player.setVolume(0.8);
    clock.advance(300);
    store.set({ media: media({ volume: 0.2 }) });
    assert.equal(player.view().volume, 0.8);
    clock.advance(700);
    store.set({ media: media({ volume: 0.3 }) });
    assert.equal(player.view().volume, 0.3);
  } finally { mock.timers.reset(); }
});

test('setVolume: moving while muted sends unmute once, and the volume works', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup({ media: media({ muted: true }) });
    player.setVolume(0.3);
    clock.advance(100);
    player.setVolume(0.4);
    assert.deepEqual(store.log.filter((e) => e[0] === 'mute'), [['mute', false]]);
    assert.equal(player.view().muted, false);
  } finally { mock.timers.reset(); }
});

test('nothing is sent while the PC is away', () => {
  const { player, store } = setup({ connection: 'offline' });
  player.playPause(); player.toggleMute(); player.setVolume(0.5);
  assert.deepEqual(store.log, []);
  assert.deepEqual(player.view().can, { play: false, previous: false, next: false, seek: false, skip: false, shuffle: false, repeat: false });
});

test('playPause: a snapshot sent before the PC applied the press does not undo it for 600 ms', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup();
    player.playPause();                                             // shows paused at once
    clock.advance(100);
    store.set({ media: media({ state: 'PLAYBACK_STATE_PLAYING' }) }); // the old news, still playing
    assert.equal(player.view().playing, false);
    clock.advance(600);
    store.set({ media: media({ state: 'PLAYBACK_STATE_PLAYING' }) }); // after the hold, news is news
    assert.equal(player.view().playing, true);
  } finally { mock.timers.reset(); }
});

test('toggleMute: an older snapshot does not undo the press within 600 ms, a matching one ends it', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup();
    player.toggleMute();                                            // muted at once
    clock.advance(100);
    store.set({ media: media({ muted: false }) });                  // old news
    assert.equal(player.view().muted, true);
    store.set({ media: media({ muted: true }) });                   // the PC agrees: the press is now the PC's state
    clock.advance(700);
    store.set({ media: media({ muted: false }) });
    assert.equal(player.view().muted, false);
  } finally { mock.timers.reset(); }
});

// the store forgets a stream nobody watches; the Deck keeps the last song and gives it to the player
test('no news yet: the last song stays', () => {
  const store = fakeStore({ connection: 'ready', layout: null, media: null });
  const last = media({ artworkId: 'cover-1' });
  const v = createPlayer({ store, media: () => last }).view();
  assert.equal(v.title, 'Night Drive');
  assert.equal(v.volume, 0.5);
  assert.equal(v.artworkId, 'cover-1');
});

// --- the music page's rules: what it shows and what its buttons send

const full = (over = {}) => media({
  durationMs: 215000, positionMs: 61000, canSeek: true, canShuffle: true, canRepeat: true,
  shuffle: false, repeat: 'REPEAT_MODE_OFF', activePlayerId: 'spotify', ...over,
});
const two = [{ id: 'spotify', name: 'Spotify', state: 'PLAYBACK_STATE_PLAYING' }, { id: 'vlc', name: 'VLC media player', state: 'PLAYBACK_STATE_PAUSED' }];

test('kind: a track, nothing, a PC that cannot report, or still loading', () => {
  assert.equal(setup().player.view().kind, 'track');
  assert.equal(setup({ media: media({ title: '', players: [] }) }).player.view().kind, 'nothing');
  const cannot = setup({ media: media({ available: false, unavailableReason: 'No media app here.' }) }).player.view();
  assert.equal(cannot.kind, 'cannot');
  assert.equal(cannot.reason, 'No media app here.');
  assert.equal(setup({ media: null }).player.view().kind, 'loading');
});

test('players: only the listed ones, with Playing or Paused, the chosen one, and a picture', () => {
  const { player } = setup({ media: full({ players: [...two, { id: 'x', name: '  ', state: 'PLAYBACK_STATE_PLAYING' }] }) });
  const v = player.view();
  assert.deepEqual(v.players, [
    { id: 'spotify', name: 'Spotify', note: 'Playing', chosen: true, icon: 'music-notes' },
    { id: 'vlc', name: 'VLC media player', note: 'Paused', chosen: false, icon: 'video-camera' },
  ]);
  assert.equal(v.player, 'Spotify');
  assert.equal(v.icon, 'music-notes');
});

test('icon: a browser is a globe, a video program a camera, anything else the notes', () => {
  const pictureOf = (name) => setup({ media: full({ players: [{ id: 'a', name, state: 'PLAYBACK_STATE_PLAYING' }] }) }).player.view().players[0].icon;
  assert.equal(pictureOf('Mozilla Firefox'), 'globe');
  assert.equal(pictureOf('Brave'), 'globe');
  assert.equal(pictureOf('Kodi'), 'video-camera');
  assert.equal(pictureOf('Spotify'), 'music-notes');
});

test('choose: sends the player at once, shows it until the PC says which one is chosen', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup({ media: full({ players: two }) });
    player.choose('vlc');
    assert.deepEqual(store.log, [['media', 'MEDIA_ACTION_SELECT_PLAYER']]);
    assert.equal(player.view().player, 'VLC media player');
    store.set({ media: full({ players: two, activePlayerId: 'spotify' }) });   // old news
    assert.equal(player.view().player, 'VLC media player');
    clock.advance(700);
    store.set({ media: full({ players: two, activePlayerId: 'spotify' }) });
    assert.equal(player.view().player, 'Spotify');
  } finally { mock.timers.reset(); }
});

test('duration and position: a known length gives the time; playing adds the time since the snapshot', () => {
  let t = 10000;
  const store = fakeStore({ connection: 'ready', layout: null, media: full() });
  const player = createPlayer({ store, now: () => t, mediaAt: () => 10000 });
  assert.equal(player.view().duration, 215000);
  assert.equal(player.view().position, 61000);
  t = 12000;
  assert.equal(player.view().position, 63000);
  store.set({ media: full({ state: 'PLAYBACK_STATE_PAUSED' }) });
  assert.equal(player.view().position, 61000);
});

test('can.seek needs a known length; can.skip only needs the PC to allow seeking', () => {
  const unknown = setup({ media: full({ durationMs: 0 }) }).player.view().can;
  assert.equal(unknown.skip, true);
  assert.equal(unknown.seek, false);
  assert.equal(setup({ media: full({ canSeek: false }) }).player.view().can.skip, false);
  assert.equal(setup({ connection: 'offline', media: full() }).player.view().can.seek, false);
});

test('seekTo: sends the position and shows it until the PC reports about the same place', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup({ media: full() });
    player.seekTo(120000);
    assert.deepEqual(store.log.at(-1), ['media', 'MEDIA_ACTION_SEEK_TO']);
    assert.equal(player.view().position, 120000);
    clock.advance(200);
    store.set({ media: full({ positionMs: 61000 }) });     // old news: the place before the seek
    assert.equal(player.view().position, 120000);
    store.set({ media: full({ positionMs: 120100 }) });    // the PC has it
    assert.equal(player.view().position, 120100);
  } finally { mock.timers.reset(); }
});

test('seekTo: a place beyond the length or below zero is kept inside, and an unknown length cannot be moved', () => {
  const { player, store } = setup({ media: full() });
  player.seekTo(999999999);
  assert.equal(player.view().position, 215000);
  const none = setup({ media: full({ durationMs: 0 }) });
  none.player.seekTo(5000);
  assert.deepEqual(none.store.log, []);
});

test('skip: ten seconds back and forward, never past the start', () => {
  const { player, store } = setup({ media: full({ positionMs: 4000 }) });
  player.skip(-10000);
  assert.equal(player.view().position, 0);
  assert.deepEqual(store.log.at(-1), ['media', 'MEDIA_ACTION_SEEK_BY']);
});

test('sides: the outer buttons are shuffle and repeat, or ten seconds back and forward for a player that can seek and cannot shuffle, or a wide picture', () => {
  const sides = (over, wide) => setup({ media: full(over) }).player.view({ wide }).sides;
  assert.equal(sides({}, false), 'music');
  assert.equal(sides({ canShuffle: false, canRepeat: false }, false), 'skip');
  assert.equal(sides({ canShuffle: false, canRepeat: false, canSeek: false }, false), 'music');
  assert.equal(sides({}, true), 'skip');
  // a YouTube tab: seek yes, shuffle no, repeat yes; repeat alone does not bring shuffle and repeat back
  assert.equal(sides({ canShuffle: false, canRepeat: true }, false), 'skip');
  assert.equal(sides({ canShuffle: true, canRepeat: false }, false), 'music');
  assert.equal(sides({ canShuffle: false, canRepeat: true, canSeek: false }, false), 'music');
});

test('toggleShuffle and toggleRepeat: shuffle flips; repeat goes off to all, and all or track to off', () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  try {
    const { player, store, clock } = setup({ media: full() });
    player.toggleShuffle();
    assert.deepEqual(store.log.at(-1), ['media', 'MEDIA_ACTION_SET_SHUFFLE']);
    assert.equal(player.view().shuffle, true);
    player.toggleRepeat();
    assert.equal(player.view().repeat, true);
    assert.deepEqual(store.mediaLog.at(-1), { action: 'MEDIA_ACTION_SET_REPEAT', repeat: 'REPEAT_MODE_ALL' });
    clock.advance(700);
    store.set({ media: full({ repeat: 'REPEAT_MODE_TRACK' }) });
    player.toggleRepeat();
    assert.deepEqual(store.mediaLog.at(-1), { action: 'MEDIA_ACTION_SET_REPEAT', repeat: 'REPEAT_MODE_OFF' });
  } finally { mock.timers.reset(); }
});

test('a place that was set belongs to its song: another title, picture, length or player drops it', () => {
  for (const change of [{ title: 'Two' }, { artworkId: 'other' }, { durationMs: 90000 }, { activePlayerId: 'vlc' }]) {
    const { player, store } = setup({ media: full({ players: two }) });
    player.seekTo(150000);
    store.set({ media: full({ players: two, positionMs: 1000, ...change }) });
    assert.equal(player.view().position, 1000, Object.keys(change)[0]);
  }
});

test('song: the same while the same thing plays, another for another title, picture, length or player', () => {
  const { player, store } = setup({ media: full() });
  const first = player.view().song;
  store.set({ media: full({ positionMs: 99000, state: 'PLAYBACK_STATE_PAUSED' }) });
  assert.equal(player.view().song, first);
  for (const change of [{ title: 'Two' }, { artworkId: 'other' }, { durationMs: 90000 }, { activePlayerId: 'vlc' }]) {
    store.set({ media: full(change) });
    assert.notEqual(player.view().song, first, Object.keys(change)[0]);
  }
});

test('play, shuffle and repeat that were pressed do not go over to another player', () => {
  const { player, store } = setup({ media: full({ players: two }) });
  player.playPause(); player.toggleShuffle(); player.toggleRepeat();
  store.set({ media: full({ players: two, activePlayerId: 'vlc' }) });   // within the hold, and it plays
  const v = player.view();
  assert.equal(v.playing, true);
  assert.equal(v.shuffle, false);
  assert.equal(v.repeat, false);
});

test('the place stands still from the moment nobody listens any more', () => {
  let t = 10000, end = null;
  const store = fakeStore({ connection: 'ready', layout: null, media: full() });
  const player = createPlayer({ store, now: () => t, mediaAt: () => 10000, mediaEnd: () => end });
  t = 12000;
  assert.equal(player.view().position, 63000);
  end = 12000;
  t = 60000;
  assert.equal(player.view().position, 63000);
  end = null;                                  // news again: the time counts
  assert.equal(player.view().position, 111000);
});

// --- the Music page without music: nothing, cannot, loading and a track

const notPlaying = (over = {}) => media({ title: '', players: [], ...over });

test('kind: a PC that refuses the media stream while connected is cannot, and gives no reason of its own', () => {
  const v = setup({ watchErrors: { media: 'Not allowed' } }).player.view();
  assert.equal(v.kind, 'cannot');
  assert.equal(v.reason, '');
  assert.equal(setup({ connection: 'offline', media: null, watchErrors: { media: 'Not allowed' } }).player.view().kind, 'loading');
});

test('title: empty while loading, Nothing playing for the others but a track', () => {
  assert.equal(setup({ media: null }).player.view().title, '');
  assert.equal(setup({ media: notPlaying() }).player.view().title, 'Nothing playing');
  assert.equal(setup({ media: media({ available: false }) }).player.view().title, 'Nothing playing');
});

test('nothing: no action goes to the PC, but the volume and mute do', () => {
  const a = setup({ media: notPlaying() });
  a.player.playPause(); a.player.previous(); a.player.next(); a.player.toggleShuffle(); a.player.toggleRepeat();
  a.player.seekTo(1000); a.player.skip(-10000); a.player.choose('spotify');
  assert.deepEqual(a.store.log, []);
  a.player.setVolume(0.3);
  assert.deepEqual(a.store.log, [['volume', 30]]);
  const b = setup({ media: notPlaying() });
  b.player.toggleMute();
  assert.deepEqual(b.store.log, [['mute', true]]);
});

test('cannot, refused and loading: no action goes to the PC at all', () => {
  const states = [
    { media: media({ available: false, unavailableReason: 'No media app here.' }) },
    { media: null },
    { watchErrors: { media: 'Not allowed' } },
  ];
  for (const state of states) {
    const { player, store } = setup(state);
    player.playPause(); player.previous(); player.next(); player.toggleShuffle(); player.toggleRepeat();
    player.seekTo(1000); player.skip(-10000); player.choose('spotify');
    player.setVolume(0.5); player.toggleMute();
    assert.deepEqual(store.log, [], JSON.stringify(state));
  }
});

test('can: every button is off in nothing, cannot and loading, even when the PC would allow it in a track', () => {
  const allowed = full({ title: '', players: two });
  const states = [{ media: allowed }, { media: { ...full(), available: false } }, { media: full(), watchErrors: { media: 'Not allowed' } }, { media: null }];
  for (const state of states) {
    const v = setup(state).player.view();
    if (v.kind !== 'track') assert.deepEqual(Object.values(v.can), [false, false, false, false, false, false, false], v.kind);
  }
  assert.equal(setup({ media: full(), watchErrors: { media: 'Not allowed' } }).player.view().can.play, false);
});

// ---- a card for each source
const source = (id, over = {}) => ({
  id, name: id, app: '', state: 'PLAYBACK_STATE_PAUSED', title: `${id} title`, artist: `${id} artist`, artworkId: `art-${id}`, logoId: `logo-${id}`,
  positionMs: 5000, durationMs: 60000, canControl: true, canSeek: true, canNext: true, canPrevious: true,
  canShuffle: false, canRepeat: false, shuffle: false, repeat: 'REPEAT_MODE_OFF', ...over,
});
const twoSources = (over = {}) => {
  const sources = [source('spotify', { state: 'PLAYBACK_STATE_PLAYING', canShuffle: true }), source('video', { app: 'Firefox', canNext: false })];
  return media({ ...sources[0], players: sources.map(({ id, name, state }) => ({ id, name, state })), activePlayerId: 'spotify', sources, ...over });
};

test('sources: a card for each, with its own words, state, sides and what can be pressed', () => {
  const { player } = setup({ media: twoSources() });
  const [a, b] = player.sources();
  assert.deepEqual([a.id, a.chosen, a.playing, a.title, a.sides, a.can.next, a.logoId], ['spotify', true, true, 'spotify title', 'music', true, 'logo-spotify']);
  assert.deepEqual([b.id, b.chosen, b.playing, b.title, b.app, b.sides, b.can.next, b.position], ['video', false, false, 'video title', 'Firefox', 'skip', false, 5000]);
  assert.equal(player.sources({ wide: () => true })[0].sides, 'skip');
});

test('sources: an older PC without them gives one card from the top fields; nothing playing gives none', () => {
  const [only, ...more] = setup().player.sources();
  assert.deepEqual([only.id, only.name, only.title, only.chosen, only.logoId, more.length], ['spotify', 'Spotify', 'Night Drive', true, '', 0]);
  assert.deepEqual(setup({ media: media({ title: '', players: [] }) }).player.sources(), []);
});

test('sources: one without a title or a name has no card', () => {
  const m = twoSources();
  m.sources = [...m.sources, source('idle', { title: '' }), source('nameless', { name: ' ' })];
  assert.deepEqual(setup({ media: m }).player.sources().map((c) => c.id), ['spotify', 'video']);
});

test('choose: the chosen card is in front at once, and the next press is made on it', () => {
  const { player, store } = setup({ media: twoSources() });
  player.playPause();                       // on spotify: shows paused until the PC says so
  player.choose('video');
  const v = player.view();
  assert.deepEqual([v.title, v.playing, v.artworkId], ['video title', false, 'art-video']);
  assert.deepEqual(player.sources().map((c) => c.chosen), [false, true]);
  player.playPause();
  assert.deepEqual(store.mediaLog.map((r) => r.action), ['MEDIA_ACTION_PAUSE', 'MEDIA_ACTION_SELECT_PLAYER', 'MEDIA_ACTION_PLAY']);
  assert.equal(player.view().playing, true);
  // a snapshot from before the PC applied the choice does not take it back
  store.set({ media: twoSources() });
  assert.deepEqual([player.view().title, player.view().playing], ['video title', true]);
});

test('choose: refused or not answered, the card the PC names is in front again', async () => {
  const { player, store } = setup({ media: twoSources() });
  store.mediaControl = () => Promise.resolve({ ok: false });
  const sent = player.choose('video');
  assert.equal(player.view().title, 'video title');
  await sent;
  assert.equal(player.view().title, 'spotify title');
  assert.deepEqual(player.sources().map((c) => c.chosen), [true, false]);
});
