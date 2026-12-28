// A tap on an alert, as the row at the top and the side column pass it on (deck/alerts-sheet.js tapAlert): a release that waits
// for approval opens the sheet of its project's tile when the deck has one, else the alerts' sheet; the other alerts are as they
// were (a button's alert is taken, a chat's goes to the chat). Pure: the store and the sheets are stand-ins.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { tapAlert } from '../../public/js/deck/alerts-sheet.js';

const alert = (id, source, what, name = '', needs = what === 'waits' || what === 'approval') => ({ id, source, what, name, needsYou: needs, sinceMs: 1 });
function stand() {
  const taken = [];
  const store = { clearAlerts: (ids) => { taken.push(ids); return Promise.resolve({ ok: true }); } };
  const calls = { tile: [], list: 0 };
  return {
    store, taken, calls,
    openTile: (a) => { calls.tile.push(a.id); return calls.answer; },
    openList: () => { calls.list += 1; },
  };
}

test('a release that waits: the tile of its project opens, and nothing else', () => {
  const s = stand();
  s.calls.answer = true;
  const release = alert(26, 'GitHub', 'approval', 'drawer-shop 0.3.0', true);
  tapAlert(release, { root: null, store: s.store, openTile: s.openTile, openList: s.openList });
  assert.deepEqual(s.calls.tile, [26]);
  assert.equal(s.calls.list, 0, 'the alerts\' sheet stays shut');
  assert.deepEqual(s.taken, [], 'a waiting alert is never taken by a tap');
});

test('a release that waits and no tile for it: the alerts\' sheet opens, as the row did before', () => {
  const s = stand();
  s.calls.answer = false;
  tapAlert(alert(26, 'GitHub', 'approval', '0.3.0', true), { root: null, store: s.store, openTile: s.openTile, openList: s.openList });
  assert.deepEqual(s.calls.tile, [26]);
  assert.equal(s.calls.list, 1);
  assert.deepEqual(s.taken, []);
});

test('the list\'s own tap has no alerts\' sheet to open: a release with no tile does nothing', () => {
  const s = stand();
  s.calls.answer = false;
  tapAlert(alert(26, 'GitHub', 'approval', '0.3.0', true), { root: null, store: s.store });
  assert.deepEqual(s.taken, []);
});

test('a button\'s alert is taken by a tap, as before', () => {
  const s = stand();
  tapAlert(alert(5, 'Button', 'done', 'Back up', false), { root: null, store: s.store, openTile: s.openTile, openList: s.openList });
  assert.deepEqual(s.taken, [[5]]);
  assert.deepEqual(s.calls.tile, [], 'no tile is asked for an alert that is not a release');
});

test('a GitHub review that waits is not an approval: it does not open a tile', () => {
  const s = stand();
  tapAlert(alert(21, 'GitHub', 'waits', 'website', true), { root: null, store: s.store, openTile: s.openTile, openList: s.openList });
  assert.deepEqual(s.calls.tile, []);
  assert.equal(s.calls.list, 0);
});
