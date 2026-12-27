// What an ask shows of its text. A character that cannot be seen (controls, format and default-ignorable characters, other
// spaces) is shown as a visible mark "[U+202E]" in the amber colour, so that what is allowed is what is read. The page sets
// the text as text only (never as markup).

// Unicode properties, not a list: controls (not tab and line feed), format characters, line and paragraph separators, the
// default-ignorable ones (soft hyphen, Arabic letter mark, filler, variation selectors, tags), and every space but U+0020.
const MARKED = /(?!\t|\n)[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}]|(?!\u0020)\p{Zs}/gu;

/** The code of a character as it is shown: "[U+202E]", four capital hex digits at least. */
export function markCode(ch) {
  return `[U+${ch.codePointAt(0).toString(16).toUpperCase().padStart(4, '0')}]`;
}

/** The text in parts: { text } for what is shown as it is, { mark } for a character shown as its code. */
export function markParts(text) {
  const parts = [];
  let last = 0;
  for (const found of String(text ?? '').matchAll(MARKED)) {
    if (found.index > last) parts.push({ text: text.slice(last, found.index) });
    parts.push({ mark: markCode(found[0]) });
    last = found.index + found[0].length;
  }
  if (last < String(text ?? '').length) parts.push({ text: String(text).slice(last) });
  return parts;
}

/** Typed text without the characters that are marks: a pasted override or zero-width character is not sent. */
export function cleanTyped(text) {
  return String(text ?? '').replace(MARKED, '');
}
