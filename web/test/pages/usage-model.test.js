import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createMockStore } from '../../public/js/core/mock-store.js';
import { sampleUsage } from '../../public/js/core/mock-data.js';
import { buildUsageModel } from '../../public/js/pages/usage-model.js';

const T = 1_800_000_000_000;

function modelFrom(store, nowMs = T) {
  const state = store.getState();
  return buildUsageModel({
    usage: state.usage,
    connection: state.connection,
    locks: state.usageRefreshLocks,
    nowMs,
    watchError: state.watchErrors?.usage ?? null,
  });
}

test('the sample usage shows two cards and the not available provider as a compact row', () => {
  const store = createMockStore({ state: { usage: sampleUsage(T) }, now: () => T });
  const model = modelFrom(store);
  assert.equal(model.kind, 'ready');
  assert.deepEqual(model.cards.map((card) => card.name), ['Claude', 'OpenCode Go']);
  assert.deepEqual(model.compact.map((item) => item.name), ['Antigravity']);
  assert.equal(model.values['c0.status'], 'Live');
  assert.equal(model.values['c0.tone'], 'live');
  assert.equal(model.values['c0.plan'], 'Pro');
  assert.equal(model.values['c0.plan-hidden'], false);
  assert.equal(model.values['c1.plan-hidden'], true);
  assert.equal(model.values['c1.status'], 'Out of date');
  assert.equal(model.values['c1.banner'], 'Showing the last reading.');
  assert.equal(model.values['c1.banner-hidden'], false);
  assert.equal(model.values['c1.banner-level'], 'warn');
  assert.equal(model.values['c0.banner-hidden'], true);
});

test('windows show used percent, colour band, fill and reset text', () => {
  const store = createMockStore({ state: { usage: sampleUsage(T) }, now: () => T });
  const model = modelFrom(store);
  assert.equal(model.values['c0.g0.w0.used'], '42.5% used');
  assert.equal(model.values['c0.g0.w0.level'], 'normal');
  assert.equal(model.values['c0.g0.w0.fill'], 0.425);
  assert.equal(model.values['c0.g0.w0.reset'], 'Resets in 1h 49m');
  assert.equal(model.values['c0.g0.w1.level'], 'warn');
  assert.equal(model.values['c1.g0.w0.level'], 'warn');
});

test('a group label that repeats the provider name is not shown, other labels are capitalised', () => {
  const usage = sampleUsage(T);
  usage.providers[0].groups[0].label = 'Claude';
  const store = createMockStore({ state: { usage }, now: () => T });
  const model = modelFrom(store);
  assert.equal(model.cards[0].groups[0].label, null);
  assert.equal(model.cards[1].groups[0].label, 'USAGE');
});

test('a refresh inside the 60 second cooldown disables the button and counts down', () => {
  const store = createMockStore({ state: { usage: sampleUsage(T) }, now: () => T });
  return store.refreshUsage(['claude']).then((result) => {
    assert.equal(result.ok, true);
    const locked = modelFrom(store, T + 1_000);
    assert.equal(locked.values['c0.refresh-disabled'], true);
    assert.equal(locked.values['c0.refresh-label'], 'Refresh, available in 59s');
    assert.equal(locked.values['c1.refresh-disabled'], false);
    assert.equal(locked.values['c1.refresh-label'], 'Refresh');
    const again = modelFrom(store, T + 60_000);
    assert.equal(again.values['c0.refresh-disabled'], false);
    assert.equal(again.values['c0.refresh-label'], 'Refresh');
  });
});

test('a second refresh while locked is refused with the host wording', async () => {
  const store = createMockStore({ state: { usage: sampleUsage(T) }, now: () => T });
  await store.refreshUsage(['claude']);
  const second = await store.refreshUsage(['claude']);
  assert.equal(second.ok, false);
  assert.match(second.message, /try again in 60s/);
});

test('the not available row offers a check again button that is disabled while offline', () => {
  const store = createMockStore({ state: { usage: sampleUsage(T), connection: 'offline' }, now: () => T });
  const model = modelFrom(store);
  assert.equal(model.values['n0.refresh-label'], 'Check again');
  assert.equal(model.values['n0.refresh-disabled'], true);
  assert.equal(model.values['n0.message'], 'Sign in to Antigravity on the PC to see usage.');
  assert.equal(model.values['c0.refresh-disabled'], true);
});

test('a provider with no message in the not available state gets a plain sentence', () => {
  const usage = sampleUsage(T);
  usage.providers[2].message = '';
  const model = buildUsageModel({ usage, connection: 'ready', locks: {}, nowMs: T });
  assert.equal(model.values['n0.message'], 'Not set up on this PC.');
});

test('a provider at its limit says so and is shown in danger', () => {
  const usage = sampleUsage(T);
  usage.providers[0].groups[0].windows[1] = {
    id: 'weekly', label: 'Weekly', kind: 'WINDOW_KIND_WEEKLY', usedPercent: 100,
    resetsAtMs: T + 3_600_000, status: 'WINDOW_STATUS_LIMIT_REACHED',
  };
  const model = buildUsageModel({ usage, connection: 'ready', locks: {}, nowMs: T });
  assert.equal(model.values['c0.g0.w1.reset'], 'Limit reached · Resets in 1h');
  assert.equal(model.values['c0.g0.w1.reset-level'], 'danger');
  assert.equal(model.values['c0.g0.w1.level'], 'danger');
  assert.equal(model.values['c0.g0.w1.used'], '100% used');
});

test('a card with no windows in the OK state says there are no limits', () => {
  const usage = { fetchedAtMs: T, providers: [{ id: 'x', displayName: 'X', state: 'USAGE_STATE_OK', message: '', groups: [], plan: '' }] };
  const model = buildUsageModel({ usage, connection: 'ready', locks: {}, nowMs: T });
  assert.equal(model.kind, 'ready');
  assert.equal(model.values['c0.nolimits-hidden'], false);
});

test('no providers and no snapshot each get their own state', () => {
  assert.equal(buildUsageModel({ usage: { fetchedAtMs: T, providers: [] }, connection: 'ready', nowMs: T }).kind, 'noProviders');
  assert.equal(buildUsageModel({ usage: null, connection: 'ready', nowMs: T }).kind, 'empty');
  assert.equal(buildUsageModel({ usage: null, connection: 'ready', nowMs: T, watchError: 'boom' }).kind, 'error');
});

test('a new reading changes values but not the structure, a new provider changes the structure', () => {
  const first = sampleUsage(T);
  const later = sampleUsage(T + 5_000);
  later.providers[0].groups[0].windows[0].usedPercent = 50;
  const a = buildUsageModel({ usage: first, connection: 'ready', locks: {}, nowMs: T });
  const b = buildUsageModel({ usage: later, connection: 'ready', locks: {}, nowMs: T + 5_000 });
  assert.equal(a.structure, b.structure);
  assert.notEqual(a.values['c0.g0.w0.used'], b.values['c0.g0.w0.used']);

  const extra = sampleUsage(T);
  extra.providers.push({ id: 'new', displayName: 'New', state: 'USAGE_STATE_OK', message: '', groups: [], plan: '' });
  const c = buildUsageModel({ usage: extra, connection: 'ready', locks: {}, nowMs: T });
  assert.notEqual(a.structure, c.structure);
});

test('a window whose percent is not a number reads as zero', () => {
  const usage = sampleUsage(T);
  usage.providers[0].groups[0].windows[0].usedPercent = Number.NaN;
  const model = buildUsageModel({ usage, connection: 'ready', locks: {}, nowMs: T });
  assert.equal(model.values['c0.g0.w0.fill'], 0);
  assert.equal(model.values['c0.g0.w0.used'], '0% used');
});
