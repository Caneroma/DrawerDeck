// The logos of the AI programs: the one table that names the file of each program. Pure: no DOM, no network.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { logoOf } from '../../public/js/look/logos.js';

test('a program with a logo gets its file, by the start of the name the PC sends', () => {
  assert.equal(logoOf('Claude Code'), '/logos/claude.png');
  assert.equal(logoOf('claude'), '/logos/claude.png');
  assert.equal(logoOf('Codex'), '/logos/codex.png');
  assert.equal(logoOf('OpenCode'), '/logos/opencode.png');
  assert.equal(logoOf('Antigravity'), '/logos/antigravity.png');
  assert.equal(logoOf('  OpenCode  '), '/logos/opencode.png');
});

test('a name without a logo, an empty name or a name that only contains one gets null', () => {
  assert.equal(logoOf('Visual Studio Code'), null);
  assert.equal(logoOf('Some claude'), null);
  assert.equal(logoOf(''), null);
  assert.equal(logoOf(null), null);
  assert.equal(logoOf(undefined), null);
});
