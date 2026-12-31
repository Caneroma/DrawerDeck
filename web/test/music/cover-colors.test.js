import { test } from 'node:test';
import assert from 'node:assert/strict';
import { coverColor, cardColors } from '../../public/js/music/cover-colors.js';

const pixels = (...colors) => new Uint8ClampedArray(colors.flatMap(([r, g, b, n]) => Array(n).fill([r, g, b, 255]).flat()));

test('a cover of one color gives its hue, and a strong one', () => {
  const c = coverColor(pixels([200, 30, 30, 1600]));
  assert.ok(c.h < 5 || c.h > 355, String(c.h));
  assert.ok(c.s > 50 && c.s <= 62, String(c.s));
});

test('the strongest hue wins, not the average of all', () => {
  const c = coverColor(pixels([30, 60, 220, 900], [220, 160, 30, 500], [250, 250, 250, 200]));
  assert.ok(c.h > 215 && c.h < 240, String(c.h));
});

test('black and white, grey and white covers stay grey-blue', () => {
  for (const cover of [pixels([0, 0, 0, 800], [255, 255, 255, 800]), pixels([128, 128, 128, 1600]), pixels([255, 255, 255, 1600])]) {
    assert.deepEqual(coverColor(cover), { h: 220, s: 22 });
  }
});

// the contrast of two colors, as WCAG counts it
function rgb(css) {
  const [h, s, l] = css.match(/[\d.]+/g).map(Number);
  const a = (s / 100) * Math.min(l / 100, 1 - l / 100);
  return [0, 8, 4].map((n) => { const k = (n + h / 30) % 12; return l / 100 - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)); });
}
const light = (c) => { const [r, g, b] = c.map((v) => (v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4)); return .2126 * r + .7152 * g + .0722 * b; };
const contrast = (a, b) => (Math.max(light(a), light(b)) + .05) / (Math.min(light(a), light(b)) + .05);

test('for every hue: white text reads on the card, the dark sign reads on Play', () => {
  const white = [1, 1, 1];
  for (let h = 0; h < 360; h += 1) {
    for (let s = 0; s <= 62; s += 1) {
      const c = cardColors({ h, s });
      for (const ground of ['--m-ground', '--m-deep']) assert.ok(contrast(white, rgb(c[ground])) >= 4.5, `${ground} at ${h} ${s}`);
      assert.ok(contrast(rgb(c['--m-deep']), rgb(c['--m-light'])) >= 4.5, `play at ${h} ${s}`);
      assert.ok(contrast(white, rgb(c['--m-key'])) >= 3, `key at ${h} ${s}`);
    }
  }
});

// the words on top of the picture itself: the veil over a white cover still carries white text
test('the veil and the top shade keep white text readable over a white cover', () => {
  const over = (css, alpha) => rgb(css).map((v) => v * alpha + (1 - alpha));
  for (let h = 0; h < 360; h += 1) {
    const c = cardColors({ h, s: 62 });
    for (const name of ['--m-veil', '--m-top']) {
      const alpha = Number(c[name].match(/\/ ([\d.]+)/)[1]);
      assert.ok(contrast([1, 1, 1], over(c[name], alpha)) >= 4.5, `${name} at ${h}`);
    }
  }
});
