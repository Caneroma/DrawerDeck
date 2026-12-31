// A button's picture from the PC (GetMacroIcon): asked once for each icon hash, kept as a URL, the old one let go when the
// hash changes, nothing asked while the PC is away, a failed request asked again later. Which keys take it: wantsArt and
// keyArtOf. Tested with fakes, no PC needed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createArtCache, wantsArt, keyArtOf, RETRY_MS } from '../../public/js/deck/art-model.js';

const tick = () => new Promise((resolve) => setImmediate(resolve));
const HASH = '0123456789abcdef', OTHER = 'fedcba9876543210';
const PNG = { mime: 'image/png', data: new Uint8Array([1]) };

// A cache with fakes: `answers(id, hash)` gives the icon (or null), or a promise of it; `log` keeps each request and each release.
function rig({ answers = () => PNG, online = true, clock = { t: 0 } } = {}) {
  const log = { asked: [], released: [], painted: 0 };
  let urls = 0;
  const state = { online };
  const artOf = createArtCache({
    fetchIcon: (id, hash) => { log.asked.push(`${id}:${hash}`); return Promise.resolve(answers(id, hash)); },
    toUrl: () => `blob:${++urls}`,
    release: (url) => log.released.push(url),
    online: () => state.online,
    paint: () => { log.painted += 1; },
    now: () => clock.t,
  });
  return { artOf, log, state, clock };
}

test('a button with an icon hash is asked for its picture once, and shows it after the paint', async () => {
  const { artOf, log } = rig();
  const m = { id: 'obs', icon: '', iconHash: HASH };
  assert.equal(artOf(m), null);                  // the first draw: the caller shows the stand-in
  await tick();
  assert.equal(log.painted, 1);
  assert.equal(artOf(m), 'blob:1');
  assert.equal(artOf(m), 'blob:1');
  assert.deepEqual(log.asked, [`obs:${HASH}`]);  // one request for the hash, however often it is drawn
});

test('a button with no icon hash is never asked', async () => {
  const { artOf, log } = rig();
  assert.equal(artOf({ id: 'a', icon: '', iconHash: '' }), null);
  assert.equal(artOf({ id: 'b', icon: ':star' }), null);
  await tick();
  assert.deepEqual(log.asked, []);
});

test('a game tile with an icon of its own still gets its picture (artOf does not ask about the icon)', async () => {
  const { artOf, log } = rig();
  const game = { id: 'steam', icon: ':game-controller', iconHash: HASH };
  assert.equal(artOf(game), null);
  await tick();
  assert.equal(artOf(game), 'blob:1');
  assert.deepEqual(log.asked, [`steam:${HASH}`]);
});

test('a key or a level card takes the PC picture only when the button has no icon of its own', () => {
  assert.equal(wantsArt({ icon: '', iconHash: HASH }), true);
  assert.equal(wantsArt({ icon: '   ', iconHash: HASH }), true);
  assert.equal(wantsArt({ icon: ':game-controller', iconHash: HASH }), false);
  assert.equal(wantsArt({ icon: 'D', iconHash: HASH }), false);
  assert.equal(wantsArt({ icon: '', iconHash: '' }), false);
  assert.equal(wantsArt(null), false);
});

test('a key shows its picture where the view shows the button\'s own picture, and not on a warning, a crossed picture, a steps line or a game with its own icon', () => {
  const macro = { id: 'p1', icon: '', iconHash: HASH };
  const art = () => 'blob:logo';
  // running: the view keeps the button's picture
  assert.equal(keyArtOf(art, macro, { icon: 'globe', state: 'running' }, 'globe'), 'blob:logo');
  // at rest after a failed press: the picture is back
  assert.equal(keyArtOf(art, macro, { icon: 'globe', state: 'ready', warn: true }, 'globe'), 'blob:logo');
  // failed: the warning replaces the picture
  assert.equal(keyArtOf(art, macro, { icon: 'warning', state: 'failed' }, 'globe'), null);
  // a switch that is off: the picture is crossed out
  assert.equal(keyArtOf(art, macro, { icon: 'microphone-slash', state: 'off' }, 'microphone'), null);
  assert.equal(keyArtOf(art, macro, { icon: 'headphones', slash: true, state: 'off' }, 'headphones'), null);
  // a steps button: its own line of steps shows its picture
  assert.equal(keyArtOf(art, macro, { icon: 'globe', state: 'ready' }, 'globe', 'running'), null);
  // a game's own icon: the key keeps its icon
  assert.equal(keyArtOf(art, { icon: ':game-controller', iconHash: HASH }, { icon: 'game-controller' }, 'game-controller'), null);
});

test('a changed icon hash asks for the new picture and lets the old one go', async () => {
  const { artOf, log } = rig();
  artOf({ id: 'obs', icon: '', iconHash: HASH });
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), 'blob:1');
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: OTHER }), null);   // until the new one is there
  assert.deepEqual(log.released, ['blob:1']);
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: OTHER }), 'blob:2');
  assert.deepEqual(log.asked, [`obs:${HASH}`, `obs:${OTHER}`]);
});

test("a picture that answers late, for a hash that is no longer the button's, is not shown", async () => {
  const pending = {};
  const { artOf } = rig({ answers: (id, hash) => new Promise((resolve) => { pending[hash] = resolve; }) });
  artOf({ id: 'obs', icon: '', iconHash: HASH });
  artOf({ id: 'obs', icon: '', iconHash: OTHER });
  pending[HASH](PNG);
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: OTHER }), null);
  pending[OTHER](PNG);
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: OTHER }), 'blob:1');
});

test('a failed request shows the stand-in and is asked again only after the retry time', async () => {
  const clock = { t: 1000 };
  let answer = null;
  const { artOf, log } = rig({ answers: () => answer, clock });
  artOf({ id: 'obs', icon: '', iconHash: HASH });
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), null);
  clock.t += RETRY_MS - 1;
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), null);
  assert.equal(log.asked.length, 1);
  clock.t += 1;
  answer = PNG;
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), null);
  await tick();
  assert.equal(log.asked.length, 2);
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), 'blob:1');
});

test('while the PC is away nothing is asked, and the picture is asked for when it is back', async () => {
  const { artOf, log, state } = rig({ online: false });
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), null);
  await tick();
  assert.deepEqual(log.asked, []);
  state.online = true;
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), null);
  await tick();
  assert.equal(artOf({ id: 'obs', icon: '', iconHash: HASH }), 'blob:1');
  assert.deepEqual(log.asked, [`obs:${HASH}`]);
});
