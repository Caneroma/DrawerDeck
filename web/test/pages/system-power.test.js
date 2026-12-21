import { test } from 'node:test';
import assert from 'node:assert/strict';
import { systemText } from '../../public/js/pages/system-text.js';
import {
  POWER_ACTIONS,
  POWER_SCOPE,
  powerConfirmCopy,
  powerLabel,
  powerSectionState,
} from '../../public/js/pages/system-power.js';

const BANNED = /[!—–]/;

function sentences(value) {
  if (typeof value === 'string') return [value];
  return Object.values(value).flatMap(sentences);
}

test('every power sentence is plain: no exclamation marks and no dashes', () => {
  for (const text of sentences(systemText.power)) assert.doesNotMatch(text, BANNED, text);
});

test('the power hint and failure text match the phone wording', () => {
  assert.equal(systemText.power.hint, 'Turn on power controls for this phone on the PC to use them here.');
  assert.equal(systemText.power.failed, 'Could not do that. Try again.');
});

test('the scope is SCOPE_SYSTEM_POWER and the actions are the three the phone sends, in order', () => {
  assert.equal(POWER_SCOPE, 'SCOPE_SYSTEM_POWER');
  assert.deepEqual(POWER_ACTIONS, ['POWER_ACTION_POWER_OFF', 'POWER_ACTION_SUSPEND', 'POWER_ACTION_RESTART']);
  assert.deepEqual(POWER_ACTIONS.map(powerLabel), ['Power off', 'Sleep', 'Restart']);
});

test('the group stays hidden until the device has scopes, then shows the hint without scope 6', () => {
  assert.deepEqual(powerSectionState({ scopes: [], connection: 'idle' }), { visible: false, granted: false, enabled: false });
  const withoutPower = powerSectionState({ scopes: ['SCOPE_USAGE_READ'], connection: 'ready' });
  assert.deepEqual(withoutPower, { visible: true, granted: false, enabled: false });
});

test('the rows work only with scope 6 and a ready connection', () => {
  assert.equal(powerSectionState({ scopes: [POWER_SCOPE], connection: 'ready' }).enabled, true);
  assert.equal(powerSectionState({ scopes: [POWER_SCOPE], connection: 'reconnecting' }).enabled, false);
  assert.equal(powerSectionState({ scopes: [POWER_SCOPE], connection: 'ready' }).granted, true);
});

test('each action has a confirm sheet and unknown actions have none', () => {
  for (const action of POWER_ACTIONS) {
    const copy = powerConfirmCopy(action);
    assert.ok(copy.title && copy.body && copy.go, action);
  }
  assert.equal(powerConfirmCopy('POWER_ACTION_UNSPECIFIED'), null);
  assert.equal(powerConfirmCopy('POWER_ACTION_POWER_OFF').go, 'Power off');
});
