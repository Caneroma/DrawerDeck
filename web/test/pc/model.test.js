import { test } from 'node:test';
import assert from 'node:assert/strict';
import { statsOf, limitsOf, powerOf, powerOutcome, resetTime, agoText, ageOf, startedAgain, aiService, limitLines } from '../../public/js/pc/model.js';

const GiB = 1024 ** 3;
const NOW = 1_000_000_000_000;
const MIN = 60_000, HOUR = 3_600_000, DAY = 86_400_000;

const system = (extra = {}) => ({
  cpuUsagePercent: 42.2,
  gpuUsagePercent: 68,
  memoryUsedBytes: 17.3 * GiB,
  memoryTotalBytes: 32 * GiB,
  sensors: [
    { label: 'CPU Package', group: 'CPU', kind: 'SENSOR_KIND_TEMPERATURE_C', value: 55.4 },
    { label: 'GPU Core', group: 'GPU', kind: 'SENSOR_KIND_TEMPERATURE_C', value: 64 },
  ],
  disks: [
    { mount: 'D:', totalBytes: 500e9, usedBytes: 100e9 },
    { mount: 'C:', totalBytes: 2.8e12, usedBytes: 1.6e12 },
  ],
  ...extra,
});
const byLabel = (list) => Object.fromEntries(list.map((s) => [s.label, s]));

test('before the first news every reading shows a dash and nothing else', () => {
  const stats = statsOf(null);
  assert.deepEqual(stats.map((s) => s.label), ['Processor', 'Graphics', 'Memory', 'Disk']);
  for (const s of stats) { assert.equal(s.big, '–'); assert.equal(s.small, ''); assert.equal(s.percent, null); }
});

test('processor and graphics: load as the big number, temperature small, both with a graph', () => {
  const s = byLabel(statsOf(system()));
  assert.equal(s.Processor.big, '42%');
  assert.equal(s.Processor.small, '55 °C');
  assert.equal(s.Processor.graph, true);
  assert.equal(s.Graphics.big, '68%');
  assert.equal(s.Graphics.small, '64 °C');
  assert.equal(s.Graphics.graph, true);
});

test('no temperature: nothing small; no graphics load: its temperature is the big number', () => {
  const s = byLabel(statsOf(system({ sensors: [], gpuUsagePercent: undefined })));
  assert.equal(s.Processor.small, '');
  assert.equal(s.Graphics, undefined);
  const gpu = byLabel(statsOf(system({ gpuUsagePercent: undefined })));
  assert.equal(gpu.Graphics.big, '64 °C');
  assert.equal(gpu.Graphics.small, '');
});

test('graphics with neither a load nor a temperature is left out', () => {
  const list = statsOf(system({ gpuUsagePercent: undefined, sensors: [] }));
  assert.deepEqual(list.map((s) => s.label), ['Processor', 'Memory', 'Disk']);
});

test('memory: used in GiB with one decimal, of the total, no .0', () => {
  const s = byLabel(statsOf(system()));
  assert.equal(s.Memory.big, '17.3');
  assert.equal(s.Memory.small, 'of 32 GB');
  assert.ok(Math.abs(s.Memory.percent - (17.3 / 32) * 100) < 1e-9);
  assert.equal(s.Memory.graph, false);
});

test('disk: the volume that holds C: and powers of 1000, in TB with one decimal', () => {
  const s = byLabel(statsOf(system()));
  assert.equal(s.Disk.big, '1.6');
  assert.equal(s.Disk.small, 'of 2.8 TB');
  assert.ok(Math.abs(s.Disk.percent - (1.6 / 2.8) * 100) < 1e-9);
});

test('disk: the root volume counts, and a small disk shows whole gigabytes', () => {
  const s = byLabel(statsOf(system({ disks: [{ mount: '/', totalBytes: 500e9, usedBytes: 412e9 }] })));
  assert.equal(s.Disk.big, '412');
  assert.equal(s.Disk.small, 'of 500 GB');
});

test('disk: without C: or / the largest volume is the one shown', () => {
  const s = byLabel(statsOf(system({ disks: [{ mount: '/data', totalBytes: 500e9, usedBytes: 100e9 }, { mount: '/srv', totalBytes: 2e12, usedBytes: 1e12 }] })));
  assert.equal(s.Disk.small, 'of 2 TB');
});

test('long figures lose their decimal, so that a real PC stays on one line', () => {
  const memory = (used, total) => byLabel(statsOf(system({ memoryUsedBytes: used * GiB, memoryTotalBytes: total * GiB }))).Memory;
  assert.deepEqual([memory(17.3, 31.2).big, memory(17.3, 31.2).small], ['17.3', 'of 31 GB']);
  assert.deepEqual([memory(101.4, 125.6).big, memory(101.4, 125.6).small], ['101', 'of 126 GB']);
  assert.equal(memory(4.2, 7.7).small, 'of 7.7 GB');
  const disk = (used, total) => byLabel(statsOf(system({ disks: [{ mount: '/', usedBytes: used, totalBytes: total }] }))).Disk;
  assert.deepEqual([disk(1.6e12, 3.9e12).big, disk(1.6e12, 3.9e12).small], ['1.6', 'of 3.9 TB']);
  assert.deepEqual([disk(101.4e12, 125.6e12).big, disk(101.4e12, 125.6e12).small], ['101', 'of 126 TB']);
});

test('reset times: minutes, hours, days, and now', () => {
  assert.equal(resetTime(NOW + 108 * MIN, NOW), 'Resets in 1 h 48 min');
  assert.equal(resetTime(NOW + 2 * HOUR, NOW), 'Resets in 2 h');
  assert.equal(resetTime(NOW + 59 * MIN + 30_000, NOW), 'Resets in 59 min');
  assert.equal(resetTime(NOW + 2 * DAY + 5 * HOUR, NOW), 'Resets in 2 days');
  assert.equal(resetTime(NOW + DAY, NOW), 'Resets in 1 day');
  assert.equal(resetTime(NOW + 30_000, NOW), 'Resets now');
  assert.equal(resetTime(NOW - 5 * MIN, NOW), 'Resets now');
  assert.equal(resetTime(0, NOW), '');
});

const usage = (providers) => ({ providers });
const claude = {
  id: 'claude', displayName: 'Claude', state: 'USAGE_STATE_OK',
  groups: [{ id: 'usage', label: 'Usage', windows: [
    { id: 'rolling', label: '5 hours', usedPercent: 43, resetsAtMs: NOW + 108 * MIN, status: 'WINDOW_STATUS_OK' },
    { id: 'week', label: 'This week', usedPercent: 71, resetsAtMs: NOW + 2 * DAY, status: 'WINDOW_STATUS_OK' },
  ] }],
};

test('limits: one row per window with used, meter value and reset line', () => {
  const [p] = limitsOf(usage([claude]), NOW);
  assert.equal(p.name, 'Claude');
  assert.equal(p.note, null);
  assert.deepEqual(p.rows.map((r) => [r.name, r.percent, r.used, r.reset]), [
    ['5 hours', 43, '43% used', 'Resets in 1 h 48 min'],
    ['This week', 71, '71% used', 'Resets in 2 days'],
  ]);
});

test('limits: from 90 percent nearly used up, at the limit used up, before the reset time', () => {
  const near = { ...claude, groups: [{ windows: [{ label: '5 hours', usedPercent: 92, resetsAtMs: NOW + 59 * MIN }] }] };
  const full = { ...claude, groups: [{ windows: [{ label: '5 hours', usedPercent: 100, resetsAtMs: NOW + 59 * MIN, status: 'WINDOW_STATUS_LIMIT_REACHED' }] }] };
  const noTime = { ...claude, groups: [{ windows: [{ label: '5 hours', usedPercent: 92, resetsAtMs: 0 }] }] };
  assert.equal(limitsOf(usage([near]), NOW)[0].rows[0].reset, 'Nearly used up. Resets in 59 min');
  assert.equal(limitsOf(usage([full]), NOW)[0].rows[0].reset, 'Used up. Resets in 59 min');
  assert.equal(limitsOf(usage([noTime]), NOW)[0].rows[0].reset, 'Nearly used up.');
});

test('limits: more than one group names each row with its group', () => {
  const two = { ...claude, groups: [
    { label: 'Usage', windows: [{ label: '5 hours', usedPercent: 10, resetsAtMs: 0 }] },
    { label: 'Models', windows: [{ label: 'Opus', usedPercent: 20, resetsAtMs: 0 }] },
  ] };
  assert.deepEqual(limitsOf(usage([two]), NOW)[0].rows.map((r) => r.name), ['Usage, 5 hours', 'Models, Opus']);
});

test('limits: a provider with no numbers says why, in plain words, by its state', () => {
  const sign = { id: 'antigravity', displayName: 'Antigravity', state: 'USAGE_STATE_AUTH_REQUIRED', groups: [] };
  const none = { id: 'opencode', displayName: 'OpenCode', state: 'USAGE_STATE_UNAVAILABLE', groups: [] };
  const other = { id: 'x', displayName: 'Other', state: 'USAGE_STATE_ERROR', groups: [] };
  const by = Object.fromEntries(limitsOf(usage([sign, none, other]), NOW).map((p) => [p.id, p]));
  assert.equal(by.antigravity.note, 'Sign in to Antigravity on the PC.');
  assert.equal(by.opencode.note, 'Not set up on the PC.');
  assert.equal(by.x.note, 'No numbers right now. The PC tries again by itself.');
  assert.deepEqual(by.antigravity.rows, []);
});

test('limits: providers keep the order of sortProviders, the ones without numbers last', () => {
  const sign = { id: 'antigravity', displayName: 'Antigravity', state: 'USAGE_STATE_AUTH_REQUIRED', groups: [] };
  assert.deepEqual(limitsOf(usage([sign, claude]), NOW).map((p) => p.id), ['claude', 'antigravity']);
});

test('limits: no usage news gives no limits', () => {
  assert.deepEqual(limitsOf(null, NOW), []);
});

test('power: Lock, Sleep, Restart and Turn off, and only when the PC grants power', () => {
  const granted = { scopes: ['SCOPE_SYSTEM_POWER'], connection: 'ready' };
  const list = powerOf(granted);
  assert.deepEqual(list.map((p) => [p.name, p.action, p.icon, p.color, p.ask]), [
    ['Lock', 'POWER_ACTION_LOCK', 'lock-simple', 'slate', null],
    ['Sleep', 'POWER_ACTION_SUSPEND', 'moon', 'violet', 'Put the PC to sleep?'],
    ['Restart', 'POWER_ACTION_RESTART', 'arrow-clockwise', 'amber', 'Restart the PC?'],
    ['Turn off', 'POWER_ACTION_POWER_OFF', 'power', 'coral', 'Turn the PC off?'],
  ]);
  assert.deepEqual(powerOf({ scopes: ['SCOPE_USAGE_READ'], connection: 'ready' }), []);
  assert.deepEqual(powerOf({ scopes: [], connection: 'ready' }), []);
});

test('power: a PC that is gone before it answers has not failed; only its refusal is a failure', () => {
  assert.equal(powerOutcome({ ok: true }), 'sent');
  for (const code of ['LOST', 'TIMEOUT', 'NOT_CONNECTED']) assert.equal(powerOutcome({ ok: false, code }), 'quiet', code);
  for (const code of ['PERMISSION_DENIED', 'INTERNAL', undefined]) assert.equal(powerOutcome({ ok: false, code }), 'failed', String(code));
});

// ---- numbers that are out of date. `pcNow` is the PC's own clock (the store's offset), so this phone's clock does not matter.
test('out of date: the words say how long ago the numbers were taken', () => {
  assert.equal(agoText(12 * MIN), 'From 12 minutes ago');
  assert.equal(agoText(10 * MIN), 'From 10 minutes ago');
  assert.equal(agoText(59 * MIN + 59_000), 'From 59 minutes ago');
  assert.equal(agoText(HOUR), 'From 1 hour ago');
  assert.equal(agoText(2 * HOUR + 30 * MIN), 'From 2 hours ago');
  assert.equal(agoText(DAY), 'From 1 day ago');
  assert.equal(agoText(3 * DAY + HOUR), 'From 3 days ago');
});

test('out of date: from 10 minutes old, whatever the state says; newer numbers are not old', () => {
  const at = (updatedAtMs) => ({ ...claude, updatedAtMs, state: 'USAGE_STATE_ERROR' });
  const fetched = 5_000_000_000_000;
  const old = limitsOf({ fetchedAtMs: fetched, providers: [at(fetched - 10 * MIN)] }, fetched)[0];
  assert.equal(old.ago, 'From 10 minutes ago');
  assert.equal(old.rows.length, 2, 'the numbers stay on show, grey');
  assert.equal(old.rows[0].percent, 43);
  const fresh = limitsOf({ fetchedAtMs: fetched, providers: [at(fetched - 9 * MIN - 59_000)] }, fetched)[0];
  assert.equal(fresh.ago, null);
});

test('out of date: a snapshot sent again on watch is old at once when its own times are hours old', () => {
  // the PC sends its last news again when a phone starts watching: fetchedAtMs is as old as the numbers
  const pcNow = 5_000_000_000_000;
  const usage = { fetchedAtMs: pcNow - 3 * HOUR, providers: [{ ...claude, updatedAtMs: pcNow - 3 * HOUR }] };
  assert.equal(limitsOf(usage, pcNow)[0].ago, 'From 3 hours ago');
});

test('out of date: fresh numbers are not old and "Resets in" counts from the PC clock', () => {
  const pcNow = 5_000_000_000_000;
  const window = { label: '5 hours', usedPercent: 43, resetsAtMs: pcNow + 108 * MIN, status: 'WINDOW_STATUS_OK' };
  const usage = { fetchedAtMs: pcNow, providers: [{ ...claude, updatedAtMs: pcNow - MIN, groups: [{ label: 'Usage', windows: [window] }] }] };
  const [p] = limitsOf(usage, pcNow);
  assert.equal(p.ago, null);
  assert.equal(p.rows[0].reset, 'Resets in 1 h 48 min');
});

test('out of date: numbers with no time of their own are not old', () => {
  const usage = { fetchedAtMs: NOW, providers: [{ ...claude, updatedAtMs: 0 }] };
  assert.equal(limitsOf(usage, NOW + DAY)[0].ago, null);
  assert.equal(ageOf({ updatedAtMs: 0 }, NOW), null);
});

test('reset passed: a window that started again since its numbers were taken shows a dash, an empty meter and the words', () => {
  const fetched = NOW;
  const usage = { fetchedAtMs: fetched, providers: [{ ...claude, updatedAtMs: fetched - 2 * MIN, groups: [{ label: 'Usage', windows: [
    { label: '5 hours', usedPercent: 43, resetsAtMs: fetched - MIN, status: 'WINDOW_STATUS_OK' },
    { label: 'This week', usedPercent: 71, resetsAtMs: fetched + 2 * DAY, status: 'WINDOW_STATUS_OK' },
  ] }] }] };
  const [p] = limitsOf(usage, fetched);
  assert.deepEqual(p.rows[0], { key: 'g0w0', name: '5 hours', percent: 0, used: '–', reset: 'Has started again since', started: true });
  assert.equal(p.rows[1].used, '71% used', 'the other window keeps its numbers');
  assert.equal(p.ago, null, 'the numbers are only two minutes old');
});

test('reset passed: not started again when the reset came before the numbers were taken', () => {
  const window = { usedPercent: 43, resetsAtMs: NOW - 10 * MIN };
  assert.equal(startedAgain(window, { updatedAtMs: NOW - 5 * MIN }, NOW), false);
  assert.equal(startedAgain(window, { updatedAtMs: NOW - 30 * MIN }, NOW), true);
  assert.equal(startedAgain({ usedPercent: 43, resetsAtMs: 0 }, { updatedAtMs: NOW - 30 * MIN }, NOW), false, 'no time from the PC');
  assert.equal(startedAgain({ usedPercent: 43, resetsAtMs: NOW + MIN }, { updatedAtMs: NOW - 30 * MIN }, NOW), false, 'still to come');
});

test('names: the PC\'s window labels in plain words; other labels stay as they are', () => {
  const names = (labels, groupLabel = 'Usage') => limitsOf(usage([{ ...claude, groups: [{ label: groupLabel, windows: labels.map((label) => ({ label, usedPercent: 1, resetsAtMs: 0 })) }] }]), NOW)[0].rows.map((r) => r.name);
  assert.deepEqual(names(['5-hour', 'Weekly', 'Monthly', 'Opus']), ['5 hours', 'This week', 'This month', 'Opus']);
});

test('names: with more than one group the group comes first and the plain words go small', () => {
  const two = { ...claude, groups: [
    { label: 'Gemini Models', windows: [{ label: 'Weekly', usedPercent: 1, resetsAtMs: 0 }, { label: 'Monthly', usedPercent: 1, resetsAtMs: 0 }] },
    { label: 'Claude', windows: [{ label: '5-hour', usedPercent: 1, resetsAtMs: 0 }, { label: 'Opus', usedPercent: 1, resetsAtMs: 0 }] },
  ] };
  assert.deepEqual(limitsOf(usage([two]), NOW)[0].rows.map((r) => r.name), [
    'Gemini Models, this week', 'Gemini Models, this month', 'Claude, 5 hours', 'Claude, Opus',
  ]);
});

test('aiService: the three known services keep their id, any other service is "other"', () => {
  assert.equal(aiService('claude'), 'claude');
  assert.equal(aiService('opencode'), 'opencode');
  assert.equal(aiService('antigravity'), 'antigravity');
  assert.equal(aiService('something-new'), 'other');
  assert.equal(aiService(undefined), 'other');
});

test('the tablet column says one line per limit window: service, use and period; a service without numbers says why', () => {
  const usage = {
    providers: [
      { id: 'claude', displayName: 'Claude', state: 'USAGE_STATE_OK', updatedAtMs: NOW, groups: [{ label: 'Plan', windows: [
        { label: '5-hour', usedPercent: 43, resetsAtMs: NOW + HOUR }, { label: 'Weekly', usedPercent: 91, resetsAtMs: NOW + DAY },
      ] }] },
      { id: 'antigravity', displayName: 'Antigravity', state: 'USAGE_STATE_AUTH_REQUIRED', groups: [] },
    ],
  };
  const lines = limitLines(limitsOf(usage, NOW));
  assert.deepEqual(lines.map((l) => [l.id, l.name, l.period, l.used, l.old, l.note]), [
    ['claude', 'Claude', '5 hours', '43% used', false, undefined],
    ['claude', 'Claude', 'This week', '91% used', false, undefined],
    ['antigravity', 'Antigravity', undefined, undefined, undefined, 'Sign in to Antigravity on the PC.'],
  ]);
  assert.equal(new Set(lines.map((l) => l.key)).size, 3);
});

test('a column line is marked old with its numbers, and a window that started again shows a dash', () => {
  const usage = { providers: [{ id: 'claude', state: 'USAGE_STATE_STALE', updatedAtMs: NOW - HOUR, groups: [{ windows: [{ label: '5-hour', usedPercent: 60, resetsAtMs: NOW - MIN }] }] }] };
  const [line] = limitLines(limitsOf(usage, NOW));
  assert.equal(line.old, true);
  assert.equal(line.used, '–');
  assert.equal(line.percent, 0);
});
