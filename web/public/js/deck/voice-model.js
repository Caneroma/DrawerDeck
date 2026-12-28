// The Discord voice of the PC as the device shows it: the Voice tile (4 by 2, 2 by 1, the tablet's side section), its sheet of
// channels and the words of the Discord alerts. The PC sends the Voice (STREAM_VOICE, only to a device on Discord's own list);
// this file says what each state shows. Pure: no DOM. Tested in web/test/deck/voice-model.test.js.

import { startedText } from './app-model.js';

/** The colours a face takes: one of seven, by the name (the same name is the same colour everywhere). */
export const VOICE_COLOURS = Object.freeze(['coral', 'cyan', 'violet', 'amber', 'slate', 'green', 'blue']);

// the states of the PC's VoiceState, by name and by number
const STATES = {
  VOICE_STATE_CLOSED: 'closed', 1: 'closed',
  VOICE_STATE_NOT_CONNECTED: 'notconn', 2: 'notconn',
  VOICE_STATE_LOOKING: 'looking', 3: 'looking',
  VOICE_STATE_ALONE: 'alone', 4: 'alone',
  VOICE_STATE_IN_CHANNEL: 'in', 5: 'in',
};
/** The words of a tile with no channel: what is wrong with Discord, as the tile says it. */
export const VOICE_WORDS = Object.freeze({ closed: 'Discord is closed', notconn: 'Connect Discord on the PC', looking: 'Looking for Discord' });
export const NOT_IN = 'Not in a voice channel';
// the faces a tile has room for: the 4 by 2 tile takes every person (deck/voice-tile.js fits them to its width), the 2 by 1 one and the side section a few
const FACES = Object.freeze({ tile: Infinity, small: 3, side: 4 });
const JOIN_KEYS = 2;   // the two last channels used are the buttons of a tile with no channel

/** A face's colour: the same name has the same one, on every device. */
export function colourOfName(name) {
  let hash = 0;
  for (const ch of String(name ?? '')) hash = (hash * 31 + ch.codePointAt(0)) >>> 0;
  return VOICE_COLOURS[hash % VOICE_COLOURS.length];
}

/** A face's letter: the first letter or digit of the name, upper case; without one the first character ('?' for no name). */
export function initialOf(name) {
  const text = String(name ?? '').trim();
  const first = text.match(/[\p{L}\p{N}]/u)?.[0] ?? [...text][0];
  return first ? first.toLocaleUpperCase() : '?';
}

/** 'closed', 'notconn', 'looking', 'alone', 'in', or 'wait' while the PC has not sent a state yet. */
export function voiceStatusOf(voice) {
  return STATES[voice?.state] ?? 'wait';
}

/** The channels of the sheet, by server, in the PC's order: [{ server, rows: [{ id, name, here, inside, line }] }]. With `hidden` (the person's "Who is in my channel" is off) no line says anything about who is inside. */
export function serversOf(channels = [], hidden = false) {
  const groups = new Map();
  for (const c of channels) {
    const server = String(c.server ?? '');
    if (!groups.has(server)) groups.set(server, []);
    const inside = Number(c.inside) || 0;
    const here = c.here === true;
    const line = hidden ? '' : here ? 'You are in' : inside ? `${inside} inside` : 'Nobody inside';
    groups.get(server).push({ id: String(c.id), name: String(c.name ?? ''), here, inside, line });
  }
  return [...groups].map(([server, rows]) => ({ server, rows }));
}

/** The words of a list of people in a channel, for a sheet's line: "Sam, Alex and 7 more". */
export function whoLineOf(people = [], more = 3) {
  const names = people.map((p) => p.name);
  if (names.length <= more) return names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : names.join('');
  return `${names.slice(0, more).join(', ')} and ${names.length - more} more`;
}

/**
 * What a Voice tile shows. `kind` is 'tile' (4 by 2), 'small' (2 by 1) or 'side' (the tablet's section); `pcNow` is the PC's clock
 * (the time in the channel counts from `since_ms` on it). Returns:
 * - status: 'wait' | 'closed' | 'notconn' | 'looking' | 'alone' | 'in'; `off` is true for the first three (the tile lies flat)
 * - title and server: the channel's name and server ("Gaming", "Night Owls"); the words of the state when there is no channel
 *   (`note`, the button's own words, when the PC sent no state at all: status 'wait')
 * - time: the time in the channel ("12:37"), '' out of one; faces: at most `kind`'s room of people (all of them on the 4 by 2 tile), each { name, initial, colour,
 *   talks, muted, me, picture }; rest: how many more ("+3"), 0 for the small tile which has no room for the count and for the 4 by 2 tile (it counts its own room)
 * - mute / deaf: { lit, word, colour, enabled, shown } (lit is the state that is on; shown is false with "Mic and sound" off on the PC);
 *   leave: { enabled, shown } (shown is false with "Join and leave channels" off); buttons: the buttons are there at all
 * - opens: the channel's name opens the sheet of channels (false with "Join and leave channels" off: plain text, no caret)
 * - joins: the two last channels used, when there is no channel: [{ id, name, colour }]
 * - subline: the side section's "Night Owls, 9 inside" (only the server when the count is hidden); the tile shows the server only
 * - open: the Open Discord key is there (a closed Discord; on the 2 by 1 tile the whole tile is that key)
 * - editable: the faces are buttons for their sheets (the 4 by 2 tile, a channel, the PC sends `sound`)
 */
export function voiceView({ voice, kind = 'tile', pcNow = 0, note = '' }) {
  const status = voiceStatusOf(voice);
  const off = status === 'closed' || status === 'notconn' || status === 'looking';
  const inChannel = status === 'in';
  const shownPeople = inChannel && voice?.peopleHidden !== true;
  const people = shownPeople ? (voice.people ?? []) : [];
  const room = FACES[kind] ?? FACES.tile;
  const faces = people.slice(0, room).map((p) => ({
    name: String(p.name ?? ''), initial: initialOf(p.name), colour: colourOfName(p.name),
    talks: p.talks === true, muted: p.muted === true, me: p.me === true, picture: String(p.picture ?? ''),
    id: String(p.id ?? ''), volume: Number(p.volume ?? 100),
  }));
  const rest = kind === 'small' ? 0 : people.length - faces.length;
  const muted = voice?.muted === true, deafened = voice?.deafened === true;
  const connected = status === 'alone' || inChannel;
  const channel = inChannel ? String(voice.channel ?? '') : '';
  const server = inChannel ? String(voice.server ?? '') : '';
  // no state from the PC (a device that may not see Discord): the button's own words say why, when it has some
  const title = inChannel ? channel : status === 'alone' ? NOT_IN : status === 'wait' ? note : (VOICE_WORDS[status] ?? '');
  return {
    status, off, title, open: status === 'closed',
    server: kind === 'small' ? '' : server,
    subline: kind === 'side' && inChannel ? (shownPeople ? `${server}, ${people.length} inside` : server) : '',
    time: inChannel && voice.sinceMs > 0 ? startedText(Number(voice.sinceMs), pcNow, { full: false }) : '',
    faces, rest,
    // a face is a button and opens its sheet (deck/voice-people.js) while the PC sends the sound (only on the 4 by 2 tile)
    editable: kind === 'tile' && inChannel && voice?.sound != null,
    mute: { lit: !muted, word: muted ? 'Muted' : 'Mic on', colour: muted ? 'coral' : 'green', enabled: connected, shown: voice?.muteOff !== true },
    deaf: { lit: !deafened, word: deafened ? 'Deafened' : 'Sound on', colour: deafened ? 'coral' : 'green', enabled: connected, shown: voice?.muteOff !== true },
    leave: { enabled: inChannel, shown: voice?.joinOff !== true },
    opens: voice?.joinOff !== true,
    buttons: inChannel,
    joins: status === 'alone' && voice?.joinOff !== true
      ? (voice.channels ?? []).filter((c) => c.here !== true).slice(0, JOIN_KEYS).map((c) => ({ id: String(c.id), name: String(c.name ?? ''), colour: 'blue' }))
      : [],
  };
}
