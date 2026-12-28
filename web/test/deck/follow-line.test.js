// The header's follow line: shown at once, told to listeners, and gone after its time.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createFollowLine } from '../../public/js/deck/follow-line.js';

test('the words show at once, are told to listeners, and go after the time', async () => {
  const line = createFollowLine({ ms: 15 });
  const heard = [];
  line.subscribe((w) => heard.push(w));
  assert.equal(line.current(), null);
  line.show('Follows OBS Studio');
  assert.equal(line.current(), 'Follows OBS Studio');
  await new Promise((r) => setTimeout(r, 40));
  assert.equal(line.current(), null);
  assert.deepEqual(heard, ['Follows OBS Studio', null]);
});

test('a second line replaces the first and starts its time again', async () => {
  const line = createFollowLine({ ms: 30 });
  line.show('Follows OBS Studio');
  await new Promise((r) => setTimeout(r, 20));
  line.show('Follows Spotify');
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(line.current(), 'Follows Spotify');
});
