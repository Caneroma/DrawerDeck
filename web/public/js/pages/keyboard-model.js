// Keyboard page rules: the key tables, the chord and text events, backspace and the send limit.
// Key names are the ones the host accepts (docs/protocol.md, "Input events"). Typed text is never
// logged or stored by this module or its callers.

export const MEDIA_KEYS = Object.freeze([
  Object.freeze({ label: 'Previous', key: 'prev_track' }),
  Object.freeze({ label: 'Play/Pause', key: 'play_pause' }),
  Object.freeze({ label: 'Next', key: 'next_track' }),
  Object.freeze({ label: 'Vol down', key: 'volume_down' }),
  Object.freeze({ label: 'Vol up', key: 'volume_up' }),
  Object.freeze({ label: 'Mute', key: 'mute' }),
]);

// [label, key name]
export const SPECIAL_KEYS = Object.freeze([
  ['Esc', 'escape'],
  ['Tab', 'tab'],
  ['Enter', 'enter'],
  ['Backspace', 'backspace'],
  ['Delete', 'delete'],
  ['Home', 'home'],
  ['End', 'end'],
  ['PgUp', 'page_up'],
  ['PgDn', 'page_down'],
  ['Up', 'up'],
  ['Down', 'down'],
  ['Left', 'left'],
  ['Right', 'right'],
].map((pair) => Object.freeze(pair)));

export const SHORTCUTS = Object.freeze([
  Object.freeze({ label: 'Copy', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'c' }),
  Object.freeze({ label: 'Paste', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'v' }),
  Object.freeze({ label: 'Cut', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'x' }),
  Object.freeze({ label: 'Undo', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'z' }),
  Object.freeze({ label: 'Redo', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'y' }),
  Object.freeze({ label: 'Select All', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'a' }),
  Object.freeze({ label: 'Save', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 's' }),
  Object.freeze({ label: 'Find', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'f' }),
  Object.freeze({ label: 'Alt+Tab', modifiers: Object.freeze(['MODIFIER_ALT']), key: 'tab' }),
]);

// The host accepts 1 to 4096 bytes of text per TextInput.
export const MAX_TEXT_BYTES = 4096;

export function keyChordEvent(modifiers, key) {
  return { keyChord: { modifiers: [...modifiers], key } };
}

export function textInputEvent(text) {
  return { textInput: { text } };
}

/** Removes the last code point from the buffer, or asks for a Backspace key when it is empty. */
export function backspaceAction(buffer) {
  if (buffer.length === 0) return { kind: 'host' };
  const chars = Array.from(buffer);
  chars.pop();
  return { kind: 'edit', text: chars.join('') };
}

/** The exact text to send, or null when there is nothing to send. */
export function sendTextAction(buffer) {
  return buffer.length === 0 ? null : buffer;
}

/** 'ok' when the text fits in one TextInput, 'too-long' when it must be sent in parts. */
export function textLimitState(text) {
  return new TextEncoder().encode(text).length <= MAX_TEXT_BYTES ? 'ok' : 'too-long';
}
