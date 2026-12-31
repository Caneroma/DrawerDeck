// The small text of the keys as drawn in step 42: a name at least 13 px on a phone, both name and state 12 px under 340 wide.
// Checked as far as Node can read the rules in css/client.css.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/client.css', import.meta.url)), 'utf8');

test('a name of a panel key is 13 px at least, and 12 px on a tile under 66 px (the drawing, step 42)', () => {
  const small = CSS.indexOf('@container tile (max-width: 65.99px) {');
  const end = CSS.indexOf('\n}', small);
  for (const m of CSS.matchAll(/\.new \.panel \.grid\.short \.key \.nm \{ font-size: (\d+(?:\.\d+)?)px/g)) {
    const inSmall = m.index > small && m.index < end;
    assert.ok(Number(m[1]) >= (inSmall ? 12 : 13) && (!inSmall || Number(m[1]) === 12), `a name at ${m[1]} px`);
  }
});

test('under 340 wide the name and the state word of a key are 12 px', () => {
  const at = CSS.indexOf('@media (max-width: 339px) {\n  .new .panel .grid.short .key .nm');
  assert.ok(at >= 0, 'a rule for under 340 wide');
  const rule = CSS.slice(at, CSS.indexOf('\n}', at));
  assert.match(rule, /\.key \.st/);
  assert.match(rule, /font-size:\s*12px/);
});
