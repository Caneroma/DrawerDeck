// The lines of a 1x1 name (deck/small-name.js puts each line in a span.ln) are blocks on every key, not only in a panel: as
// inline spans two lines run together ("Discordmic"). Checked as far as Node can read the rules in css/client.css.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const CSS = readFileSync(fileURLToPath(new URL('../../public/css/client.css', import.meta.url)), 'utf8');

test('each line of a 1x1 name is a block on any key, one line, cut with … at its end', () => {
  const at = CSS.indexOf('.new .nm > .ln {');
  assert.ok(at >= 0, 'a rule for .new .nm > .ln');
  const rule = CSS.slice(at, CSS.indexOf('}', at) + 1);
  assert.match(rule, /display:\s*block/);
  assert.match(rule, /white-space:\s*nowrap/);
  assert.match(rule, /text-overflow:\s*ellipsis/);
});

test('the rule for the lines is not only for a panel: a phone key without one runs its lines together', () => {
  assert.equal(CSS.includes('.new .panel .nm > .ln'), false);
});

test('no rule for a key\'s name spans turns the lines of a 1x1 name back inline', () => {
  const NB = readFileSync(fileURLToPath(new URL('../../public/css/new-buttons.css', import.meta.url)), 'utf8');
  for (const css of [CSS, NB]) {
    for (const m of css.matchAll(/([^{}]*\.nm > span[^{}]*)\{([^}]*)\}/g)) {
      if (/display:\s*inline(?!-)/.test(m[2])) assert.match(m[1], /:not\(\.ln\)/, m[1].trim());
    }
  }
});
