// The AI chats on the screen, as far as Node can check them without a page: what the screen says when a chat changes
// (once, and only for a change), and that the code that draws chats never writes HTML, logs or stores what a chat says.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { createChatSay } from '../../public/js/deck/chats.js';

const PUBLIC = fileURLToPath(new URL('../../public/js/', import.meta.url));
const CHAT_FILES = ['deck/chats.js', 'deck/chats-model.js', 'deck/chats-watch.js', 'deck/side.js', 'pc/pc.js'];

// A page with one line for screen readers: what is set on it is what a screen reader reads.
function fakeRoot() {
  const say = { textContent: '' };
  return { say, querySelector: (selector) => (selector === '.say' ? say : null) };
}

const view = (id, state, more = {}) => ({ id, name: 'Claude', state, word: { needs: 'Waiting for your answer', done: 'Done, just now', working: 'Working' }[state], ...more });

test('the first list a screen takes says nothing: what was there already is not news', () => {
  const root = fakeRoot();
  const say = createChatSay(root);
  say.update([view(1, 'needs')]);
  assert.equal(root.say.textContent, '');
});

test('a chat that starts to ask is said once, and not again on the next list', () => {
  const root = fakeRoot();
  const say = createChatSay(root);
  say.update([view(1, 'working')]);
  say.update([view(1, 'needs')]);
  assert.equal(root.say.textContent, 'Claude, Waiting for your answer');
  root.say.textContent = '';
  say.update([view(1, 'needs')]);
  say.update([view(1, 'needs')]);
  assert.equal(root.say.textContent, '', 'a list with no change says nothing');
});

test('working changes and a chat that comes and goes are not said', () => {
  const root = fakeRoot();
  const say = createChatSay(root);
  say.update([view(1, 'done')]);
  root.say.textContent = '';
  say.update([view(1, 'working')]);
  assert.equal(root.say.textContent, '');
  say.update([]);
  assert.equal(root.say.textContent, '');
});

test('a screen that is opened again starts from the baseline', () => {
  const root = fakeRoot();
  const say = createChatSay(root);
  say.update([view(1, 'working')]);
  say.reset();
  say.update([view(1, 'done')]);
  assert.equal(root.say.textContent, '');
});

test('the code that draws chats never writes HTML, logs, or stores what a chat says', () => {
  const forbidden = [
    [/innerHTML|outerHTML|insertAdjacentHTML|document\.write/, 'HTML written from text'],
    [/\bhtml\s*:/, 'an html prop'],
    [/\bconsole\./, 'a log line'],
    [/localStorage|sessionStorage|indexedDB|\bcookie\b/, 'browser storage'],
  ];
  for (const file of CHAT_FILES) {
    const source = readFileSync(PUBLIC + file, 'utf8');
    for (const [pattern, what] of forbidden) {
      assert.equal(pattern.test(source), false, `${file} must not contain ${what}`);
    }
  }
});

test('the chat titles are set as text: the keys use setText and the title element is text only', () => {
  const source = readFileSync(PUBLIC + 'deck/chats.js', 'utf8');
  assert.match(source, /setText\(title, v\.title\)/);
  assert.match(source, /class: 'task', dir: 'auto'/, 'a title keeps the direction of its own text');
});
