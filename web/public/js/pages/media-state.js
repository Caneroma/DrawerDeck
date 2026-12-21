// Which screen the Media page shows, and which sources it lists. Pure: tested in
// web/test/pages/media-state.test.js. Port of the Android MediaScreen and MediaPlayerMenu rules.

export const MEDIA_UNAVAILABLE_DEFAULT = 'This PC cannot report media right now.';
export const MEDIA_UNKNOWN_TITLE = 'Unknown title';
export const MEDIA_PLAYER_FALLBACK = 'Player';

const hasText = (value) => typeof value === 'string' && value.trim() !== '';

/** The Media screen for the latest snapshot: loading, unavailable, nothing playing or a track. */
export function mediaScreenFor(media) {
  if (!media) return { kind: 'loading' };
  if (!media.available) {
    return { kind: 'unavailable', reason: hasText(media.unavailableReason) ? media.unavailableReason : MEDIA_UNAVAILABLE_DEFAULT };
  }
  if (!hasText(media.title) || (media.players ?? []).length === 0) return { kind: 'nothing' };
  return { kind: 'track' };
}

/**
 * The sources the page may list. A source is listed only while the PC reports a title for what is
 * playing, so an idle browser never shows up. A source with no name is never listed.
 */
export function listedPlayers(media) {
  if (!media || !hasText(media.title)) return [];
  return (media.players ?? []).filter((player) => hasText(player.name));
}

/** The player the page shows: the host's active id when it is listed, otherwise the first. */
export function resolvedActivePlayerId(players, activeId) {
  if (players.length === 0) return null;
  return (players.find((player) => player.id === activeId) ?? players[0]).id;
}

/**
 * What the player row shows. `none` when nothing is listed, `text` for one source (its name),
 * and `dropdown` with entries when there is a choice.
 */
export function playerRowFor(media) {
  const players = listedPlayers(media);
  if (players.length === 0) return { kind: 'none' };
  if (players.length === 1) return { kind: 'text', label: players[0].name.trim() };
  const selected = resolvedActivePlayerId(players, media.activePlayerId);
  return {
    kind: 'dropdown',
    entries: players.map((player) => ({
      id: player.id,
      label: player.name.trim() || MEDIA_PLAYER_FALLBACK,
      playing: player.state === 'PLAYBACK_STATE_PLAYING',
      selected: player.id === selected,
    })),
  };
}

export function playerStateLabel(state) {
  if (state === 'PLAYBACK_STATE_PLAYING') return 'Playing';
  if (state === 'PLAYBACK_STATE_PAUSED') return 'Paused';
  return 'Stopped';
}

export function titleText(title) {
  return hasText(title) ? title : MEDIA_UNKNOWN_TITLE;
}

export function isPlaying(media) {
  return media?.state === 'PLAYBACK_STATE_PLAYING';
}

/**
 * True when the store holds a different snapshot from the one the page last took: another media
 * object or another arrival time. Both sides use null for "none yet", so an empty store is not a new
 * snapshot on every render (that loop overflowed the stack before the first snapshot arrived).
 */
export function isNewMediaSnapshot(media, arrivedAtMs, lastMedia, lastArrivedAtMs) {
  return media !== lastMedia || (arrivedAtMs ?? null) !== (lastArrivedAtMs ?? null);
}
