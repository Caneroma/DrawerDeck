# Open Deck: the PC app is the base, phones pull from it

Date: 2026-12-20. Written from the owner's request; the owner opted out of questions, so every call below is a ruling.

## Intent

Open Deck on the PC is the place where a person builds their buttons. Any phone or tablet that pairs with that PC shows that PC's macros, live, and runs them on that PC. Nothing is edited on the phone, nothing needs a text editor, and no buttons exist until the person makes them.

## What changes

0. **The PC app is the configuration place for every client.** Macros (including real scripts), the list and order of pages, and later any other host-owned setting are made on the PC and pulled by every phone or tablet that pairs with it, live. The phone keeps only what is personal to the device: theme, pointer speed, natural scroll, haptics, keep awake.

1. **Macro editor in the PC app.** Create, edit, reorder, duplicate and delete macros in a window. Kinds: key combination (hotkey), open a web link, run a program, script (sh, bash, python, PowerShell, cmd, AutoHotkey; the script text stays on the PC, runs through an explicit interpreter argv from a temp file, and is never sent to phones). Fields: name, group, icon, colour, ask-before-running, kind fields. Starter ideas (media keys, volume, lock, open a site) are offered as one-click presets inside the editor, never added by default.
2. **Live macro catalog.** Saving in the editor validates, writes `macros.toml` (atomic, with a `.bak` of the previous file) and publishes the new catalog to every watching phone without a restart. A phone only ever sees label, description, group, icon, colour and confirm; never keys, URLs, commands, arguments, working directory or environment (unchanged invariant).
3. **No default macros.** A fresh install writes a `macros.toml` with a comment header only. The phone shows an empty state that says to add macros in Open Deck on the PC.
4. **Icon is a short symbol.** `icon` stays a string (1 to 4 characters, an emoji or a short symbol). The editor offers a preset grid. No protocol change.
5. **Name.** The PC app is called Open Deck everywhere a person reads it (window, menu entry, installer, Start Menu, docs). The Android app is also Open Deck. Identifiers, file names, URIs and install paths keep their old values. A PC's display name defaults to `Open Deck`; stored identities whose name is exactly `Deck Host` or `Open Deck Host` migrate to it on load; the name can be changed in the PC app settings.
6. **Antigravity.** A saved failure from an older build must not be restored at start-up; the provider is asked again at once and, on a CLI that cannot report usage, shows as Not available.
7. **Media page.** Everything fits in one screen with no scrolling at phone sizes in portrait and landscape. Players are chosen from a dropdown, not a chip row. Larger, clearer controls.
8. **Themes.** Chosen from a dropdown that previews each palette.
9. **Design pass.** An Apple-style rectification across the Android app and the desktop window: hierarchy, spacing, target sizes, press feedback, motion, empty and error states, text scale, landscape and tablet widths.

## Non-goals

- Editing macros or the page layout from the phone. Cloud sync. Accounts. A new scope. New dependencies. The only wire change is one additive stream, `STREAM_CONFIG`, for the page layout.
- Removing the media keys from the Keyboard page (they stay).
- Real-device claims for anything that cannot be run here.

## Approaches considered

- **A. Editor in the desktop window writing `macros.toml` (chosen).** One source of truth, file stays hand-editable, works offline, reuses the existing validator and watch stream.
- B. Phone-side editor that uploads macros to the PC. Rejected: needs new wire messages and scope and contradicts the PC-is-base idea.
- C. A local web page served by the host. Rejected: new surface to secure, and the desktop window already exists.

## Rulings

- The PC's page layout is authoritative: the phone's Pages settings become read-only. Older PCs without the stream make the phone fall back to all pages on in the default order.
- `STREAM_CONFIG` needs no scope: it carries page ids and flags only.

- Hand edits to `macros.toml` still work; they take effect at the next start. A "Reload from file" button in the editor re-reads it.
- A file that fails validation never replaces the running catalog; the editor shows the error and the previous catalog stays live.
- The owner's real `~/.local/share/deck/macros.toml` still holds the six starter media macros. They are removed only at the end, with a backup, after the editor exists.
