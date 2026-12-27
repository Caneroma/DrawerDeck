// The AI chats on the PC page that cannot be pressed lie flat (picture phone-pc.png of the step-35 drawing): the face sits down
// into its lip, the face is #1B253A with no light and no edge, the words are soft and the lamp is gone; the key keeps its height.
// The rules are in client.css, as far as Node can check them without a page. Tested in web/test/deck/chat-flat-css.test.js.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/client.css', import.meta.url)), 'utf8');
const FLAT = '.new .chatgrid > .chat:not(button)';

test('a chat on the PC page that is not a button lies flat: the face goes down into its lip, the same height', () => {
  assert.match(CSS, new RegExp(`${FLAT.replace(/[.>:()]/g, '\\$&')} \\{[^}]*--y: var\\(--lip\\)`));
});

test('a flat chat has no light, no edge and no lamp, and its face is #1B253A', () => {
  assert.match(CSS, /\.new \.chatgrid > \.chat:not\(button\)::before \{ display: none; \}/);
  assert.match(CSS, /\.new \.chatgrid > \.chat:not\(button\) \.cap \{ background: #1B253A; color: var\(--soft\); box-shadow: none; \}/);
  assert.match(CSS, /\.new \.chatgrid > \.chat:not\(button\) \.lamp \{ display: none; \}/);
});

test('the words of a flat chat are soft', () => {
  assert.match(CSS, /\.new \.chatgrid > \.chat:not\(button\) \.(an|task|doing)/);
});
