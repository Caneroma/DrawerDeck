// A picture that is an image (a program's logo, a button's own picture) goes in the icon's place as an <img>, once for each
// source; with no source the named picture is drawn as before. Tested on a fake DOM.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { fakeDocument } from '../fake-dom.js';

globalThis.document = fakeDocument;
const { drawLogo, deckKey } = await import('../../public/js/look/core.js');

test('a logo goes in as an image with its source, and stays the same element while the source is the same', () => {
  const el = fakeDocument.createElement('span');
  drawLogo(el, '/logos/claude.png', 'asterisk');
  const [img] = el.children;
  assert.equal(img.tagName, 'IMG');
  assert.equal(img.getAttribute('src'), '/logos/claude.png');
  assert.equal(img.getAttribute('alt'), '');
  drawLogo(el, '/logos/claude.png', 'asterisk');
  assert.equal(el.children[0], img);
});

test('without a source the named picture is drawn, and an image is taken out again', () => {
  const el = fakeDocument.createElement('span');
  drawLogo(el, '/logos/codex.png', 'brain');
  drawLogo(el, null, 'star');
  assert.equal(el.dataset.n, 'star');
  assert.match(el.innerHTML, /^<svg/);   // the page replaces the image with the picture's markup
});

test('a key with a picture from the PC shows it in its icon place, and the stand-in without one', () => {
  const key = deckKey({ id: 'p1', name: 'Firefox', color: 'coral', icon: 'globe', state: 'ready', art: '/pic/p1.png' });
  const ic = key.querySelector('.ic');
  assert.equal(ic.children[0].tagName, 'IMG');
  assert.equal(ic.children[0].getAttribute('src'), '/pic/p1.png');
  key.update({ id: 'p1', name: 'Firefox', color: 'coral', icon: 'globe', state: 'ready', art: null });
  assert.equal(ic.dataset.n, 'globe');
  assert.match(ic.innerHTML, /^<svg/);
});

test('a program logo on a card gets the plate class; a picture of a button does not', () => {
  const el = fakeDocument.createElement('span');
  drawLogo(el, '/logos/claude.png', 'asterisk', 'plate');
  assert.equal(el.children[0].className, 'plate');
  const key = fakeDocument.createElement('span');
  drawLogo(key, '/pic/p1.png', 'globe');
  assert.equal(key.children[0].className, '');
});

test('a name with a program\'s logo has the logo in front; a name without one is text only, and a name is set once', async () => {
  const { setNamed, nameNodes } = await import('../../public/js/look/core.js');
  const el = fakeDocument.createElement('b');
  setNamed(el, 'OpenCode Go');
  const [img, text] = el.children;
  assert.equal(img.tagName, 'IMG');
  assert.equal(img.className, 'lg-name');
  assert.equal(img.getAttribute('src'), '/logos/opencode.png');
  assert.equal(text, 'OpenCode Go');
  setNamed(el, 'OpenCode Go');
  assert.equal(el.children[0], img);
  const plain = fakeDocument.createElement('b');
  setNamed(plain, 'Local models');
  assert.deepEqual(plain.children, ['Local models']);
  const [claudeImg, claudeText] = nameNodes('Claude');
  assert.equal(claudeImg.className, 'lg-name');
  assert.equal(claudeText, 'Claude');
});
