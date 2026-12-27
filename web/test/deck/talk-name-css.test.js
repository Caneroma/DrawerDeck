// The talk tile's name at rest, as far as Node can check the rules in css/new-buttons.css: from 100 px on, the line for the
// words is not kept while the tile has no words, so the name stands as low as on the buttons beside it; with words the line
// slides in with the existing movement (the transition of a state line); under 100 px nothing changes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/new-buttons.css', import.meta.url)), 'utf8');
const TALK = readFileSync(fileURLToPath(new URL('../../public/js/deck/talk-tile.js', import.meta.url)), 'utf8');

// the text of the block that opens at `head` (its braces matched), or '' when there is none
function block(head) {
  const start = CSS.indexOf(head);
  if (start < 0) return '';
  let depth = 0;
  for (let i = CSS.indexOf('{', start); i < CSS.length; i++) {
    if (CSS[i] === '{') depth++;
    if (CSS[i] === '}' && --depth === 0) return CSS.slice(start, i + 1);
  }
  return '';
}
// the declarations of the first rule whose selector is exactly `selector`, at the top level of the file or in `scope`
function rule(selector, scope = CSS) {
  const at = scope.indexOf(`${selector} {`);
  if (at < 0) return '';
  return scope.slice(at, scope.indexOf('}', at) + 1);
}

const WIDE = block('@container talk (min-width: 100px)');

test('from 100 px, a talk tile with no words keeps no line for them: the line is zero high, with no margin', () => {
  assert.ok(WIDE, 'a container block for 100 px and more exists');
  const rest = rule('.new .grid.short .key.talk.two:not(.worded) .st', WIDE);
  assert.ok(rest, 'the rest rule of the words line is in the 100 px block');
  assert.match(rest, /max-height: 0/, 'the line has no height at rest');
  assert.match(rest, /min-height: 0/, 'nothing keeps its minimum height at rest');
  assert.match(rest, /margin-top: 0/, 'no gap above the line at rest');
});

test('with words, the line slides in: its height moves by a transition, as a state line does', () => {
  const words = rule('.new .grid.short .key.talk.two .st', WIDE);
  assert.ok(words, 'the words rule is in the 100 px block');
  assert.match(words, /max-height: 2\.5em/, 'the line may grow to two lines of words');
  assert.match(words, /transition: max-height \.2s var\(--ease\), min-height \.2s var\(--ease\), margin \.2s var\(--ease\)/, 'max-height, min-height and margin move over .2s');
});

test('under 100 px the words line is as it was: no rule of the 100 px block reaches the small tile', () => {
  const small = block('@container talk (max-width: 99.99px)');
  assert.ok(small, 'the small tile block exists');
  assert.doesNotMatch(small, /max-height: 0/, 'the small tile keeps its line');
});

test('the tile keeps its two class at rest, as the picture and the name rules of a small tile depend on it', () => {
  assert.match(TALK, /classList\.add\('two'\)/, 'talk-tile.js still marks every talk tile with two');
});
