// The logos of the AI programs, shown where a program has a stand-in icon (deck/chats-model.js and what draws from it).
// The files are in web/public/logos/ (its README says whose they are). Tested in web/test/look/logos.test.js.

const LOGOS = Object.freeze([
  { match: /^claude/i, file: 'claude.png' },
  { match: /^codex/i, file: 'codex.png' },
  { match: /^opencode/i, file: 'opencode.png' },
  { match: /^antigravity/i, file: 'antigravity.png' },
]);

/** The path of a program's logo, from the start of the name the PC sends; null when the program has none. */
export function logoOf(name) {
  const text = String(name ?? '').trim();
  const hit = LOGOS.find((logo) => logo.match.test(text));
  return hit ? `/logos/${hit.file}` : null;
}
