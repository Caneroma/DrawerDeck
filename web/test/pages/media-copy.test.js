import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MEDIA_COPY } from '../../public/js/pages/media-copy.js';

const BANNED = /[!—–]|\b(TLS|scope|fingerprint|stream|seamless|supercharge)\b/i;

function sentences(value) {
  if (typeof value === 'string') return [value];
  return Object.values(value).flatMap(sentences);
}

test('every media sentence is plain: no exclamation marks, no dashes, no jargon', () => {
  for (const text of sentences(MEDIA_COPY)) assert.doesNotMatch(text, BANNED, text);
});

test('the nothing-playing state uses the calm wording the brief asks for', () => {
  assert.equal(MEDIA_COPY.nothing.title, 'Nothing is playing');
  assert.equal(MEDIA_COPY.nothing.body, 'Start music or a video on this PC and it shows up here.');
});
