// The picture of a switch that is off, crossed out: five pictures have one of their own; any other gets its own with one line across.
import { test } from 'node:test';
import assert from 'node:assert/strict';

import { crossedOf } from '../../public/js/deck/crossed.js';

test('microphone, video camera, bell and the two speakers go to their own crossed picture, with no line', () => {
  assert.deepEqual(crossedOf('microphone'), { icon: 'microphone-slash', slash: false });
  assert.deepEqual(crossedOf('video-camera'), { icon: 'video-camera-slash', slash: false });
  assert.deepEqual(crossedOf('bell'), { icon: 'bell-slash', slash: false });
  assert.deepEqual(crossedOf('speaker-high'), { icon: 'speaker-slash', slash: false });
  assert.deepEqual(crossedOf('speaker-low'), { icon: 'speaker-slash', slash: false });
});

test('headphones and any other picture keep their picture and get one line across', () => {
  assert.deepEqual(crossedOf('headphones'), { icon: 'headphones', slash: true });
  assert.deepEqual(crossedOf('hand-palm'), { icon: 'hand-palm', slash: true });
  assert.deepEqual(crossedOf('cow'), { icon: 'cow', slash: true });
});

test('a slashed picture has one line across it, its gap in the cap colour (css/look.css)', async () => {
  const { readFileSync } = await import('node:fs');
  const { fileURLToPath } = await import('node:url');
  const css = readFileSync(fileURLToPath(new URL('../../public/css/look.css', import.meta.url)), 'utf8');
  const at = css.indexOf('.new .slashed .ic::after');
  assert.ok(at >= 0, 'a rule for the line');
  const rule = css.slice(at, css.indexOf('}', at) + 1);
  assert.match(rule, /rotate\(45deg\)/);
  assert.match(rule, /box-shadow:\s*0 0 0 2px var\(--cut, var\(--d\)\)/);
});
