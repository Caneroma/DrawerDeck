# Icons, One-Scan Pairing and the iPhone Full Screen Hint: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every web macro shows its site's favicon on every surface, one QR scan pairs any phone (app or browser, decided automatically), and an iPhone owner sees the full screen path instead of a hidden button.

**Architecture:** Icons are normalized once, at fetch time in the host, to PNG, so the window, phone and browser never disagree. The pairing QR carries the browser link with the app payload in its fragment; the web page attempts one `deck://` handoff and otherwise pairs in the browser; the app registers as a `deck://` handler and parses both link forms with its existing strict validation. The Add to Home Screen hint moves to where an iPhone owner lands first.

**Tech Stack:** Rust host + egui desktop, plain ES-module web client, Kotlin/Compose Android, Node built-in tests, Gradle JVM tests.

**Specs:** `docs/superpowers/specs/2026-12-21-macro-favicon-design.md` (approved, image crate approved by the owner), `docs/superpowers/specs/2026-12-21-one-scan-pairing-design.md` (approach approved by the owner), and the in-chat decision of 2026-12-21 for the iPhone hint (surface the existing Add to Home Screen path on the pairing landing; the meta tags and icons already exist).

## Global Constraints

- Frozen toolchains and dependencies (AGENTS.md). One approved exception for this plan, owner-approved 2026-12-21: `image` 0.25 (already in `Cargo.lock`) becomes a direct dependency of `deck-host`, default features off, decode features only (png, ico, jpeg, gif, and webp where that version supports decoding). Record it in the AGENTS.md approved-exceptions list.
- Pairing gates unchanged: single-use token, fresh device signature, explicit owner approval, certificate pinning by `fp`. No new wire fields; protocol version 1 stays frozen.
- UI copy: plain sentences a non-technical person understands. No exclamation marks, no em dashes, no jargon, no store publishing mentions.
- Commits: `<area>: <summary>`, explicit paths only, never `git add -A`, never push or tag.
- Gates per area: Rust `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` plus both Windows GNU target checks when host code changed; web `node --test 'web/test/**/*.test.js'`; Android `./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`.
- Never port 47653, never `~/.local/share/deck`, `~/Applications`, `~/Downloads`; unset `DISPLAY` and `WAYLAND_DISPLAY`; GUI and browsers only in Docker; no sudo.
- TDD: the failing test first, never weaken a test to make it pass.

## Review Focus

Five inputs the specs imply but a naive build could get wrong; each line's test is pinned in the owning task.

1. A PC name with spaces, an ampersand and an apostrophe must survive the QR fragment and come back out identically on the phone and in the browser. Pinned in Task 3 (round-trip test with the name `Rijhan's PC & Co`).
2. A fetched icon whose PNG re-encode would exceed 64 KiB is skipped and the next candidate is tried; nothing oversized is ever stored. Pinned in Task 1.
3. An ICO whose frames are BMP only (no PNG frame inside) still converts. Pinned in Task 1.
4. A pairing fragment with a token but no app fields makes no handoff attempt; browser pairing proceeds alone. Pinned in Task 4.
5. An https pairing link with a short fingerprint or a missing name parses to null on Android and the app shows its plain error; no crash. Pinned in Task 5.

---

### Task 1: The host converts every fetched icon to PNG

**Files:**
- Modify: `crates/host/Cargo.toml` (add the approved `image` dependency, default-features off, decode features only)
- Modify: `crates/host/src/macros/icons.rs`
- Test: `crates/host/src/macros/icons.rs` (unit tests, fixtures built in-test with the image crate's encoders)

**Interfaces:**
- Consumes: the existing `sniff_icon_mime`, `find_icon`, `MAX_ICON_BYTES`.
- Produces: `pub fn convert_icon_to_png(bytes: &[u8]) -> Option<Vec<u8>>` (sniffs internally, PNG passthrough, JPEG/GIF/WebP/ICO decode, largest frame for ICO, downscale to at most `pub const MAX_ICON_DIMENSION: u32 = 256` on the long edge, PNG re-encode; `None` on any failure or when the result would exceed `MAX_ICON_BYTES`) and the guarantee that `find_icon` only ever returns `SiteIcon { mime_type: "image/png", .. }`.

- [ ] **Step 1: Write the failing tests**

Test names and assertions, all against `convert_icon_to_png`:
`png_passthrough_is_unchanged` (a real encoded PNG comes back byte-identical), `jpeg_becomes_png` (result sniffs as PNG), `gif_becomes_png`, `ico_with_png_frame_becomes_png`, `ico_with_only_bmp_frames_becomes_png`, `oversized_input_is_downscaled_to_256` (encode a 600x400 JPEG, result decodes to 256 wide), `result_over_max_bytes_is_rejected` (a wide noisy image that re-encodes over 64 KiB returns `None`), `garbage_is_rejected` (`b"not an image"` and empty return `None`), plus `find_icon` integration: the store only ever receives `image/png` (drive `find_icon` against the existing test server helpers with a JPEG candidate before a PNG one; the PNG is stored after the JPEG converts).

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p deck-host icons`
Expected: FAIL, `convert_icon_to_png` not found.

- [ ] **Step 3: Implement**

Add the approved dependency line to `crates/host/Cargo.toml`. Implement `convert_icon_to_png` with `image::load_from_memory` (the sniffed bytes), `image::imageops::resize` with `FilterType::Triangle` when a side exceeds `MAX_ICON_DIMENSION`, and PNG re-encode into a `Vec`. In `find_icon`, after a successful sniff, call the converter; `None` skips the candidate exactly like a failed fetch. Update the module doc line to say the host converts what it keeps.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p deck-host icons && cargo test -p deck-host --test macro_icon_fetch`
Expected: PASS, including the extended integration test.

- [ ] **Step 5: Commit**

```bash
git add crates/host/Cargo.toml crates/host/src/macros/icons.rs
git commit -m "host: convert fetched site icons to png at save time"
```

### Task 2: The editor fetches an icon whenever one is missing or the address changed

**Files:**
- Modify: `crates/desktop/src/macros/site_icon.rs`, `crates/desktop/src/macros/view.rs`, `crates/desktop/src/macros/editor_state.rs` if the removal flag lives there
- Test: in the same files' test modules

**Interfaces:**
- Consumes: Task 1's guarantee that stored icons are PNG (the existing `decode` gate then always passes).
- Produces: `pub fn tries_icon_on_save(form: &MacroForm, url_changed: bool, icon_removed: bool) -> bool` (true iff `kind == MacroKind::Url` and (`url_changed` or (`site_icon.is_none()` and not `icon_removed`))); `pub fn url_changed(form: &MacroForm, stored: &MacroDefinition) -> bool` (exact trimmed string compare of the URL); `view.rs` keeps a session flag set by the Remove icon action and cleared when the editor opens; a failed fetch after a URL change clears the stored icon.

- [ ] **Step 1: Write the failing tests**

`tries_icon_on_save`: any web form without an icon tries (new or existing); `url_changed` true tries even with an icon; `icon_removed` true blocks the missing-icon try; command macros never try. `url_changed`: same URL false, edited URL true, whitespace-only difference false. View-level: after Remove icon, a save does not start a fetch; after a URL edit and save, a fetch starts.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p deck-desktop macros`
Expected: FAIL, new rule signature not implemented.

- [ ] **Step 3: Implement**

Replace `tries_icon_on_first_save` with the two new pure functions in `site_icon.rs`. In `view.rs`, set the removal flag in `remove_icon`, clear it in `open`, compute `url_changed` against the loaded definition, and gate both `start_icon_job` call sites on the new rule. In `poll_icon_jobs`, when a fetch that followed a URL change fails, call the existing clear-icon path so the old site's icon does not linger. Automatic fetches stay silent; the manual action keeps reporting.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p deck-desktop macros`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/desktop/src/macros/site_icon.rs crates/desktop/src/macros/view.rs crates/desktop/src/macros/editor_state.rs
git commit -m "desktop: fetch a web link's icon on save when it is missing or its address changed"
```

### Task 3: One QR: the pairing link carries the app payload

**Files:**
- Modify: `crates/host/src/qr.rs` (link building), the CLI pairing panel (grep `deck://pair` in `crates/host/src` for its print), `crates/desktop/src/host.rs` and the Connect page column that renders the QR
- Test: `crates/host/src/qr.rs` tests and the desktop display tests

**Interfaces:**
- Consumes: the existing `deck://pair?v=1&host=&name=&addr=&fp=&token=` builder in `qr.rs`.
- Produces: the browser pairing link in the exact fragment form `https://<address>/#pair=<token>&fp=<64 hex>&host=<host id>&name=<percent-encoded pc name>&addr=<address>` with one `addr` per advertised address, percent-encoding for the name, and the QR image encoding this link. The token-only form stays valid input for every consumer. The desktop shows Copy buttons for the pairing link and the app link; the CLI panel prints both.
- The fragment contract (keys `pair`, `fp`, `host`, `name`, `addr`) is shared with Tasks 4 and 5; do not rename keys.

- [ ] **Step 1: Write the failing tests**

`qr.rs`: the pairing link contains all five keys in order, the name is percent-encoded, every advertised address appears, and a name like `Rijhan's PC & Co` round-trips (decode with the same helper the test writes). A link with a token still parses as the plain browser form. Desktop: the QR encodes the pairing link, not the app link, and both copy buttons exist.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p deck-host qr && cargo test -p deck-desktop`
Expected: FAIL on the new assertions.

- [ ] **Step 3: Implement**

Extend the browser-link builder in `qr.rs` with the fragment fields; keep the `deck://` builder unchanged. Point the QR content at the browser link. Update the Connect page copy buttons and the CLI panel to print both links, plain wording.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p deck-host qr && cargo test -p deck-desktop && cargo check -p deck-host --target x86_64-pc-windows-gnu`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/host/src/qr.rs crates/desktop/src/host.rs
git commit -m "pairing: one qr for the app and the browser, links behind copy buttons"
```

(Add the CLI panel file to the same commit with its explicit path.)

### Task 4: The web page hands off to the app once

**Files:**
- Create: `web/public/js/core/pair-handoff.js`
- Modify: the pairing view module that handles `#pair=` landing (grep `parsePairingInput` for its caller), `web/public/js/ui/copy.js` (strings)
- Test: `web/test/pair-handoff.test.js`

**Interfaces:**
- Consumes: the Task 3 fragment contract: keys `pair`, `fp`, `host`, `name`, `addr`, values percent-encoded.
- Produces: `export function appHandoffFromFragment(fragment) -> { deckLink, settleMs } | null` (null when the token or any app field is missing or the fingerprint is not 64 hex; `deckLink` is a fully valid `deck://pair?v=1&host=..&name=..&addr=..&fp=..&token=..` string, name percent-encoded); `export const HANDOFF_SETTLE_MS = 1500`; `export function shouldAttemptHandoff(userAgent) -> boolean` (true only when the user agent identifies Android; iPhone, iPad and desktop browsers return false so Safari never shows a cannot-open alert and browser pairing starts immediately).

- [ ] **Step 1: Write the failing tests**

`appHandoffFromFragment`: full fields build the exact expected link (fixed inputs, whole string asserted); unknown extra keys are ignored; token-only fragment returns null; short `fp` returns null; empty name returns null; a name with spaces, `&` and an apostrophe encodes and decodes back identically. `shouldAttemptHandoff`: an Android phone UA true; an iPhone UA false; an iPad UA false; a desktop Chrome UA false. The handoff wiring, tested with a fake document following the existing fake-doc test pattern: when the page becomes hidden inside the settle window the browser pairing is cancelled and the stand-down note shows (the single-use token is left for the app); when the page stays visible to the end of the window the existing pairing continues; the "Open the app" fallback link is present during the window.

- [ ] **Step 2: Run to verify they fail**

Run: `node --test 'web/test/**/*.test.js'`
Expected: FAIL, module not found.

- [ ] **Step 3: Implement**

Pure builder and gate in `pair-handoff.js` (reuse `parsePairingInput`'s tokenizer patterns). In the pairing view: on landing, when `shouldAttemptHandoff` and `appHandoffFromFragment` return a link, show the note, navigate once to the `deckLink`, listen for the page being hidden during `HANDOFF_SETTLE_MS` (hidden: stand down, the app is pairing, never send the browser pairing request; still visible after the window: continue the existing browser pairing), and keep a plain "Open the app" fallback link visible during the window. Non-Android devices skip the handoff and pair in the browser immediately.

- [ ] **Step 4: Run the tests**

Run: `node --test 'web/test/**/*.test.js'`
Expected: PASS, all suites.

- [ ] **Step 5: Commit**

```bash
git add web/public/js/core/pair-handoff.js web/public/js/ui/copy.js web/test/pair-handoff.test.js
git commit -m "web: try the app once when a pairing link carries its fields"
```

(Add the pairing view module's path to the same commit with its explicit path.)

### Task 5: Android opens deck links and reads both pairing forms

**Files:**
- Modify: `android/app/src/main/java/com/rijhan/deck/core/net/PairingPayload.kt` (or a sibling file `PairingWebLink.kt` if that keeps files focused), `android/app/src/main/AndroidManifest.xml`, `android/app/src/main/java/com/rijhan/deck/MainActivity.kt`, the pairing screen's input path
- Test: the existing JVM test module beside the current `parsePairingUri` tests

**Interfaces:**
- Consumes: the Task 3 fragment contract and the existing `PairingPayload` + validation helpers.
- Produces: `fun parsePairingWebLink(raw: String): PairingPayload?` (https or http scheme; addresses from the `addr` fragment params when present, else the link's own authority; `fp`, `host`, `name`, `token` from the fragment; same strict validation and null-on-malformed as `parsePairingUri`); a `deck://pair` intent filter on `MainActivity` with `singleTop`; `MainActivity` routes an incoming pairing link on cold start and through `onNewIntent`; already-paired routing: same host id opens the app with a plain already-paired note, a different host id shows a plain note to remove the current PC in Settings first, and no pairing starts in either case.

- [ ] **Step 1: Write the failing tests**

`parsePairingWebLink`: the full form parses to the same `PairingPayload` as the equivalent `deck://` link; a 63-character `fp` returns null; missing `name` returns null; no `addr` params falls back to the link's own authority; unknown fragment keys are ignored; garbage returns null. Routing: an intent with a pairing URI routes to the pairing screen with the payload when unpaired (pure helper test); when paired with the same host id the result is the already-paired note and no pairing start; when paired with a different host id the result is the remove-first note and no pairing start.

- [ ] **Step 2: Run to verify they fail**

Run: `cd android && ./gradlew :app:testDebugUnitTest --no-daemon`
Expected: FAIL, new parser not found.

- [ ] **Step 3: Implement**

Parser beside `parsePairingUri`, reusing its helpers. Manifest: add the VIEW/BROWSABLE/DEFAULT intent filter, scheme `deck`, host `pair`, and `launchMode="singleTop"` on `MainActivity`. `MainActivity`: handle the initial intent and `onNewIntent`, route to the pairing screen when unpaired, and show the plain already-paired or remove-first note when paired. The pairing input path tries `parsePairingUri`, then `parsePairingWebLink`; update the paste field hint to plain wording for both.

- [ ] **Step 4: Run the tests**

Run: `cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`
Expected: PASS, APK built.

- [ ] **Step 5: Commit**

```bash
git add android/app/src/main/AndroidManifest.xml android/app/src/main/java/com/rijhan/deck/MainActivity.kt android/app/src/main/java/com/rijhan/deck/core/net/PairingPayload.kt
git commit -m "android: open deck pairing links and read the browser pairing form"
```

(Add the pairing screen and test paths with their explicit paths.)

### Task 6: The iPhone full screen hint lands where iPhone owners land

**Files:**
- Modify: the pairing view module (same file as Task 4's wiring), `web/public/js/ui/copy.js`
- Test: `web/test/` beside the existing fullscreen tests

**Interfaces:**
- Consumes: the existing `showHomeScreenHint({ supported, standalone })` rule and the existing `fullScreenHomeHint` / `fullScreenHomeBody` copy.
- Produces: the Add to Home Screen hint rendered on the pairing landing when full screen is unsupported and the page is not standalone; the Settings entry stays.

- [ ] **Step 1: Write the failing test**

The pairing landing renders the hint node when `supported: false, standalone: false`, and does not when standalone. Existing fullscreen tests keep passing.

- [ ] **Step 2: Run to verify it fails**

Run: `node --test 'web/test/**/*.test.js'`
Expected: FAIL on the new assertion.

- [ ] **Step 3: Implement**

Render the hint card on the pairing landing using the existing rule and copy; no new copy inventions, plain wording.

- [ ] **Step 4: Run the tests**

Run: `node --test 'web/test/**/*.test.js'`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add web/public/js/ui/copy.js
git commit -m "web: show the full screen hint where iphone owners land first"
```

(Add the pairing view and test paths with their explicit paths.)

### Task 7: Records and the full gates

**Files:**
- Modify: `AGENTS.md` (approved-exceptions list), `CHANGELOG.md` (unreleased entries), `docs/setup.md` (pairing steps: one scan, both surfaces), `docs/compatibility.md` (dated addendum), `README.md` (known limitations rows for icons and the browser), `docs/smoke-test.md` (real-phone rows: scan with the camera app, the deck link opening the app, Add to Home Screen on iPhone)

- [ ] **Step 1: Update the records**

AGENTS.md exception entry for the approved `image` dependency; CHANGELOG entries for the three features; setup doc pairing steps; compatibility addendum with what was run; README rows; smoke list rows for the untestable-here flows.

- [ ] **Step 2: Run the full gates**

Run: `export PATH="$HOME/.cargo/bin:$PATH" && unset DISPLAY WAYLAND_DISPLAY && ./scripts/check.sh && ./scripts/verify-web.sh`
Expected: exit 0 both; record the counts.

- [ ] **Step 3: Commit**

```bash
git add AGENTS.md CHANGELOG.md docs/setup.md docs/compatibility.md README.md docs/smoke-test.md
git commit -m "docs: icons, one-scan pairing and the iphone hint in the records"
```

---

### Task 8: Web touchpad input in real browsers (debug first)

The owner's report: the touchpad does not work in the browser client in Chrome. The code accepts
mouse pointers and captures them (`touchpad.js:94-113`), and the headless check passes with
synthetic events that stay inside the pad, so the failure lives in what synthetic events do not
do. Investigate before fixing anything; no fix without a reproduced root cause.

**Files:**
- Investigate first: `web/public/js/pages/touchpad.js`, the `gestures-*.js` modules it feeds, `web/public/css/pages/touchpad.css` (`touch-action: none` is set), and whatever sets the `ready` gate (`isReady` from the store).
- Modify: wherever the root cause is; plus `scripts/verify-web-driver.mjs` for a check that reproduces the real-world pattern.
- Test: `web/test/` unit tests plus the extended driver check.

**Hypotheses to test, in order (evidence so far):**
1. A real touch stream in mobile Chrome (pointerType `touch`): the browser may claim the gesture (pointercancel) despite `touch-action: none`, or the `touchstart`/`touchmove` `preventDefault` interacts with the pointer stream.
2. The `ready` gate never turns true on a real pairing (connection or input-scope state), silently dropping every event at `touchpad.js:94`.
3. Real drag patterns: moves that leave the pad bounds mid-drag and capture loss (`lostpointercapture` is wired to cancel at `touchpad.js:109`), which synthetic centered events never exercise.

- [ ] **Step 1: Read the input path end to end and extend the driver check to real-world patterns**

Add to `scripts/verify-web-driver.mjs` a touchpad check that drives a pointerdown, moves that exit the pad bounds mid-drag, a pointerup, and a `touch`-typed event stream, asserting the events reach the sender (the existing check's send-counting pattern). Run `./scripts/verify-web.sh` and record which pattern fails.

- [ ] **Step 2: Run the extended check three times**

Run: `unset DISPLAY WAYLAND_DISPLAY && ./scripts/verify-web.sh`
Expected: a reproduced failure, or three stable passes that rule out a driver-level cause and point the investigation at the `ready` gate or the device.

- [ ] **Step 3: Fix the root cause found, with a failing unit test first**

The failing unit test covers the changed logic in `web/test/`. No fix without the reproduced cause; if the cause is the `ready` gate, fix the gate or its hint, not the recogniser.

- [ ] **Step 4: Run the web suite and the browser check twice**

Run: `node --test 'web/test/**/*.test.js' && unset DISPLAY WAYLAND_DISPLAY && ./scripts/verify-web.sh`
Expected: all pass, twice.

- [ ] **Step 5: Commit**

```bash
git add scripts/verify-web-driver.mjs
git commit -m "web: fix the touchpad pointer stream in real browsers"
```

(Add the touched page and test files with their explicit paths.)

## Execution order for parallel workers

Wave 1 (files disjoint): Task 1 (capable model), Task 3 (capable model), Task 4, Task 5, Task 8 (capable model, debug). Wave 2: Task 2 (after Task 1's review), Task 6 (after Task 4's review, shared web files). Wave 3: Task 7 after everything. Gradle runs only in Task 5; cargo workers serialize on the target lock, which is expected.
