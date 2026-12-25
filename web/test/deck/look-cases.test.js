// The phone's picture and colour rules run the same cases as the PC window (look-cases.json, also read by
// crates/desktop/src/macros/colour.rs and picture.rs). The offered pictures must all be in the picture set.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { nearestColour, pictureFor } from '../../public/js/deck/model.js';
import { ICONS } from '../../public/js/look/icons.js';

const cases = JSON.parse(readFileSync(new URL('./look-cases.json', import.meta.url), 'utf8'));

test('pictureFor: the shared picture cases', () => {
  assert.ok(cases.pictures.length > 10);
  for (const c of cases.pictures) {
    const macro = { icon: c.icon, iconHash: c.siteIcon ? '0123456789abcdef' : '' };
    assert.equal(pictureFor(macro), c.picture, JSON.stringify(c));
  }
});

test('nearestColour: the shared colour cases', () => {
  assert.ok(cases.colours.length > 20);
  for (const c of cases.colours) {
    assert.equal(nearestColour(c.colour), c.name, JSON.stringify(c));
  }
});

test('the page set: each picture is a path', () => {
  assert.ok(Object.keys(ICONS).length > 100);
  for (const name of Object.keys(ICONS)) {
    assert.ok(typeof ICONS[name] === 'string' && ICONS[name].startsWith('<path'), `${name} has no picture`);
  }
});

test('a named picture is carried by name: the PC shows a star for a name it does not have', () => {
  // the phone asks the PC for any valid name; a name the library does not have comes back as a star
  assert.equal(pictureFor({ icon: ':arrow-up' }), 'arrow-up');
  assert.equal(pictureFor({ icon: ':nope', iconHash: '0123456789abcdef' }), 'nope');
  assert.equal(pictureFor({ icon: ':Nope' }), 'star');
});
