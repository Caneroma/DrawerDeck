// The music rules without a screen: what the music bar and the Music page show, what a press does, and how the
// volume is sent. The store is the only thing it talks to. Tested in web/test/deck/player.test.js.
import { mediaCard } from '../core/home-model.js';
import { enabledPages } from '../core/layout.js';
import { mediaScreenFor, isPlaying, listedPlayers, resolvedActivePlayerId } from '../pages/media-state.js';
import { mediaPositionMs } from '../pages/media-format.js';

const SEND_MS = 1000 / 15;   // the volume goes to the PC at most 15 times a second
const HOLD_MS = 600;         // after a press or a move, older news from the PC does not undo it
const SEEK_HOLD_MS = 5000;   // a place the finger set waits this long for the PC to report it
const SEEK_AGREE_MS = 1500;  // the PC's place is the same when it is this close
const NOTHING = 'Nothing playing';
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
// what is playing: a place in it means nothing in anything else
const songOf = (m) => JSON.stringify([m?.title, m?.artworkId, m?.durationMs, m?.activePlayerId]);

// The picture for a source, by its name. A browser is a globe, a video program a camera, anything else the notes.
export function iconFor(name) {
  const n = String(name || '').toLowerCase();
  if (/firefox|chrome|chromium|brave|edge|vivaldi|opera|zen|browser/.test(n)) return 'globe';
  if (/vlc|mpv|celluloid|kodi|video/.test(n)) return 'video-camera';
  return 'music-notes';
}

// The outer two buttons: 10 seconds back and forward when the player can seek and cannot shuffle (a YouTube tab
// can repeat but not shuffle, and skipping is what it needs), or the picture is wide (there is no room for both);
// shuffle and repeat otherwise.
export function sidesFor({ canSeek, canShuffle, wide }) {
  return canSeek && (!canShuffle || wide) ? 'skip' : 'music';
}

const NO_CONTROLS = { previous: false, play: false, next: false };
const repeatOn = (m) => m?.repeat === 'REPEAT_MODE_ALL' || m?.repeat === 'REPEAT_MODE_TRACK';

/**
 * `store` is the app store (or the mock one); `media` gives the latest snapshot, which the Deck keeps
 * while the store has none; `mediaAt` says when that snapshot came on this device, and `mediaEnd` since when
 * nobody listens (null while the PC is heard); `now` is the clock.
 * A press or a move shows at once and stays until the PC sends a new media snapshot. The volume is the one
 * exception: news that arrives while it moves, and for HOLD_MS after, is not shown.
 */
export function createPlayer({
  store,
  media = () => store.getState().media ?? null,
  mediaAt = () => store.getState().mediaReceivedAtMs ?? null,
  mediaEnd = () => null,
  now = () => Date.now(),
}) {
  let pending = {};            // what the finger did, each key undefined when not set
  let pressed = {};            // when each of those was done here
  let pressedOn = {};          // and the news it was done on
  let seen;                    // the media object the last view saw
  let touched = -Infinity;     // when the volume was last moved here
  let sentAt = -Infinity;      // when the volume was last sent
  let sendTimer = null;
  let wanted = 0;              // the volume the next send carries

  const live = () => store.getState().connection === 'ready';

  // the place the PC reports, moved on by the time since it came while it plays, as long as the PC was heard
  const placeOf = (m, t, duration) => {
    const at = Math.min(t, mediaEnd() ?? t);
    return mediaPositionMs({
      positionMs: m?.positionMs, playing: isPlaying(m), durationMs: duration,
      receivedAtMs: mediaAt() ?? at, nowMs: at,
    });
  };

  // A new snapshot from the PC ends what the finger showed when it agrees with it, or when it is newer than
  // HOLD_MS. Before that it may still describe the state from before the press, so it does not undo it.
  function reconcile() {
    const m = media();
    if (m === seen) return;
    seen = m;
    const t = now();
    const held = (key, ms = HOLD_MS) => t - pressed[key] >= ms;
    // a press belongs to what it was made on: a place to its song, the others to their player
    if (pending.position !== undefined && songOf(m) !== songOf(pressedOn.position)) pending.position = undefined;
    for (const key of ['playing', 'shuffle', 'repeat']) {
      if (pending[key] !== undefined && m?.activePlayerId !== pressedOn[key]?.activePlayerId) pending[key] = undefined;
    }
    if (pending.playing !== undefined && (isPlaying(m) === pending.playing || held('playing'))) pending.playing = undefined;
    if (pending.muted !== undefined && ((m?.muted === true) === pending.muted || held('muted'))) pending.muted = undefined;
    if (pending.shuffle !== undefined && ((m?.shuffle === true) === pending.shuffle || held('shuffle'))) pending.shuffle = undefined;
    if (pending.repeat !== undefined && (repeatOn(m) === pending.repeat || held('repeat'))) pending.repeat = undefined;
    if (pending.player !== undefined && (m?.activePlayerId === pending.player || held('player'))) pending.player = undefined;
    if (pending.position !== undefined) {
      const agrees = Math.abs(placeOf(m, t, Number(m?.durationMs) || 0) - pending.position) < SEEK_AGREE_MS;
      if (agrees || held('position', SEEK_HOLD_MS)) pending.position = undefined;
    }
    if (t - touched >= HOLD_MS) pending.volume = undefined;
  }

  function view({ wide = false } = {}) {
    reconcile();
    const s = store.getState(), m = media(), t = now();
    const screen = mediaScreenFor(m);
    // a PC that refuses the media stream while connected cannot report music, whatever it sent before
    const refused = s.connection === 'ready' && s.watchErrors?.media !== undefined;
    const kind = refused || screen.kind === 'unavailable' ? 'cannot' : screen.kind;
    const track = kind === 'track';
    const controls = track ? mediaCard(m, s.connection).controls : NO_CONTROLS;
    const hasVolume = typeof m?.volume === 'number';
    const ready = s.connection === 'ready';
    const can = track && m.canControl === true;
    const duration = track && Number(m.durationMs) > 0 ? Number(m.durationMs) : 0;
    const skip = ready && can && m.canSeek === true;
    const listed = track ? listedPlayers(m) : [];
    const chosenId = pending.player ?? resolvedActivePlayerId(listed, m?.activePlayerId);
    const players = listed.map((p) => ({
      id: p.id, name: p.name.trim(), note: p.state === 'PLAYBACK_STATE_PLAYING' ? 'Playing' : 'Paused',
      chosen: p.id === chosenId, icon: iconFor(p.name),
    }));
    const chosen = players.find((p) => p.chosen);
    return {
      shown: enabledPages(s.layout).includes('media') && !(m?.available === false && !hasVolume),
      kind,
      reason: screen.kind === 'unavailable' && !refused ? screen.reason : '',
      title: track ? m.title : kind === 'loading' ? '' : NOTHING,
      artist: track ? (m.artist || '') : '',
      playing: pending.playing ?? (track && isPlaying(m)),
      can: {
        play: controls.play, previous: controls.previous, next: controls.next,
        seek: skip && duration > 0, skip,
        shuffle: can && ready && m.canShuffle === true, repeat: can && ready && m.canRepeat === true,
      },
      duration,
      song: songOf(m),
      position: pending.position ?? (track ? Math.round(placeOf(m, t, duration)) : 0),
      sides: sidesFor({ canSeek: track && m?.canSeek === true, canShuffle: m?.canShuffle === true, wide }),
      shuffle: pending.shuffle ?? (track && m?.shuffle === true),
      repeat: pending.repeat ?? (track && repeatOn(m)),
      players,
      player: chosen ? chosen.name : '',
      icon: chosen ? chosen.icon : 'music-notes',
      volume: pending.volume ?? (hasVolume ? m.volume : 0),
      muted: pending.muted ?? m?.muted === true,
      artworkId: track ? (m.artworkId || '') : '',
    };
  }

  // the one place a press goes: what it shows at once, and what it sends
  function press(key, value, request) {
    pending[key] = value;
    pressed[key] = now();
    pressedOn[key] = media();
    store.mediaControl(request);
  }

  function playPause() {
    const v = view();
    if (!v.can.play) return;
    const on = !v.playing;
    press('playing', on, { action: on ? 'MEDIA_ACTION_PLAY' : 'MEDIA_ACTION_PAUSE' });
  }

  function previous() {
    if (view().can.previous) store.mediaControl({ action: 'MEDIA_ACTION_PREVIOUS' });
  }

  function next() {
    if (view().can.next) store.mediaControl({ action: 'MEDIA_ACTION_NEXT' });
  }

  function seekTo(ms) {
    const v = view();
    if (!v.can.seek || !Number.isFinite(Number(ms))) return;
    const target = clamp(Math.round(Number(ms)), 0, v.duration);
    press('position', target, { action: 'MEDIA_ACTION_SEEK_TO', positionMs: target });
  }

  // ten seconds, or whatever `d` is, from where the place is now
  function skip(d) {
    const v = view();
    if (!v.can.skip) return;
    press('position', clamp(v.position + d, 0, v.duration || Infinity), { action: 'MEDIA_ACTION_SEEK_BY', seekOffsetMs: d });
  }

  function toggleShuffle() {
    const v = view();
    if (!v.can.shuffle) return;
    press('shuffle', !v.shuffle, { action: 'MEDIA_ACTION_SET_SHUFFLE', flag: !v.shuffle });
  }

  // off becomes all; all or track become off
  function toggleRepeat() {
    const v = view();
    if (!v.can.repeat) return;
    press('repeat', !v.repeat, { action: 'MEDIA_ACTION_SET_REPEAT', repeat: v.repeat ? 'REPEAT_MODE_OFF' : 'REPEAT_MODE_ALL' });
  }

  function choose(playerId) {
    const v = view();
    if (!live() || !v.players.some((p) => p.id === playerId) || v.players.find((p) => p.chosen)?.id === playerId) return;
    press('player', playerId, { action: 'MEDIA_ACTION_SELECT_PLAYER', playerId });
  }

  // the volume and mute go to the PC only while it can report what plays, or that nothing does
  const sound = () => ['track', 'nothing'].includes(view().kind);

  function toggleMute() {
    if (!live() || !media() || !sound()) return;
    const muted = !view().muted;
    pending.muted = muted;
    pressed.muted = now();
    store.setMute(muted);
  }

  function send() {
    sendTimer = null;
    sentAt = now();
    store.setVolume(Math.round(wanted * 100));
  }

  // one send at a time; a value that comes while it waits replaces the one that waits
  function setVolume(v) {
    if (!live() || !Number.isFinite(v) || !sound()) return;
    const was = view();
    touched = now();
    if (was.muted) {
      pending.muted = false;   // moving while muted unmutes, once
      pressed.muted = now();
      store.setMute(false);
    }
    pending.volume = clamp(v, 0, 1);
    wanted = pending.volume;
    if (sendTimer !== null) return;
    const wait = sentAt + SEND_MS - now();
    if (wait <= 0) send();
    else sendTimer = setTimeout(send, wait);
  }

  return {
    view, playPause, previous, next, toggleMute, setVolume,
    seekTo, skip, toggleShuffle, toggleRepeat, choose,
  };
}
