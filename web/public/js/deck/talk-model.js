// What a talk tile says and how it looks, from what the PC says (the mic is open, closed by the link) and what the finger
// does (held, kept, lifted above the lock). The words follow the PC: "You are live" only when it confirms the open mic.
// A tile that mutes the mic while it is held (`mutes`, the PC's held_mutes) says the same with its own words: the PC's
// state is still the truth (`on` is the mic open). Pure: no drawing here. Tested in web/test/deck/talk-model.test.js.

const REST = 'Hold to talk';
const REST_MUTE = 'Hold to mute';
const OPENING = 'Opening';
const LIVE = 'You are live';
const KEPT = 'Open. Tap to close';
const OPEN_ON_PC = 'Open on the PC';
const CLOSED = 'Mic closed, no connection';
const MUTING = 'Muting';
const MUTED = 'You are muted';
const MUTED_KEPT = 'Muted. Tap to open';
const MUTED_ON_PC = 'Muted on the PC';
const OPEN_NO_LINK = 'Mic open, no connection';

// The word on a small tile (under 100 px), by the long word: docs/design.md, "Tiles" (the words of state, short). The screen
// reader keeps the long words.
const SHORT = new Map([
  [REST, REST], [OPENING, OPENING], [LIVE, LIVE], [KEPT, 'Tap to close'], [OPEN_ON_PC, OPEN_ON_PC], [CLOSED, 'Mic closed'],
  [REST_MUTE, REST_MUTE], [MUTING, MUTING], [MUTED, MUTED], [MUTED_KEPT, 'Tap to open'], [MUTED_ON_PC, MUTED_ON_PC],
  [OPEN_NO_LINK, 'Mic open'],
]);

/**
 * `hold` is 'rest', 'held' or 'kept' (talk-hold.js); `on` is the PC's MacroState for the mic (open); `closedByLink` the PC's
 * flag; `touched` whether a finger has touched the tile since the PC closed the mic; `online` whether the PC is there;
 * `failed` the PC's words for a hold it refused (shown until the next touch); `mutes` whether the tile mutes while held;
 * `lost` whether this device held or kept the mic when the connection went (out of reach it is the only thing said).
 * Returns { word, name, short, warn, lamp, live, bright, color, icon, lock, pressing, dim, worded }: `word` is the words of
 * state (the name at rest), `name` the button's name, `short` the word for a small tile, `color` the tile's colour (a
 * `data-c`), `bright` the lit look, `icon` the picture, `worded` whether a word of state stands in place of the name.
 */
export function talkView(args = {}) {
  const mutes = args.mutes === true;
  const name = mutes ? REST_MUTE : REST;
  // out of reach the PC's words are not known: only the name, unless this device held the mic when the connection went
  const v = args.online === false ? outOfReach(args, mutes, name) : mutes ? mutedLong(args) : openLong(args);
  // a hold the PC refused has the short word Failed; the PC's words are only for the screen reader then
  const short = args.failed && v.word === args.failed ? 'Failed' : SHORT.get(v.word);
  return { ...v, name, short, live: v.bright, worded: v.word !== name };
}

// out of reach: the flat look of a button the PC is away from, with the name and the picture as at rest. `lost` is set when
// this device held or kept the mic as the connection went: "Mic open" (muting) or "Mic closed" (opening), amber, until a touch.
function outOfReach({ lost = false, touched = false } = {}, mutes, name) {
  const icon = mutes ? 'microphone' : 'microphone-slash';
  if (lost && !touched) return look({ word: mutes ? OPEN_NO_LINK : CLOSED, warn: true, dim: true, icon });
  return look({ word: name, dim: true, icon });
}

// one tile's look: everything not named here is off (slate, not lit, no lamp, no lock, not pressed, not dimmed)
function look(fields) {
  return { word: '', warn: false, lamp: false, lock: false, pressing: false, dim: false, color: 'slate', bright: false, icon: 'microphone-slash', ...fields };
}

// the tile that opens the mic while held (the look of step 26, unchanged)
function openLong({ hold = 'rest', lifted = false, on = false, closedByLink = false, touched = false, online = true, failed = '' } = {}) {
  const dim = !online;
  // a held or kept tile in this look: the mic lamp follows the PC, the lock shows above the finger while held
  const icon = hold === 'kept' || (on && hold !== 'held') ? 'lock-simple' : hold === 'held' ? 'microphone' : 'microphone-slash';
  if (failed && hold === 'rest') return look({ word: failed, warn: true, dim, icon });
  if (hold === 'held') {
    return look({ word: on ? LIVE : OPENING, lamp: on, lock: lifted, pressing: true, dim, color: 'green', bright: true, icon });
  }
  if (on && hold === 'kept') return look({ word: KEPT, lamp: true, dim, color: 'green', bright: true, icon });
  if (on) {
    // the PC says the mic is open, and this device holds nothing: another connection holds it, or the PC has not said yet
    return look({ word: OPEN_ON_PC, lamp: true, dim, color: 'green', bright: true, icon });
  }
  if (hold === 'kept') {
    // kept, but the PC does not (yet) say the mic is open: the tile does not claim it
    return look({ word: OPENING, dim, icon });
  }
  const amber = closedByLink && !touched;
  return look({ word: amber ? CLOSED : REST, warn: amber, dim, icon });
}

// the tile that mutes the mic while held: at rest the mic is open (green); held or kept it shuts, and the PC's words say so
function mutedLong({ hold = 'rest', lifted = false, on = false, closedByLink = false, touched = false, online = true, failed = '' } = {}) {
  const dim = !online;
  if (failed && hold === 'rest') return look({ word: failed, warn: true, dim, color: on ? 'green' : 'coral', bright: !on, icon: on ? 'microphone' : 'microphone-slash' });
  if (hold === 'held') {
    return on
      ? look({ word: MUTING, pressing: true, lock: lifted, dim, color: 'green', icon: 'microphone-slash' })
      : look({ word: MUTED, pressing: true, lock: lifted, dim, color: 'coral', bright: true, icon: 'microphone-slash' });
  }
  if (hold === 'kept') {
    return on
      ? look({ word: MUTING, dim, color: 'green', icon: 'lock-simple' })
      : look({ word: MUTED_KEPT, dim, color: 'coral', bright: true, icon: 'lock-simple' });
  }
  if (!on) return look({ word: MUTED_ON_PC, dim, color: 'coral', bright: true, icon: 'microphone-slash' });
  const amber = closedByLink && !touched;
  return look({ word: amber ? OPEN_NO_LINK : REST_MUTE, warn: amber, dim, color: 'green', icon: 'microphone' });
}
