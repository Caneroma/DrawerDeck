// What is shown of an ask's text: characters that cannot be seen (control characters, direction marks) are shown as a
// visible mark, so that what is allowed is what is read. Pure part; the DOM part is in the picture checks.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { markParts, markCode, cleanTyped } from '../../public/js/deck/answer-text.js';

test('a right-to-left override is shown as its code in a mark, and the text around it stays', () => {
  assert.deepEqual(markParts('rm\u202Efile'), [{ text: 'rm' }, { mark: '[U+202E]' }, { text: 'file' }]);
});

test('every listed character is a mark: controls but tab and line feed, U+007F to U+009F, the zero-width and bidi ones', () => {
  const listed = [0x00, 0x08, 0x0B, 0x0D, 0x1B, 0x1F, 0x7F, 0x85, 0x9F, 0x200B, 0x200F, 0x202A, 0x202E, 0x2060, 0x2069, 0xFEFF];
  for (const code of listed) {
    const text = 'a' + String.fromCodePoint(code) + 'b';
    const parts = markParts(text);
    assert.equal(parts.filter((p) => p.mark).length, 1, `U+${code.toString(16).toUpperCase().padStart(4, '0')} is a mark`);
  }
});

test('tab and line feed are kept as they are, and so are the letters next to the marks', () => {
  assert.deepEqual(markParts('a\tb\nc'), [{ text: 'a\tb\nc' }]);
  assert.deepEqual(markParts('\u200Bx'), [{ mark: '[U+200B]' }, { text: 'x' }]);
});

test('the code of a mark has four hex digits in capitals, and ordinary text has no parts of a mark', () => {
  assert.equal(markCode('\u2066'), '[U+2066]');
  assert.equal(markCode('\u0001'), '[U+0001]');
  assert.deepEqual(markParts(''), []);
  assert.deepEqual(markParts('npm test'), [{ text: 'npm test' }]);
});

test('typed text loses its marks, so that a pasted override cannot be sent', () => {
  assert.equal(cleanTyped('a\u202eb\u0007c\nd'), 'abc\nd');
  assert.equal(cleanTyped('x\u200by'), 'xy');
});

test('the characters that cannot be seen are the Unicode ones: soft hyphen, Arabic letter mark, separators, filler, variation selector, tag', () => {
  const marks = [0x00AD, 0x061C, 0x2028, 0x2029, 0x3164, 0xFE0F, 0xE0041, 0x00A0, 0x2000, 0x3000];
  for (const code of marks) {
    const parts = markParts('a' + String.fromCodePoint(code) + 'b');
    assert.equal(parts.filter((p) => p.mark).length, 1, `U+${code.toString(16).toUpperCase()} is one mark`);
  }
});

test('a tag character outside the basic plane is one mark, not two half characters', () => {
  assert.deepEqual(markParts('x\u{E0041}y'), [{ text: 'x' }, { mark: '[U+E0041]' }, { text: 'y' }]);
});

test('the ordinary space is text, and so are tab and line feed; every other space is a mark', () => {
  assert.deepEqual(markParts('a b\tc\nd'), [{ text: 'a b\tc\nd' }]);
  assert.deepEqual(markParts('a\u00A0b'), [{ text: 'a' }, { mark: '[U+00A0]' }, { text: 'b' }]);
});

test('typed text drops the same marks', () => {
  assert.equal(cleanTyped('a\u00ADb\u3164c\u{E0041}d'), 'abcd');
  assert.equal(cleanTyped('a b\tc'), 'a b\tc');
});
