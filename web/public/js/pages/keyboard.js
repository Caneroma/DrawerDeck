// The keyboard page: a text entry with Send and Backspace, then the media keys, special keys and
// the common shortcuts. Keys go through the store's sendInput. Typed text stays in this page's
// textarea only: it is never logged, stored or sent until Send (or Enter) is pressed.
import { ensureStylesheet } from './touchpad-style.js';
import { MEDIA_KEYS, SHORTCUTS, SPECIAL_KEYS, backspaceAction, keyChordEvent, sendTextAction, textInputEvent, textLimitState } from './keyboard-model.js';
import { keyGridColumns, keyboardArrangement } from './keyboard-layout.js';
import { followVisualViewport } from './keyboard-viewport.js';

const TEXT = Object.freeze({
  entry: 'Text to send to the PC',
  placeholder: 'Type here, then Send',
  send: 'Send',
  backspace: 'Backspace',
  connect: 'Connect to send input.',
  tooLong: 'This is too long to send at once. Send it in parts.',
  media: 'Media',
  special: 'Special keys',
  shortcuts: 'Shortcuts',
});

const isReady = (state) => state.connection === 'ready';

export function mount(container, ctx) {
  ensureStylesheet('css/pages/keyboard.css');
  const { store, ui } = ctx;
  const { el } = ui;
  let ready = isReady(store.getState());
  const keyButtons = [];

  const textarea = el('textarea', {
    className: 'keyboard-text',
    attrs: { rows: 1, 'aria-label': TEXT.entry, placeholder: TEXT.placeholder, enterkeyhint: 'send', autocomplete: 'off' },
  });
  const note = el('p', { className: 'keyboard-note', attrs: { role: 'status' } });
  const sendButton = ui.button({ label: TEXT.send, tone: 'accent', onClick: () => sendBuffer(), className: 'keyboard-send' });
  const backButton = ui.button({ label: TEXT.backspace, tone: 'neutral', onClick: () => backspace() });
  const entry = el('section', { className: 'keyboard-entry' },
    textarea,
    note,
    el('div', { className: 'keyboard-actions' }, sendButton, backButton));

  const keyButton = (label, onPress) => {
    const node = ui.press(el('button', {
      className: 'key',
      text: label,
      attrs: { type: 'button', disabled: !ready },
      on: { click: onPress },
    }));
    keyButtons.push(node);
    return node;
  };
  const group = (title, buttons) => el('section', { className: 'keyboard-group' },
    el('h2', { className: 'keyboard-group-title', text: title }),
    el('div', { className: 'key-grid' }, buttons));

  const keyGroups = [
    group(TEXT.media, MEDIA_KEYS.map((m) => keyButton(m.label, () => sendKey([], m.key)))),
    group(TEXT.special, SPECIAL_KEYS.map(([label, key]) => keyButton(label, () => sendKey([], key)))),
    group(TEXT.shortcuts, SHORTCUTS.map((s) => keyButton(s.label, () => sendKey(s.modifiers, s.key)))),
  ];
  const keys = el('div', { className: 'keyboard-keys' }, keyGroups);
  const root = el('div', { className: 'keyboard', attrs: { 'data-arrangement': keyboardArrangement(globalThis.innerWidth, globalThis.innerHeight) } },
    entry, keys);
  container.appendChild(root);

  function setReady(next) {
    ready = next;
    for (const button of keyButtons) button.disabled = !ready;
    backButton.disabled = !ready;
    refresh();
  }

  function refresh() {
    const limit = textLimitState(textarea.value);
    sendButton.disabled = !ready || textarea.value.length === 0 || limit !== 'ok';
    note.textContent = !ready ? TEXT.connect : limit === 'too-long' ? TEXT.tooLong : '';
  }

  function sendKey(modifiers, key) {
    if (ready) store.sendInput(keyChordEvent(modifiers, key));
  }

  function sendBuffer() {
    if (!ready || textLimitState(textarea.value) !== 'ok') return;
    const text = sendTextAction(textarea.value);
    if (text === null) return;
    // Only clear the entry once the frame really went out, so a dropped send keeps the text.
    if (store.sendInput(textInputEvent(text))) {
      textarea.value = '';
      refresh();
    }
  }

  function backspace() {
    if (!ready) return;
    const action = backspaceAction(textarea.value);
    if (action.kind === 'edit') {
      textarea.value = action.text;
      refresh();
    } else {
      store.sendInput(keyChordEvent([], 'backspace'));
    }
  }

  function layout() {
    root.setAttribute('data-arrangement', keyboardArrangement(globalThis.innerWidth, globalThis.innerHeight));
    const columns = keyGridColumns(keys.clientWidth);
    for (const grid of root.querySelectorAll('.key-grid')) grid.style.setProperty('--key-cols', String(columns));
  }

  const onInput = () => refresh();
  const onKeydown = (event) => {
    // Enter sends, like the Send key on the phone keyboard. Shift+Enter starts a new line.
    if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      sendBuffer();
    }
  };
  textarea.addEventListener('input', onInput);
  textarea.addEventListener('keydown', onKeydown);

  const unsubscribe = store.subscribe((state) => setReady(isReady(state)));
  const observer = typeof ResizeObserver === 'function' ? new ResizeObserver(layout) : null;
  observer?.observe(keys);
  globalThis.addEventListener('resize', layout);
  // When the phone keyboard opens, bring the entry (and its Send button) to the top of what is visible.
  const stopViewport = followVisualViewport(globalThis, () => {
    if (globalThis.document.activeElement === textarea) entry.scrollIntoView({ block: 'start' });
  });

  layout();
  refresh();

  return {
    unmount() {
      unsubscribe();
      observer?.disconnect();
      globalThis.removeEventListener('resize', layout);
      stopViewport();
      textarea.removeEventListener('input', onInput);
      textarea.removeEventListener('keydown', onKeydown);
      container.replaceChildren();
    },
  };
}
