import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TABS, tabFromHash, hashFor, pagesOfTab, pageFor, tabShown, showsChoice } from '../../public/js/ui/frame.js';
import { ICONS } from '../../public/js/look/icons.js';

test('the media tab is called Media and has the play picture, filled and outlined', () => {
  const tab = TABS.find((t) => t.id === 'music');
  assert.deepEqual([tab.label, tab.icon], ['Media', 'play']);
  assert.ok(ICONS[tab.icon] && ICONS[`${tab.icon}:o`]);
});

test('the four tabs, in order', () => {
  assert.deepEqual(TABS.map((t) => t.id), ['deck', 'music', 'touch', 'pc']);
  assert.deepEqual(TABS.map((t) => t.hash), ['#/', '#/music', '#/touch', '#/pc']);
});

test('a hash names its tab; unknown hashes and settings go to the Deck', () => {
  assert.equal(tabFromHash('#/'), 'deck');
  assert.equal(tabFromHash(''), 'deck');
  assert.equal(tabFromHash('#/music'), 'music');
  assert.equal(tabFromHash('#/touch'), 'touch');
  assert.equal(tabFromHash('#/pc'), 'pc');
  assert.equal(tabFromHash('#/macros'), 'deck');
  assert.equal(tabFromHash('#/settings'), 'deck');
});

test('hashFor gives the hash of a tab', () => {
  assert.equal(hashFor('deck'), '#/');
  assert.equal(hashFor('pc'), '#/pc');
});

test('each tab takes the pages the PC allows, in its own order', () => {
  const all = ['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad'];
  assert.deepEqual(pagesOfTab('music', all), ['media']);
  assert.deepEqual(pagesOfTab('touch', all), ['touchpad', 'keyboard']);
  assert.deepEqual(pagesOfTab('touch', ['keyboard']), ['keyboard']);
  assert.deepEqual(pagesOfTab('pc', ['usage', 'system']), ['system', 'usage']);
  assert.deepEqual(pagesOfTab('deck', all), []);
});

test('a tab without an allowed page is hidden; the Deck is always there', () => {
  assert.equal(tabShown('music', []), false);
  assert.equal(tabShown('music', ['media']), true);
  assert.equal(tabShown('touch', ['system']), false);
  assert.equal(tabShown('deck', []), true);
});

test('the choice above a page shows only when the PC allows both of its pages', () => {
  assert.equal(showsChoice('touch', ['touchpad', 'keyboard']), true);
  assert.equal(showsChoice('touch', ['keyboard']), false);
  assert.equal(showsChoice('pc', ['system']), false);
  assert.equal(showsChoice('music', ['media']), false);
});

test('pageFor takes the chosen page, or the first one the PC allows', () => {
  assert.equal(pageFor('touch', ['touchpad', 'keyboard'], 0), 'touchpad');
  assert.equal(pageFor('touch', ['touchpad', 'keyboard'], 1), 'keyboard');
  assert.equal(pageFor('touch', ['keyboard'], 0), 'keyboard');
  assert.equal(pageFor('touch', ['keyboard'], 1), 'keyboard');
  assert.equal(pageFor('music', ['media'], 0), 'media');
  assert.equal(pageFor('music', [], 0), null);
  assert.equal(pageFor('deck', [], 0), null);
});
