// What a talk tile says. The words follow what the PC says (the mic is open or not, closed by the link), and the finger only
// decides what is asked. "You are live" only when the PC confirms the open mic; until then "Opening".
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { talkView } from '../../public/js/deck/talk-model.js';

const base = { hold: 'rest', lifted: false, on: false, closedByLink: false, touched: false, online: true, failed: '' };
const view = (more) => talkView({ ...base, ...more });

test('at rest with the mic shut the tile says Hold to talk, lamp off, not lit', () => {
  const v = view({});
  assert.equal(v.word, 'Hold to talk');
  assert.equal(v.lamp, false);
  assert.equal(v.live, false);
  assert.equal(v.warn, false);
  assert.equal(v.lock, false);
});

test('a finger on it says Opening until the PC confirms the mic is open', () => {
  const v = view({ hold: 'held' });
  assert.equal(v.word, 'Opening');
  assert.equal(v.lamp, false, 'the lamp follows the PC, not the finger');
  assert.equal(v.pressing, true);
});

test('the PC confirms the open mic while the finger is on it: You are live, lamp on, green', () => {
  const v = view({ hold: 'held', on: true });
  assert.equal(v.word, 'You are live');
  assert.equal(v.lamp, true);
  assert.equal(v.live, true);
  assert.equal(v.pressing, true);
});

test('sliding up while held shows the lock above the finger, and the words stay You are live', () => {
  const v = view({ hold: 'held', on: true, lifted: true });
  assert.equal(v.word, 'You are live');
  assert.equal(v.lock, true);
});

test('kept open after the finger went: Open. Tap to close, with the lock', () => {
  const v = view({ hold: 'kept', on: true });
  assert.equal(v.word, 'Open. Tap to close');
  assert.equal(v.lock, false, 'the lock is shown only while the finger is above it');
  assert.equal(v.lamp, true);
  assert.equal(v.pressing, false);
});

test('an open mic that this device does not hold (another connection holds it, or the PC has not said yet) says Open on the PC', () => {
  const v = view({ on: true });
  assert.equal(v.word, 'Open on the PC');
  assert.equal(v.lamp, true);
  assert.equal(v.live, true);
});

test('the PC closed the mic because the connection ended: amber, until the next touch', () => {
  const v = view({ closedByLink: true });
  assert.equal(v.word, 'Mic closed, no connection');
  assert.equal(v.warn, true);
});

test('after the next touch the closed-by-link words are gone, and the tile says Hold to talk again', () => {
  const v = view({ closedByLink: true, touched: true });
  assert.equal(v.word, 'Hold to talk');
  assert.equal(v.warn, false);
});

test('out of reach the tile is dimmed and nothing can be held, and it claims nothing about the mic', () => {
  const v = view({ online: false });
  assert.equal(v.dim, true);
  assert.equal(v.word, 'Hold to talk');
  const closed = view({ online: false, closedByLink: true });
  assert.equal(closed.dim, true);
  assert.equal(closed.warn, false, 'the PC said closed before the connection went: nothing is claimed now');
  assert.equal(closed.word, 'Hold to talk');
});

test('a hold the PC refused says the PC\'s words, amber, until the next touch', () => {
  const v = view({ failed: 'Couldn’t press the keys on this PC' });
  assert.equal(v.word, 'Couldn’t press the keys on this PC');
  assert.equal(v.warn, true);
});

// On a small tile (under 100 px) the word of state is short: the table in docs/design.md, "Tiles" (the words of state).
test('the short word of each row of the small-tile table; the long words stay for the screen reader', () => {
  const rows = [
    [{ hold: 'held' }, 'Opening', 'Opening'],
    [{ hold: 'held', on: true }, 'You are live', 'You are live'],
    [{ hold: 'kept', on: true }, 'Open. Tap to close', 'Tap to close'],
    [{ on: true }, 'Open on the PC', 'Open on the PC'],
    [{ closedByLink: true }, 'Mic closed, no connection', 'Mic closed'],
    [{ failed: 'Couldn’t press the keys on this PC' }, 'Couldn’t press the keys on this PC', 'Failed'],
  ];
  for (const [more, word, short] of rows) {
    const v = view(more);
    assert.equal(v.word, word);
    assert.equal(v.short, short);
  }
});

test('at rest the short word is the name, and a kept mic the PC does not confirm says Opening, short too', () => {
  assert.equal(view({}).short, 'Hold to talk');
  assert.equal(view({ hold: 'kept' }).word, 'Opening');
  assert.equal(view({ hold: 'kept' }).short, 'Opening');
});

// A tile that mutes the mic while it is held (`mutes`, from the PC's held_mutes): the PC's words are the truth, `on` is the
// mic open. The rows: at rest, held, kept, closed by the link, muted at rest (the table of the talk-window paper, step 7a).
const muting = (more) => view({ mutes: true, ...more });

test('a muting tile at rest, with the mic open, says Hold to mute: the name, green, a microphone, not lit', () => {
  const v = muting({ on: true });
  assert.equal(v.name, 'Hold to mute');
  assert.equal(v.word, 'Hold to mute');
  assert.equal(v.color, 'green');
  assert.equal(v.bright, false);
  assert.equal(v.icon, 'microphone');
  assert.equal(v.lamp, false);
  assert.equal(v.short, 'Hold to mute');
});

test('a muting tile held while the PC still says open says Muting: green, pressed, a microphone with a line through it', () => {
  const v = muting({ hold: 'held', on: true });
  assert.equal(v.word, 'Muting');
  assert.equal(v.short, 'Muting');
  assert.equal(v.color, 'green');
  assert.equal(v.bright, false);
  assert.equal(v.pressing, true);
  assert.equal(v.icon, 'microphone-slash');
  assert.equal(v.lamp, false);
});

test('a muting tile held while the PC says muted says You are muted: coral, bright, pressed, no lamp', () => {
  const v = muting({ hold: 'held', on: false });
  assert.equal(v.word, 'You are muted');
  assert.equal(v.short, 'You are muted');
  assert.equal(v.color, 'coral');
  assert.equal(v.bright, true);
  assert.equal(v.live, true);
  assert.equal(v.pressing, true);
  assert.equal(v.icon, 'microphone-slash');
  assert.equal(v.lamp, false);
});

test('a muting tile slid up and let go says Muted. Tap to open, with the lock, coral and not pressed', () => {
  const v = muting({ hold: 'kept', on: false });
  assert.equal(v.word, 'Muted. Tap to open');
  assert.equal(v.short, 'Tap to open');
  assert.equal(v.color, 'coral');
  assert.equal(v.bright, true);
  assert.equal(v.pressing, false);
  assert.equal(v.lock, false, 'the lock box is only shown while the finger is above it');
  assert.equal(v.icon, 'lock-simple');
  assert.equal(v.lamp, false);
});

test('a muting tile at rest while the PC says muted says Muted on the PC: coral, bright, a microphone with a line', () => {
  const v = muting({ on: false });
  assert.equal(v.word, 'Muted on the PC');
  assert.equal(v.short, 'Muted on the PC');
  assert.equal(v.color, 'coral');
  assert.equal(v.bright, true);
  assert.equal(v.icon, 'microphone-slash');
  assert.equal(v.pressing, false);
  assert.equal(v.warn, false);
  assert.equal(v.lamp, false);
});

test('a muting tile whose connection ended while held says Mic open, no connection, amber, until the next touch', () => {
  const v = muting({ on: true, closedByLink: true });
  assert.equal(v.word, 'Mic open, no connection');
  assert.equal(v.short, 'Mic open');
  assert.equal(v.warn, true);
  assert.equal(v.color, 'green', 'the look is as at rest');
  assert.equal(v.bright, false);
  const touched = muting({ on: true, closedByLink: true, touched: true });
  assert.equal(touched.word, 'Hold to mute');
  assert.equal(touched.warn, false);
});

test('a muting tile slid up while held shows the lock above the finger', () => {
  const v = muting({ hold: 'held', on: false, lifted: true });
  assert.equal(v.word, 'You are muted');
  assert.equal(v.lock, true);
});

test('the name is the only word at rest on both tiles, and the words of state are never the name', () => {
  assert.equal(view({}).name, 'Hold to talk');
  assert.equal(muting({ on: true }).name, 'Hold to mute');
  assert.equal(muting({ on: false }).name, 'Hold to mute');
});

test('the opening tile keeps its colours and icons: slate at rest, green while the mic is held or open, the lock when kept or open', () => {
  assert.deepEqual([view({}).color, view({}).icon, view({}).bright], ['slate', 'microphone-slash', false]);
  assert.deepEqual([view({ hold: 'held' }).color, view({ hold: 'held' }).icon], ['green', 'microphone']);
  assert.deepEqual([view({ on: true }).color, view({ on: true }).icon], ['green', 'lock-simple']);
  assert.deepEqual([view({ hold: 'kept', on: true }).color, view({ hold: 'kept', on: true }).icon], ['green', 'lock-simple']);
  assert.deepEqual([view({ hold: 'kept' }).color, view({ hold: 'kept' }).icon], ['slate', 'lock-simple']);
});

// The whole table for both ways: mic open or muted, at rest, held or kept, online or not, and whether this device held or
// kept the mic when the connection went (`lost`). Out of reach nothing may claim the mic: only the name, dimmed, in the flat
// look, unless this device held or kept it at the moment the connection went (then "Mic open" / "Mic closed", amber).
const WORDS_NOT_TO_CLAIM = ['muted', 'live', 'Open on', 'Tap to', 'Muting', 'Opening', 'Open.'];
const hold_states = ['rest', 'held', 'kept'];

for (const mutes of [false, true]) {
  for (const on of [false, true]) {
    for (const hold of hold_states) {
      const name = mutes ? 'Hold to mute' : 'Hold to talk';
      const label = `${mutes ? 'muting' : 'opening'}, ${on ? 'mic open' : 'mic shut'}, ${hold}`;
      test(`out of reach, ${label}: only the name, dimmed, the picture as at rest`, () => {
        const v = muting({ mutes, on, hold, online: false, closedByLink: on, touched: false, failed: 'Couldn’t press the keys' });
        assert.equal(v.word, name);
        assert.equal(v.name, name);
        assert.equal(v.worded, false);
        assert.equal(v.dim, true);
        assert.equal(v.warn, false);
        assert.equal(v.lamp, false);
        assert.equal(v.bright, false);
        assert.equal(v.pressing, false);
        assert.equal(v.lock, false);
        assert.equal(v.icon, mutes ? 'microphone' : 'microphone-slash');
        for (const bad of WORDS_NOT_TO_CLAIM) assert.ok(!v.word.includes(bad), `${label}: "${v.word}" claims ${bad}`);
      });
      test(`out of reach, ${label}, lost while held or kept: the mic is told, amber, until a touch`, () => {
        const lostHere = hold !== 'rest';
        const v = muting({ mutes, on, hold, online: false, lost: lostHere, touched: false });
        if (!lostHere) {
          assert.equal(v.word, name);
          return;
        }
        assert.equal(v.word, mutes ? 'Mic open, no connection' : 'Mic closed, no connection');
        assert.equal(v.short, mutes ? 'Mic open' : 'Mic closed');
        assert.equal(v.warn, true);
        assert.equal(v.dim, true);
        const touched = muting({ mutes, on, hold, online: false, lost: lostHere, touched: true });
        assert.equal(touched.word, name, 'the next touch takes the words away');
        assert.equal(touched.warn, false);
      });
      test(`online, ${label}: the words follow the PC`, () => {
        const v = muting({ mutes, on, hold, online: true, touched: true });
        assert.equal(v.dim, false);
        if (hold === 'rest' && !mutes && !on) assert.equal(v.word, 'Hold to talk');
        if (hold === 'rest' && mutes && on) assert.equal(v.word, 'Hold to mute');
        if (hold === 'rest' && mutes && !on) assert.equal(v.word, 'Muted on the PC');
        if (hold === 'rest' && !mutes && on) assert.equal(v.word, 'Open on the PC');
        if (hold === 'held' && !mutes && !on) assert.equal(v.word, 'Opening');
        if (hold === 'held' && mutes && on) assert.equal(v.word, 'Muting');
        if (hold === 'held' && mutes && !on) assert.equal(v.word, 'You are muted');
        if (hold === 'kept' && mutes && !on) assert.equal(v.word, 'Muted. Tap to open');
      });
    }
  }
}
