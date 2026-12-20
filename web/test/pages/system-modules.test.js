import { test } from 'node:test';
import assert from 'node:assert/strict';

test('the Usage and System page modules load in plain Node without a DOM', async () => {
  const usage = await import('../../public/js/pages/usage.js');
  const system = await import('../../public/js/pages/system.js');
  assert.equal(typeof usage.mount, 'function');
  assert.equal(typeof system.mount, 'function');
});
