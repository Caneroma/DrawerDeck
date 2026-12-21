# Site icons for every web macro (design)

Date: 2026-12-21. From the owner's request: the favicon is the identifiable thumbnail for web link
macros. A YouTube macro must show YouTube's icon on the Macros page, and the same must hold for any
web page, on the phone, the browser and the PC window. Today most macros show the colored dot.

## Current state and why the dot appears

The host's fetch is already good (`crates/host/src/macros/icons.rs`, `icon_html.rs`): it reads the
site's HTML, tries `apple-touch-icon` links first, then `icon` links largest first, then
`/favicon.ico`, and accepts PNG, JPEG, GIF, WebP and ICO by their magic bytes. Two gaps break it:

1. The desktop editor only keeps PNG (`crates/desktop/src/macros/site_icon.rs::decode` and the
   `poll_icon_jobs` gate in `view.rs`): a fetched JPEG, GIF, WebP or ICO is discarded, so those sites
   fall back to the colored dot. Many sites serve their best icon in one of those formats.
2. Icons are fetched only on the first save of a *new* web macro
   (`site_icon.rs::tries_icon_on_first_save`, used in `view.rs`). A macro saved before the icon
   feature existed never gets an icon: re-saving it does not fetch, and the manual Fetch icon action
   in the editor is easy to miss and hits the same PNG gate.

## Goals

1. Any web macro whose site has a raster favicon shows it on every surface (window editor, phone,
   browser).
2. Existing macros get their icon without re-typing: saving a web macro that has no stored icon
   fetches it.
3. Storage stays one format so the surfaces never disagree.

## Non-goals and anti-goals

- No custom image upload or thumbnail picker: the owner confirmed the favicon itself is the
  thumbnail.
- No new wire fields: `icon_hash`, `get_macro_icon` and `macro_icon` already cover it (protocol
  stays frozen).
- No background rewriting of `macros.toml` at startup: saves already rewrite the file and drop
  hand-written comments; an automatic rewrite without a click would surprise the owner.
- No SVG decoding: it needs a heavy new dependency, and sites that publish only an SVG icon are rare.

## The fix

1. **The host converts at fetch time** (`crates/host/src/macros/icons.rs`): after a candidate's
   bytes are sniffed, convert JPEG, GIF, WebP and ICO to PNG: decode, pick the largest frame for an
   ICO, downscale to at most 256 by 256, re-encode as PNG. If decoding or re-encoding fails, or the
   PNG would exceed `MAX_ICON_BYTES`, skip the candidate and try the next one, exactly like a failed
   fetch today. A PNG candidate passes through unchanged. `SiteIcon` always holds `image/png`
   afterwards, so the window, the phone and the browser only ever receive PNG.

2. **Dependency approval (the owner decides)**: `image` 0.25 is already in `Cargo.lock` (a direct
   dependency of `deck-desktop`, png only). The fix makes it a dependency of `deck-host` too, with
   default features off and only the decode features needed (png, ico, jpeg, gif, and webp where the
   version supports decoding). Recorded in the AGENTS.md approved-exceptions list like the earlier
   ones. If the owner refuses: the fallback is to keep PNG-only storage and hand-extract PNG frames
   from ICO containers in plain Rust (the ICO directory format is simple). That fallback covers fewer
   sites: JPEG, GIF, WebP and BMP-frame icons would keep the dot.

3. **Desktop rules** (`crates/desktop/src/macros/site_icon.rs`, `view.rs`): fetch the icon whenever
   a web macro is saved and it has no stored icon, new or existing; fetch again when the saved URL
   changed since the stored one; keep the manual Fetch icon action and the existing
   "decodable bytes only" gate (now always satisfied). Automatic fetch failures stay silent; the
   manual action reports them. Two settled calls: (a) after a URL change the old icon stays visible
   while the automatic re-fetch runs, and a failed re-fetch clears it to the dot, so a macro never
   keeps the wrong site's icon for long; (b) a deliberate Remove icon wins for that editor session
   (no automatic re-fetch on the next save), and a later URL change fetches again. Nothing is
   persisted to mark removal, so re-saving a deliberately iconless macro after an app restart
   fetches again; removing it again is one click.

4. **Phone and browser: no changes.** They already draw PNG, and after the host converts they never
   receive anything else.

## Residuals, stated plainly

- A site that publishes only an SVG icon keeps the colored dot.
- A site that blocks the fetch, needs a login, or serves nothing keeps the dot, with the existing
  plain message.
- A public site name that resolves to a private address is still not blocked by the fetch (already
  documented in `docs/security.md`; unchanged).

## Tests

- `icons.rs` conversion unit tests with real fixture bytes made in-test by the image crate's
  encoders: an ICO with a PNG frame, an ICO with a BMP frame, a JPEG, a GIF, an oversized image that
  must be downscaled, an output that would exceed `MAX_ICON_BYTES` (skipped), and a candidate that
  fails to decode (skips to the next candidate).
- The existing `macro_icon_fetch` integration tests extended with a served non-PNG candidate in
  front of a PNG one, proving the conversion and the fallback order.
- `site_icon.rs` rule tests updated: any web macro without an icon fetches on save, new or existing;
  a changed URL re-fetches; non-web macros never fetch.
- Gates: fmt, clippy, `cargo test --workspace`, the Windows GNU target checks (deck-host changed),
  and the full `scripts/check.sh` at the end.

## Left to the builder

- The exact `image` 0.25 feature names for decoding, verified against the version in `Cargo.lock`;
  if webp decoding is not available in that version, webp candidates are skipped gracefully and the
  design stands.
- Where the URL-changed comparison lives (the editor state already holds the stored definition; keep
  it a small pure function with its own tests).
- Wording updates: the `icons.rs` module doc ("asks the site once, when the owner saves" gains "or
  when its address changes"), the AGENTS.md approved-exceptions list, and the known-gaps entries in
  `docs/compatibility.md` and the README that say non-PNG icons are rejected.
