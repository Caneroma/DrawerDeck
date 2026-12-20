import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  resetCountdown, windowResetText, usedLabel, countdown, refreshDescription, lockRemainingSeconds,
  statusLabel, statusTone, meterLevel, bannerLevel, isNotAvailable, providerRow, sortProviders,
  refreshTargets, groupLabelFor, providerName, windowName,
} from '../../public/js/pages/usage-format.js';
import { usageText } from '../../public/js/pages/usage-text.js';

const NOW = 1_700_000_000_000;

test('reset countdown handles unknown and past times', () => {
  assert.equal(resetCountdown(0, NOW), 'Reset time unknown');
  assert.equal(resetCountdown(-1, NOW), 'Reset time unknown');
  assert.equal(resetCountdown(NOW, NOW), 'Resetting now');
  assert.equal(resetCountdown(NOW - 1, NOW), 'Resetting now');
});

test('reset countdown rounds seconds up', () => {
  assert.equal(resetCountdown(NOW + 1, NOW), 'Resets in 1s');
  assert.equal(resetCountdown(NOW + 1_000, NOW), 'Resets in 1s');
  assert.equal(resetCountdown(NOW + 1_001, NOW), 'Resets in 2s');
  assert.equal(resetCountdown(NOW + 59_001, NOW), 'Resets in 60s');
});

test('reset countdown formats minutes, hours and days and drops zero units', () => {
  assert.equal(resetCountdown(NOW + 60_000, NOW), 'Resets in 1m');
  assert.equal(resetCountdown(NOW + 3_599_999, NOW), 'Resets in 59m');
  assert.equal(resetCountdown(NOW + 3_600_000, NOW), 'Resets in 1h');
  assert.equal(resetCountdown(NOW + 2 * 3_600_000 + 14 * 60_000, NOW), 'Resets in 2h 14m');
  assert.equal(resetCountdown(NOW + 6_540_000, NOW), 'Resets in 1h 49m');
  assert.equal(resetCountdown(NOW + 86_400_000, NOW), 'Resets in 1d');
  assert.equal(resetCountdown(NOW + 3 * 86_400_000 + 4 * 3_600_000, NOW), 'Resets in 3d 4h');
});

test('a window at its limit says so before the reset time', () => {
  const limit = { resetsAtMs: NOW + 3_600_000, status: 'WINDOW_STATUS_LIMIT_REACHED' };
  assert.equal(windowResetText(limit, NOW), 'Limit reached · Resets in 1h');
  assert.equal(windowResetText({ resetsAtMs: 0, status: 'WINDOW_STATUS_LIMIT_REACHED' }, NOW), 'Limit reached');
  assert.equal(windowResetText({ resetsAtMs: NOW + 3_600_000, status: 'WINDOW_STATUS_OK' }, NOW), 'Resets in 1h');
});

test('used label clamps, rounds to one decimal and drops a trailing zero', () => {
  assert.equal(usedLabel(0), '0% used');
  assert.equal(usedLabel(-12.5), '0% used');
  assert.equal(usedLabel(42), '42% used');
  assert.equal(usedLabel(12.5), '12.5% used');
  assert.equal(usedLabel(33.333), '33.3% used');
  assert.equal(usedLabel(140), '100% used');
  assert.equal(usedLabel(Number.NaN), '0% used');
});

test('countdown formats seconds, minutes and hours with padding once minutes show', () => {
  assert.equal(countdown(0), '0s');
  assert.equal(countdown(-5), '0s');
  assert.equal(countdown(42), '42s');
  assert.equal(countdown(60), '1m 00s');
  assert.equal(countdown(65), '1m 05s');
  assert.equal(countdown(252), '4m 12s');
  assert.equal(countdown(3_600), '1h 00m');
  assert.equal(countdown(3_900), '1h 05m');
});

test('refresh description says when a locked button is available', () => {
  assert.equal(refreshDescription(0), 'Refresh');
  assert.equal(refreshDescription(42), 'Refresh, available in 42s');
  assert.equal(refreshDescription(65), 'Refresh, available in 1m 05s');
  assert.equal(refreshDescription(60), 'Refresh, available in 1m 00s');
  assert.equal(refreshDescription(9, 'Check again'), 'Check again, available in 9s');
  assert.equal(refreshDescription(0, 'Check again'), 'Check again');
});

test('lock seconds round up and never go negative', () => {
  assert.equal(lockRemainingSeconds(NOW + 60_000, NOW), 60);
  assert.equal(lockRemainingSeconds(NOW + 59_001, NOW), 60);
  assert.equal(lockRemainingSeconds(NOW + 1, NOW), 1);
  assert.equal(lockRemainingSeconds(NOW, NOW), 0);
  assert.equal(lockRemainingSeconds(NOW - 5, NOW), 0);
  assert.equal(lockRemainingSeconds(undefined, NOW), 0);
});

test('status labels and tones map every state', () => {
  assert.equal(statusLabel('USAGE_STATE_OK'), 'Live');
  assert.equal(statusLabel('USAGE_STATE_STALE'), 'Out of date');
  assert.equal(statusLabel('USAGE_STATE_AUTH_REQUIRED'), 'Sign in needed');
  assert.equal(statusLabel('USAGE_STATE_UNAVAILABLE'), 'Unavailable');
  assert.equal(statusLabel('USAGE_STATE_ERROR'), 'Error');
  assert.equal(statusLabel('USAGE_STATE_UNSPECIFIED'), 'Waiting');
  assert.equal(statusTone('USAGE_STATE_OK'), 'live');
  assert.equal(statusTone('USAGE_STATE_STALE'), 'warn');
  assert.equal(statusTone('USAGE_STATE_ERROR'), 'off');
  assert.equal(statusTone('USAGE_STATE_UNSPECIFIED'), 'muted');
});

test('meter colour changes at 70 and 90 percent and at the limit', () => {
  assert.equal(meterLevel(10, 'WINDOW_STATUS_OK'), 'normal');
  assert.equal(meterLevel(69.9, 'WINDOW_STATUS_OK'), 'normal');
  assert.equal(meterLevel(70, 'WINDOW_STATUS_OK'), 'warn');
  assert.equal(meterLevel(89.9, 'WINDOW_STATUS_OK'), 'warn');
  assert.equal(meterLevel(90, 'WINDOW_STATUS_OK'), 'danger');
  assert.equal(meterLevel(10, 'WINDOW_STATUS_LIMIT_REACHED'), 'danger');
  assert.equal(meterLevel(Number.NaN, 'WINDOW_STATUS_OK'), 'normal');
});

test('banner colour follows the provider state', () => {
  assert.equal(bannerLevel('USAGE_STATE_STALE'), 'warn');
  assert.equal(bannerLevel('USAGE_STATE_AUTH_REQUIRED'), 'danger');
  assert.equal(bannerLevel('USAGE_STATE_OK'), 'muted');
});

const window = { id: 'w', label: '5-hour', usedPercent: 10, status: 'WINDOW_STATUS_OK' };
function provider(id, state, groups = []) {
  return { id, displayName: id, state, groups, message: '', plan: '' };
}

test('a provider is compact only when it is missing or signed out and has no windows', () => {
  assert.equal(isNotAvailable(provider('a', 'USAGE_STATE_AUTH_REQUIRED')), true);
  assert.equal(isNotAvailable(provider('b', 'USAGE_STATE_UNAVAILABLE', [{ windows: [] }])), true);
  assert.equal(isNotAvailable(provider('c', 'USAGE_STATE_AUTH_REQUIRED', [{ windows: [window] }])), false);
  assert.equal(isNotAvailable(provider('d', 'USAGE_STATE_STALE', [{ windows: [window] }])), false);
  assert.equal(isNotAvailable(provider('e', 'USAGE_STATE_ERROR')), false);
  assert.equal(providerRow(provider('a', 'USAGE_STATE_UNAVAILABLE')), 'compact');
  assert.equal(providerRow(provider('f', 'USAGE_STATE_OK')), 'card');
});

test('providers with data keep host order and compact rows move last', () => {
  const list = [
    provider('a', 'USAGE_STATE_AUTH_REQUIRED'),
    provider('b', 'USAGE_STATE_OK', [{ windows: [window] }]),
    provider('c', 'USAGE_STATE_UNAVAILABLE'),
    provider('d', 'USAGE_STATE_STALE', [{ windows: [window] }]),
  ];
  assert.deepEqual(sortProviders(list).map((p) => p.id), ['b', 'd', 'a', 'c']);
});

test('pull to refresh asks only for card providers with an id', () => {
  const list = [
    provider('claude', 'USAGE_STATE_OK', [{ windows: [window] }]),
    provider('opencode', 'USAGE_STATE_AUTH_REQUIRED'),
    provider('', 'USAGE_STATE_ERROR'),
    provider('antigravity', 'USAGE_STATE_ERROR'),
  ];
  assert.deepEqual(refreshTargets(list), ['claude', 'antigravity']);
});

test('a group label that repeats the provider name is hidden', () => {
  assert.equal(groupLabelFor('Claude', 'Claude'), null);
  assert.equal(groupLabelFor('CLAUDE', 'Claude'), null);
  assert.equal(groupLabelFor('  OpenCode Go ', 'OpenCode Go'), null);
  assert.equal(groupLabelFor('', 'Claude'), null);
  assert.equal(groupLabelFor('   ', 'Claude'), null);
});

test('a group label that adds information is shown in capitals', () => {
  assert.equal(groupLabelFor('Five-hour', 'Claude'), 'FIVE-HOUR');
  assert.equal(groupLabelFor('Claude Pro', 'Claude'), 'CLAUDE PRO');
});

test('names fall back from display name to id to a plain word', () => {
  assert.equal(providerName({ displayName: ' Claude ', id: 'claude' }), 'Claude');
  assert.equal(providerName({ displayName: '', id: 'claude' }), 'claude');
  assert.equal(providerName({ displayName: '', id: '' }), 'Provider');
  assert.equal(windowName({ label: '', id: 'weekly' }), 'weekly');
  assert.equal(windowName({ label: '', id: '' }), 'Usage');
});

test('the usage sentences avoid exclamation marks, dashes and jargon', () => {
  const banned = /\b(TLS|scope|scopes|fingerprint|stream|seamless|supercharge)\b/i;
  for (const text of Object.values(usageText)) {
    assert.ok(!text.includes('!'), text);
    assert.ok(!text.includes('\u2014'), text);
    assert.ok(!text.includes('\u2013'), text);
    assert.ok(!banned.test(text), text);
  }
});
