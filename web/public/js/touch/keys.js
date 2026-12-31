// The keys of the Keyboard page, in a fixed order. `key` is the name the host accepts
// (keyboard-model.js SPECIAL_KEYS). Arrows have a picture and a title instead of a label.
export const KEYS = Object.freeze([
  Object.freeze({ label: 'Esc', key: 'escape' }),
  Object.freeze({ label: 'Tab', key: 'tab' }),
  Object.freeze({ label: 'Enter', key: 'enter' }),
  Object.freeze({ icon: 'backspace', title: 'Backspace', key: 'backspace' }),
  Object.freeze({ label: 'Home', key: 'home' }),
  Object.freeze({ icon: 'arrow-up', title: 'Up arrow', key: 'up' }),
  Object.freeze({ label: 'End', key: 'end' }),
  Object.freeze({ label: 'Page up', key: 'page_up' }),
  Object.freeze({ icon: 'arrow-left', title: 'Left arrow', key: 'left' }),
  Object.freeze({ icon: 'arrow-down', title: 'Down arrow', key: 'down' }),
  Object.freeze({ icon: 'arrow-right', title: 'Right arrow', key: 'right' }),
  Object.freeze({ label: 'Page down', key: 'page_down' }),
]);

// Shortcuts are a chord: the modifiers and one key.
export const SHORTCUTS = Object.freeze([
  Object.freeze({ label: 'Copy', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'c' }),
  Object.freeze({ label: 'Paste', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'v' }),
  Object.freeze({ label: 'Cut', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'x' }),
  Object.freeze({ label: 'Undo', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'z' }),
  Object.freeze({ label: 'Redo', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'y' }),
  Object.freeze({ label: 'Select all', modifiers: Object.freeze(['MODIFIER_CTRL']), key: 'a' }),
]);
