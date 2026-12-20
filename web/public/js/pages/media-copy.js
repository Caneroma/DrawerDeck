// Every sentence the Media page shows. Plain words, no exclamation marks, no dashes, no jargon.
// Tested in web/test/pages/media-copy.test.js.

export const MEDIA_COPY = Object.freeze({
  loading: Object.freeze({
    title: 'Looking for media on this PC',
    body: 'Keep this page open while Open Deck checks for a player.',
  }),
  nothing: Object.freeze({
    title: 'Nothing is playing',
    body: 'Start music or a video on this PC and it shows up here.',
  }),
  unavailable: 'Media unavailable',
  waiting: 'Waiting for the connection to your PC.',
  previous: 'Previous',
  next: 'Next',
  play: 'Play',
  pause: 'Pause',
  shuffle: 'Shuffle',
  repeat: 'Repeat',
  back: 'Back 10 seconds',
  forward: 'Forward 10 seconds',
  mute: 'Mute',
  unmute: 'Unmute',
  player: 'Player',
  volume: 'Volume',
  artwork: 'Album art for {title}',
  unknownTitle: 'Unknown title',
  seek: 'Position',
  elapsed: 'Elapsed time',
  remaining: 'Time left',
});
