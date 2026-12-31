# Logos

The logos of the AI programs the phone shows next to a chat: `claude.png`, `codex.png`, `opencode.png`, `antigravity.png` (128 px).

- **Whose they are:** each logo belongs to its program's owner (Anthropic for Claude, OpenAI for Codex; OpenCode and Antigravity have their own owners).
- **Where from:**
  - Claude and Codex: the icon collection `@lobehub/icons-static-svg` (MIT, version 1.107.0).
  - OpenCode: opencode.ai/brand.
  - Antigravity: antigravity.google/press.
- Logos and names belong to their owners. DrawerDeck is not connected with them.

**To take one out:** delete its file here and its line in `web/public/js/look/logos.js` (the table `LOGOS`). The program then shows its plain icon again, as before. Run `node --test 'web/test/**/*.test.js'` afterwards: `web/test/look/logos.test.js` checks the table.
