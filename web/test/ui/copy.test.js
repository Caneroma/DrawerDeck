import { test } from 'node:test';
import assert from 'node:assert/strict';
import { copy, t } from '../../public/js/ui/copy.js';

function strings(value, out = []) {
  if (typeof value === 'string') out.push(value);
  else if (value && typeof value === 'object') Object.values(value).forEach((v) => strings(v, out));
  return out;
}

const all = strings(copy);

test('there is copy to check', () => {
  assert.ok(all.length > 20);
});

test('no copy has an exclamation mark or an em or en dash', () => {
  for (const text of all) {
    assert.ok(!text.includes('!'), `exclamation in: ${text}`);
    assert.ok(!text.includes('\u2014'), `em dash in: ${text}`);
    assert.ok(!text.includes('\u2013'), `en dash in: ${text}`);
  }
});

test('no copy uses the jargon the owner asked us to avoid', () => {
  const banned = /\b(TLS|scope|scopes|fingerprint|stream|seamless|supercharge)\b/i;
  for (const text of all) assert.ok(!banned.test(text), `jargon in: ${text}`);
});

test('the browser certificate note is the exact sentence from the brief', () => {
  assert.equal(copy.pair.certificateNote,
    'Your browser will show a certificate warning for this PC the first time. That is expected for a private network.');
});

test('the pages note is the exact sentence from the brief', () => {
  assert.equal(copy.settings.pagesNote, 'Pages are set in Open Deck on your PC.');
});

test('t reads a dotted path and fills named values', () => {
  assert.equal(t('banner.reconnecting', { host: 'Studio PC' }), 'Reconnecting to Studio PC');
  assert.equal(t('no.such.key'), 'no.such.key');
});
