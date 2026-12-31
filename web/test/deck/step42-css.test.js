// The look of the step 42 pieces as far as Node can read css/client.css and css/look.css: the line over the foot of the deck,
// its sheet's words in the drawing's size, and the amber ring of an on-air line the PC cannot see.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CLIENT = readFileSync(fileURLToPath(new URL('../../public/css/client.css', import.meta.url)), 'utf8');
const LOOK = readFileSync(fileURLToPath(new URL('../../public/css/look.css', import.meta.url)), 'utf8');
const ruleAt = (css, selector) => {
  const at = css.indexOf(selector);
  assert.ok(at >= 0, `a rule for ${selector}`);
  return css.slice(at, css.indexOf('}', at) + 1);
};

test('the line over the foot of the deck is absolute, 12 px from the sides and the foot, and hidden when it has no words', () => {
  const rule = ruleAt(CLIENT, '.new .t-line { position: absolute;');
  assert.match(rule, /bottom: 12px/);
  assert.match(rule, /left: 12px; right: 12px/);
  assert.match(ruleAt(CLIENT, '.new .t-line[hidden]'), /display: none/);
});

test('the sheet of a failed press has the drawing\'s sizes: title 22 px, words 16 px', () => {
  assert.match(ruleAt(CLIENT, '.new .t-sheet h2'), /font-size: 22px/);
  assert.match(ruleAt(CLIENT, '.new .t-sheet p {'), /font-size: 16px/);
});

test('an on-air line the PC cannot see is an amber hollow ring', () => {
  assert.match(ruleAt(CLIENT, '.new .dot.unseen'), /border: 2px solid #FFBE55/);
  assert.match(LOOK, /\.new \.slashed \.ic::after/);
});

test('the line across a switch that is off runs from the top left to the bottom right, as long as the picture', () => {
  const rule = ruleAt(LOOK, '.new .slashed .ic::after');
  assert.match(rule, /rotate\(45deg\)/);
  assert.match(rule, /left:\s*0;\s*right:\s*0/);
  assert.match(rule, /height:\s*2px/);
  assert.match(rule, /box-shadow:\s*0 0 0 2px var\(--cut, var\(--d\)\)/);
});
