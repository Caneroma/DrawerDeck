// The look of a connection's tile and of its sheet in css/new-buttons.css, as far as Node can check it: a sunk tile with no side and
// no lamp; a soft name and line that are readable on the tile; the outlines of waits (amber) and failed (coral) that the tile and
// its line take; the arrow of a tile with rows; a focus ring for a button; the meter that does not move under reduced motion; and
// the sheet's rows, which stand as the steps' sheet does (a card in the middle of a tablet).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/new-buttons.css', import.meta.url)), 'utf8');
const SOFT = '#A3B0CB', TILE = '#0E1628';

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

test('the soft name and line are at least 4.5 to 1 on the sunk tile', () => {
  assert.ok(contrast(SOFT, TILE) >= 4.5, `soft on the tile is ${contrast(SOFT, TILE).toFixed(2)}`);
  assert.match(rule('.new .ctile .cap'), new RegExp(`background: ${TILE}`));
});

test('a tile is sunk: no side, no lift when it is pressed', () => {
  assert.match(rule('.new .ctile::before'), /display: none/);
  assert.match(rule('.new .ctile'), /--lip: 0px/);
  assert.match(rule('.new .ctile.down'), /--y: 0px/);
});

test('a waiting tile has an amber outline and an amber line; a failed one a coral outline and a coral line', () => {
  assert.match(rule('.new .ctile.waits .cap'), /inset 0 0 0 2px #FFBE55/);
  assert.match(rule('.new .ctile.waits .tl'), /color: #FFBE55/);
  assert.match(rule('.new .ctile.failed .cap'), /inset 0 0 0 2px #FF7A66/);
  assert.match(rule('.new .ctile.failed .tl'), /color: #FF7A66/);
});

test('a tile with rows shows its arrow at the bottom right (top right on a 2 by 1) and takes the pointer', () => {
  assert.match(rule('.new .ctile .arr'), /position: absolute/);
  assert.match(rule('.new .ctile.wide .arr'), /top: 9px/);
  assert.match(rule('.new .ctile.rows'), /cursor: pointer/);
});

test('a button tile has a focus ring in the text colour', () => {
  assert.match(rule('.new .ctile[role=button]:focus-visible .cap'), /inset 0 0 0 2px var\(--text\)/);
});

test('the meter grows without a loop, and does not move under reduced motion', () => {
  assert.match(rule('.new .ctile .tmeter i'), /transition: width/);
  assert.match(CSS, /@media \(prefers-reduced-motion: reduce\) \{ \.new \.ctile \.tmeter i \{ transition: none; \} \}/);
});

test('an out of date or off name and value are dimmed, as the drawing says', () => {
  assert.match(rule('.new .ctile[data-s=old] .tv'), /opacity: \.55/);
  assert.match(rule('.new .ctile[data-s=off] .tn'), /opacity: \.6/);
});

test('the rows of the sheet: a waiting row is amber, a later row is dimmed, and the rows stack', () => {
  assert.match(rule('.new .srow.wait .ic'), /#FFBE55/);
  assert.match(rule('.new .srow.todo'), /opacity: \.6/);
  assert.match(rule('.new .srows'), /display: flex/);
});

test('a tile narrower than 84 px has no picture: its arrow stands at the top right, and the value and the line have the whole width', () => {
  const narrow = CSS.slice(CSS.indexOf('@container tile (max-width: 79.99px)'));
  assert.match(narrow, /\.new \.ctile:not\(\.wide\) \.ic \{ display: none; \}/, 'no picture');
  assert.match(narrow, /\.new \.ctile:not\(\.wide\) \.arr \{ top: 4px;/, 'the arrow takes the picture\'s place');
  assert.match(narrow, /\.new \.ctile:not\(\.wide\) \.tv \{ padding-right: 0;/, 'the value has the whole width');
});

test('a longer value is set smaller than a short one, on a tile of 84 px and more and on a narrow one', () => {
  const size = (css) => Number(/font-size: (\d+(?:\.\d+)?)px/.exec(css)?.[1]);
  assert.ok(size(rule('.new .ctile .tv')) > size(rule('.new .ctile:not(.wide).vlong .tv')), 'long is smaller');
  const narrow = CSS.slice(CSS.indexOf('@container tile (max-width: 79.99px)'));
  assert.ok(size(narrow.slice(narrow.indexOf('.new .ctile:not(.wide) .tv {'))) > size(narrow.slice(narrow.indexOf('.new .ctile:not(.wide).vlong .tv {'))), 'narrow long is smaller still');
});

test('the rows sheet: the title and the key stay in sight, and only the rows scroll between them, also on a phone held sideways', () => {
  assert.match(rule('.new .srows'), /overflow-y: auto/);
  assert.match(rule('.new .srows'), /min-height: 0/);
  assert.match(rule('.new .srows'), /flex: 1 1 auto/);
  assert.match(rule('.new .sheet:has(.info-sheet) .body'), /overflow: hidden/, 'the body itself does not scroll the key away');
  assert.doesNotMatch(rule('.new .sheet:has(.info-sheet) .body'), /overflow-y: auto/);
});

test('the sheet is a card in the middle of a tablet, as the steps\' sheet is, and its body scrolls', () => {
  assert.match(CSS, /@media \(min-width: 900px\) and \(min-height: 481px\) \{\s*\.new \.sheet:has\(\.info-sheet\) \{ inset: 0;/);
  assert.match(CSS, /\.new \.sheet:has\(\.info-sheet\) \.body \{ pointer-events: auto; box-sizing: border-box; width: min\(560px/);
});

test('a phone on its side: the rows of the sheet are short enough that the title, the rows and the key stand without a scroll', () => {
  const side = CSS.slice(CSS.indexOf('@media (max-height: 480px) {', CSS.indexOf('.new .ssheet {')));
  assert.match(side, /\.new \.srows \.srow \{ min-height: 40px;/, 'a row is 40 px high on its side');
  assert.match(side, /\.new \.ssheet h2 \{ font-size: 18px; \}/, 'the title is smaller');
});
