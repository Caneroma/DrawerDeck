// A waiting ask is an alert by itself: while an ask waits, a waiting alert of its source stands in the alerts, made on the
// page; the PC's own waiting alert of the same program is then left out; several asks are one alert with the oldest time.
// Once no ask waits, the PC's alerts are as they were. Pure.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { alertsWithAsks, ASK_ALERT_ID } from '../../public/js/deck/ask-alert.js';

const ask = (id, since, more = {}) => ({ id, source: 'Claude', title: 'Fix', project: 'web-shop', sinceMs: since, leftMs: 60000, command: { command: 'ls', says: '' }, ...more });
const ended = (id) => ({ id, ended: { outcome: 'ASK_ALLOWED' } });
const pcChat = (id, source = 'Claude Code', needsYou = true) => ({ id, source, what: needsYou ? 'waits' : 'done', name: 'Fix', needsYou, sinceMs: 5 });
const pcButton = (id) => ({ id, source: 'Button', what: 'failed', name: 'Back up', needsYou: false, sinceMs: 9 });

test('no ask waits: the PC\'s alerts are as they were, the same list', () => {
  const pc = [pcButton(2)];
  assert.equal(alertsWithAsks(pc, null), pc);
  assert.equal(alertsWithAsks(pc, { asks: [ended('a')] }), pc);
  assert.equal(alertsWithAsks(null, { asks: [] }), null);
});

test('a waiting ask with no alert from the PC is a waiting alert of its source, at the time it started', () => {
  const out = alertsWithAsks(null, { asks: [ask('a', 4000)] });
  assert.deepEqual(out, [{ id: ASK_ALERT_ID, source: 'Claude', what: 'waits', name: '', needsYou: true, sinceMs: 4000 }]);
});

test('the PC\'s waiting alert of the same program is left out, the others stay', () => {
  const pc = [pcChat(7), pcButton(2)];
  const out = alertsWithAsks(pc, { asks: [ask('a', 4000)] });
  assert.equal(out.filter((a) => a.what === 'waits').length, 1, 'one waiting alert');
  assert.equal(out.find((a) => a.what === 'waits').id, ASK_ALERT_ID);
  assert.ok(out.some((a) => a.id === 2), 'the button alert stays');
});

test('a waiting alert of another program stays beside the one of the ask', () => {
  const pc = [pcChat(8, 'OpenCode')];
  const out = alertsWithAsks(pc, { asks: [ask('a', 4000)] });
  assert.equal(out.length, 2);
  assert.ok(out.some((a) => a.id === 8));
});

test('several asks are one alert, its time the oldest one\'s', () => {
  const out = alertsWithAsks(null, { asks: [ask('a', 9000), ask('b', 3000), ended('c')] });
  assert.equal(out.length, 1);
  assert.equal(out[0].sinceMs, 3000);
});

test('when the last ask has ended, the PC\'s own alert is there again as it was', () => {
  const pc = [pcChat(7), pcButton(2)];
  assert.deepEqual(alertsWithAsks(pc, { asks: [ended('a')] }), pc);
});
