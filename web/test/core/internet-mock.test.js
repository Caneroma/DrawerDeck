// The pretended Internet tiles (`?mockState=internet`): Works, Slow and No internet, each 1 by 1 and 2 by 1; each has a reading.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { internetMacros } from '../../public/js/core/mock-data.js';
import { infoPictureOf } from '../../public/js/deck/info-model.js';

test('the Internet tiles are info tiles of the Internet kind, 1 and 2 wide, with a reading in each of the three states', () => {
  const { macros, states } = internetMacros(0);
  assert.equal(macros.length, 6);
  assert.ok(macros.every((m) => m.infoOf === 'internet' && m.control === 'CONTROL_INFO'));
  assert.deepEqual([...new Set(macros.map((m) => m.wide))].sort(), [1, 2]);
  const tones = new Set(states.map((s) => s.info.tone));
  assert.deepEqual([...tones].sort(), ['INFO_TONE_FAILED', 'INFO_TONE_GOOD', 'INFO_TONE_WAITS']);
  assert.equal(states.length, macros.length);
  assert.equal(infoPictureOf('internet'), 'globe');
});
