// The steps sheet's rules in css/new-buttons.css, as far as Node can check them: the words of a step that did not run are soft
// text (5 to 1 or more on the sheet's panel, docs/design.md section 11) with no opacity; the list of steps is the only part that
// scrolls, with the title, the PC's sentence, "Nothing ran." and the buttons always in view; a soft edge shows there is more.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/new-buttons.css', import.meta.url)), 'utf8');
const SOFT = '#A3B0CB', PANEL = '#1B2740';

function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const contrast = (a, b) => { const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
// the declarations of the first rule whose selector is exactly `selector`
function rule(selector) {
  const at = CSS.indexOf(`${selector} {`);
  return at < 0 ? '' : CSS.slice(at, CSS.indexOf('}', at) + 1);
}

test('the soft words of a step that did not run are at least 5 to 1 on the panel', () => {
  assert.ok(contrast(SOFT, PANEL) >= 5, `soft on the panel is ${contrast(SOFT, PANEL).toFixed(2)}`);
  assert.match(rule('.new .srow.off b') + rule('.new .srow.off span'), /color: var\(--soft\)/, 'the name and the note take the soft colour');
});

test('a step that did not run is not faded: no opacity on its row', () => {
  assert.doesNotMatch(rule('.new .srow.off'), /opacity/);
});

test('the list of steps scrolls by itself; the title, the sentence and the buttons stay in view', () => {
  const list = rule('.new .slist');
  assert.match(list, /overflow-y: auto/, 'the list scrolls');
  assert.match(list, /min-height: 0/, 'it may shrink under the sheet\'s height');
  assert.match(list, /flex: 1 1 auto/, 'it takes the room the rest leaves');
  assert.match(rule('.new .steps-body'), /display: flex/, 'the sheet\'s body is a column');
  assert.match(CSS, /\.new \.sheet:has\(\.steps-body\) \.body \{[^}]*overflow: hidden/, 'the sheet\'s own body does not scroll the buttons away');
});

test('a soft edge shows where the list has more above or below', () => {
  assert.match(CSS, /\.new \.slist\.more-below \{[^}]*mask-image/, 'more below');
  assert.match(CSS, /\.new \.slist\.more-above \{[^}]*mask-image/, 'more above');
});
