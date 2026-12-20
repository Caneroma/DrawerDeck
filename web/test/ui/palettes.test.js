// Theme contrast, count and freshness. Mirrors the Android ContrastTest rules.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { PALETTES, DEFAULT_THEME_ID } from '../../public/js/ui/palettes.js';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../../..');
const themesCss = readFileSync(path.join(root, 'web/public/css/themes.css'), 'utf8');

function rgb(hex) {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function luminance(hex) {
  const [r, g, b] = rgb(hex).map((c) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ratio(a, b) {
  const la = luminance(a);
  const lb = luminance(b);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

// Composite an overlay (colour at alpha) over a solid background.
function over(overlay, background) {
  const top = rgb(overlay.colour);
  const bottom = rgb(background);
  const mixed = top.map((c, i) => Math.round(c * overlay.alpha + bottom[i] * (1 - overlay.alpha)));
  return '#' + mixed.map((c) => c.toString(16).padStart(2, '0')).join('').toUpperCase();
}

test('there are ten palettes, deck first, with unique ids', () => {
  assert.equal(PALETTES.length, 10);
  assert.equal(PALETTES[0].id, DEFAULT_THEME_ID);
  assert.equal(new Set(PALETTES.map((p) => p.id)).size, 10);
});

for (const palette of PALETTES) {
  test(`${palette.name} meets the contrast rules`, () => {
    const c = palette.colours;
    const fills = [c.bg, c.surface, c.raised];
    for (const fill of fills) {
      assert.ok(ratio(c.text, fill) >= 4.5, `text on ${fill}`);
      assert.ok(ratio(c.muted, fill) >= 4.5, `muted on ${fill}`);
      assert.ok(ratio(c.faint, fill) >= 4.5, `faint on ${fill}`);
      assert.ok(ratio(c.accentLabel, fill) >= 4.5, `accent label on ${fill}`);
      const outline = over(palette.overlays.outline, fill);
      assert.ok(ratio(outline, fill) >= 3, `outline on ${fill}`);
    }
    assert.ok(ratio(c.accent, c.bg) >= 4.5, 'accent on background');
    assert.ok(ratio(c.accent, c.surface) >= 4.5, 'accent on surface');
    assert.ok(ratio(c.onAccent, c.accent) >= 4.5, 'on-accent on accent');
    for (const tone of [c.success, c.warning, c.danger, c.info]) {
      assert.ok(ratio(tone, c.surface) >= 4.5, `tone ${tone} on surface`);
    }
    assert.ok(ratio(c.danger, c.raised) >= 4.5, 'danger on raised');
    assert.ok(ratio(c.text, c.highest) >= 4.5, 'text on highest');
    assert.ok(ratio(c.highest, c.raised) >= 1.1, 'pressed fill is visible');
  });
}

test('every palette id has a themes.css block with every variable', () => {
  const variables = ['--bg', '--surface', '--raised', '--highest', '--well', '--text', '--muted',
    '--faint', '--accent', '--accent-dim', '--on-accent', '--accent-label', '--success',
    '--warning', '--danger', '--info', '--hairline', '--hairline-strong', '--outline',
    '--scrim', '--sheet-scrim'];
  for (const palette of PALETTES) {
    const block = themesCss.match(new RegExp(`\\[data-theme="${palette.id}"\\] \\{([^}]*)\\}`));
    assert.ok(block, `block for ${palette.id}`);
    for (const name of variables) {
      assert.match(block[1], new RegExp(`${name}:`), `${name} in ${palette.id}`);
    }
  }
});

test('generated theme files are up to date with Palettes.kt', () => {
  const result = spawnSync('python3', ['-I', path.join(root, 'scripts/gen-web-palettes.py'), '--check'],
    { encoding: 'utf8' });
  if (result.error && result.error.code === 'ENOENT') return; // no python3 on this machine
  assert.equal(result.status, 0, result.stdout + result.stderr);
});
