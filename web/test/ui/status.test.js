import { test } from 'node:test';
import assert from 'node:assert/strict';
import { statusFor, bannerFor, pagesFromLayout, DEFAULT_PAGE_IDS } from '../../public/js/ui/status.js';

test('the default page order matches the PC default layout', () => {
  assert.deepEqual(DEFAULT_PAGE_IDS, ['usage', 'system', 'macros', 'media', 'keyboard', 'touchpad']);
});

test('ready is live and says so in words, with the round trip when known', () => {
  assert.deepEqual(statusFor({ connection: 'ready', rttMs: 12 }), { level: 'live', label: 'Connected, 12 ms' });
  assert.deepEqual(statusFor({ connection: 'ready', rttMs: null }), { level: 'live', label: 'Connected' });
});

test('reconnecting and waiting states are amber', () => {
  assert.equal(statusFor({ connection: 'reconnecting' }).level, 'warn');
  assert.equal(statusFor({ connection: 'connecting' }).level, 'warn');
  assert.equal(statusFor({ connection: 'pending' }).label, 'Waiting for approval on your PC');
});

test('offline and failed states are red', () => {
  assert.deepEqual(statusFor({ connection: 'offline' }), { level: 'off', label: 'Not connected' });
  assert.equal(statusFor({ connection: 'failed' }).level, 'off');
  assert.equal(statusFor({ connection: 'idle' }).level, 'off');
});

test('the banner shows only while reconnecting or offline, with the PC name', () => {
  assert.equal(bannerFor({ connection: 'reconnecting', hostName: 'Studio PC' }), 'Reconnecting to Studio PC');
  assert.equal(bannerFor({ connection: 'offline', hostName: 'Studio PC' }), 'Offline. Studio PC is not connected');
  assert.equal(bannerFor({ connection: 'ready', hostName: 'Studio PC' }), null);
  assert.equal(bannerFor({ connection: 'reconnecting', hostName: '' }), 'Reconnecting to your PC');
});

test('pages follow the PC layout in its order, leaving out disabled ones', () => {
  const layout = [
    { id: 'media', enabled: true },
    { id: 'usage', enabled: false },
    { id: 'system', enabled: true },
    { id: 'unknown', enabled: true },
  ];
  assert.deepEqual(pagesFromLayout(layout), ['media', 'system']);
});

test('without a layout every default page is shown in the default order', () => {
  assert.deepEqual(pagesFromLayout(null), DEFAULT_PAGE_IDS);
  assert.deepEqual(pagesFromLayout(undefined), DEFAULT_PAGE_IDS);
});
