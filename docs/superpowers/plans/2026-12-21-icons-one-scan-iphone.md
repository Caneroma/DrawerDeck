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
- Modify: `AGENTS.md` (approved-exceptions list gains the `image` 0.25 decode-only dependency of `deck-host`; layout notes for the Android/web grouped home and the removed nav; update any known-gap line that still says non-PNG site icons are rejected), `CHANGELOG.md` (unreleased entries: icons for every web macro, one-scan pairing, iPhone full screen hint, certificate warning explainer, touchpad fix, grouped remote home, sharper radii), `docs/setup.md` (pairing steps: one scan, app or browser; the certificate warning; Add to Home Screen on iPhone; touchpad on a phone browser), `docs/compatibility.md` (dated addendum for this plan with what was run and what was not), `README.md` (verification and known-limitations rows updated: non-PNG icons no longer rejected, grouped home, browser full screen hint, touchpad), `docs/smoke-test.md` (real-phone rows: scan with the camera app with and without the app, the deck link opening the app, Add to Home Screen on iPhone, the certificate warning flow, touchpad with a finger in Chrome, grouped home on device, favicons on the phone), `docs/security.md` (one paragraph on the one-scan handoff: the fragment carries the token and app fields, the same pairing gates and pinning apply, the browser page stands down when the app takes over), `docs/ui-review.md` (short note on the grouped home design and the sharper radius family).

- [ ] **Step 1: Update the records** for every feature above; plain wording, no exclamation marks, no em dashes, no jargon in UI-facing docs; no store-publishing mentions.
- [ ] **Step 2: Run the full gates**

Run: `export PATH="$HOME/.cargo/bin:$PATH" && export ANDROID_HOME="$HOME/Android/Sdk" && export JAVA_HOME=/home/cane/.jdks/temurin-17 && unset DISPLAY WAYLAND_DISPLAY && ./scripts/check.sh && ./scripts/verify-web.sh`
Expected: exit 0 both; record the counts (Rust tests, web tests, Android tests, APK size and sha256, browser check counts). If the media wheel check in `verify-web.sh` flakes, record each run's result; do not hide it.

- [ ] **Step 3: Commit**

```bash
git add AGENTS.md CHANGELOG.md docs/setup.md docs/compatibility.md README.md docs/smoke-test.md docs/security.md docs/ui-review.md
git commit -m "docs: icons, one-scan pairing, grouped home and the fixes in the records"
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

### Task 9: The certificate warning is expected, not alarming

The owner approved this on 2026-12-21 after the why-behind-https was answered. Three plain additions, no
security change, no attempt to remove the browser's warning screen.

**Files:**
- Modify: the Connect page numbered steps in `crates/desktop` (the pairing QR area; start from Task 3's landed state), the web pairing view first-run note (`web/public/js/ui/pairing.js` plus `copy.js`; start after Task 4's fix round lands), `docs/setup.md`.
- Test: following the existing desktop copy and web pairing view test patterns.

**Interfaces:**
- Consumes: the existing numbered-steps copy structure on the Connect page and the browser storage helper in the web store.
- Produces: one numbered step on the PC's Connect page; a once-per-device note on the web pairing page (a stored flag, shown once, never again); a troubleshooting paragraph in `docs/setup.md`.

**Wording (approved; the owner made step 3 browser-neutral on 2026-12-21 so it covers Chrome's
Advanced/Proceed and iPhone Safari's Show Details/visit this website alike):**
- Connect page step: "If your browser shows a privacy warning the first time, it is expected. This PC issues its own certificate. Open the details and continue to the page."
- Web pairing note, once: "Your browser warned you because this PC issues its own certificate. That is normal here."
- Setup guide: the same explanation in the troubleshooting section, with "Open the details and continue to the page."

- [ ] **Step 1: Write the failing tests** — the Connect steps include the new step; the web note renders once and not again once the flag is stored.
- [ ] **Step 2: Implement** with the wording above, no exclamation marks, no em dashes.
- [ ] **Step 3: Run the gates** — `cargo test -p deck-desktop` and `node --test 'web/test/**/*.test.js'`.
- [ ] **Step 4: Commit**

```bash
git add docs/setup.md
git commit -m "pairing: explain the browser certificate warning where people meet it"
```

(Add the desktop steps file and the web pairing files with their explicit paths.)

### Task 10: Sharper radius family (Android and web)

Owner-approved on 2026-12-21: the current radii read too rounded. Spec:
`docs/superpowers/specs/2026-12-21-grouped-remote-home-design.md` (section "Sharper radius family").

**Files:**
- Modify: `android/app/src/main/java/com/rijhan/deck/ui/theme/Dimensions.kt`; `web/public/css/tokens.css`; every CSS file using the old web radius tokens (`web/public/css/`).
- Test: the existing Android JVM tests and web tests; add or update token tests only if one already asserts the tokens.

**Interfaces:**
- Consumes: nothing.
- Produces: Android `DeckShapes` values: card 16, tile 16, sheet top 20, trackpad 20, tray 14, dialog 18, control 12, field 12, segment 12, inset 12, banner 10, key 8, badge 6. Web tokens: `--r-8: 8px`, `--r-12: 12px`, `--r-16: 16px`, `--r-20: 20px` (old 12 to 8, 16 to 12, 22 to 16, 28 to 20), every usage updated, no old names left.

- [ ] **Step 1: Update the Android shapes.** Change the `DeckShapes` values to the table. Grep the Android UI for `RoundedCornerShape(` literals outside Dimensions.kt and map any that belong to the family the same way (leave `CircleShape` and pill shapes alone).
- [ ] **Step 2: Update the web tokens.** Rename the four tokens in `tokens.css` to the value names and update every `var(--r-12|16|22|28)` usage per the mapping. Grep to confirm no old token name remains.
- [ ] **Step 3: Run the gates.** `export ANDROID_HOME="$HOME/Android/Sdk" JAVA_HOME=/home/cane/.jdks/temurin-17 && cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`, then from the root `node --test 'web/test/**/*.test.js'`. Both pass.
- [ ] **Step 4: Commit**

```bash
git add android/app/src/main/java/com/rijhan/deck/ui/theme/Dimensions.kt web/public/css/tokens.css
git commit -m "ui: sharper corner radii across the app and the web client"
```

(Add any other CSS file you changed with its explicit path.)

### Task 11: Android grouped remote home (replaces the bottom bar and rail)

Spec: `docs/superpowers/specs/2026-12-21-grouped-remote-home-design.md`. Owner approved direction A on
2026-12-21 from mockup v3. Start after Task 10 lands so the new components use the sharper shapes.

**Files:**
- Create: `android/app/src/main/java/com/rijhan/deck/ui/home/HomeModel.kt` (pure group and card model), `android/app/src/main/java/com/rijhan/deck/ui/home/HomeScreen.kt` (home composable and its cards), `android/app/src/main/java/com/rijhan/deck/ui/home/HomeHeader.kt` if needed.
- Modify: `android/app/src/main/java/com/rijhan/deck/ui/DeckHome.kt` (destination state: home, group, page; system back; streams per destination), `android/app/src/main/java/com/rijhan/deck/ui/shell/DeckShell.kt` (no tab bar or rail; group header with back chevron and segment switcher), delete dead shell files (`DeckTabBar.kt`, `DeckRail.kt`, `NavItem.kt`, `TabBarSizing.kt`, `TabLabelFit.kt`, `RailFit.kt`, `RailScrollHint.kt`, `TabPresence.kt`, `PageIcons.kt`, `SettingsNavItem.kt` and their tests) once nothing references them.
- Test: `android/app/src/test/java/com/rijhan/deck/ui/home/` new JVM tests; update `android/app/src/test/java/com/rijhan/deck/ui/DeckHomeStreamsTest.kt` and the shell tests.

**Interfaces:**
- Consumes: `PageLayout.resolve`, `PageConfig`, `PageType`, `streamsFor`, `state.system`, `state.macros`, `state.media`, `controller.runMacro`, `controller.mediaControl`, `controller.watch`, `SettingsSheet`, `ConnectionIndicator`, `ConnectionBanner`.
- Produces: `enum class HomeGroupId { MONITOR, BUTTONS, MEDIA, INPUT }`; `data class HomeGroup(val id: HomeGroupId, val title: String, val pages: List<PageConfig>)`; `fun homeGroups(pages: List<PageConfig>): List<HomeGroup>` (fixed membership; group order by first enabled page in the layout; pages in layout order; empty groups dropped); `fun homeStreams(): Set<Stream>` (STREAM_SYSTEM, STREAM_MACROS, STREAM_MEDIA); destination helpers for home, group with selected page, and back.

- [ ] **Step 1: Write the failing model tests first.** `homeGroups`: membership and titles; order follows the layout; disabled pages dropped; a group with all pages disabled is dropped; empty list returns empty; two-page groups keep layout order. `homeStreams` equals the three streams. Destination transitions: open group, switch segment, back to home. Home card model: first four macros in the existing section order, media transport state, monitor placeholder before the first snapshot.
- [ ] **Step 2: Run to verify they fail.** `cd android && ./gradlew :app:testDebugUnitTest --no-daemon`; the new tests fail to compile or fail.
- [ ] **Step 3: Implement the home and group pages.** Build `HomeScreen` per the spec (header with PC name and connection indicator; Monitor, Buttons, Media, Input cards in group order; Settings row opening the existing sheet). Macro keys reuse the Macros page key design (favicon via `controller.macroIcon`, glyph fallback, confirm dot, confirm dialog for confirm macros). Media transport calls `controller.mediaControl` with the same actions and enabled rules as the media page. Chips open the group with the chosen segment. Two-page groups show the group title and a segment switcher; single-page groups open straight to the page title without segments. Back chevron and system back return home. Replace the shell: no tab bar, no rail; the home uses a two-column grid at wide widths; opened pages keep their content unchanged. Home watches `homeStreams()` while active and group pages watch `streamsFor(page.type)` as today.
- [ ] **Step 4: Run the Android gate.** `./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`; all pass, APK built.
- [ ] **Step 5: Commit**

```bash
git add android/app/src/main/java/com/rijhan/deck/ui/home android/app/src/main/java/com/rijhan/deck/ui/DeckHome.kt android/app/src/main/java/com/rijhan/deck/ui/shell/DeckShell.kt
git commit -m "android: grouped remote home replaces the bottom bar and rail"
```

(Add every deleted shell file and test path with its explicit path.)

### Task 12: Web client grouped home (same pattern)

Spec: `docs/superpowers/specs/2026-12-21-grouped-remote-home-design.md`. Start after Task 10 lands.
Can run in parallel with Task 11 (web and Android files are disjoint).

**Files:**
- Create: `web/public/js/core/home-model.js` (pure group model, mirrors Android `homeGroups`), `web/public/js/ui/home.js` (home view and group view), tests `web/test/ui/home.test.js` and `web/test/core/home-model.test.js`.
- Modify: `web/public/js/ui/shell.js`, `web/public/js/ui/nav.js` (replace with home navigation; delete dead helpers and their tests), `web/public/js/ui/router.js` (home route `#/`), `web/public/js/ui/copy.js` (any new plain labels), CSS in `web/public/css/`.

**Interfaces:**
- Consumes: the store state (`system`, `macros`, `media`, `layout`, `status`), `routeHash`, `copy`, the icons helper, `bindFullscreenButton`, the existing page views.
- Produces: home route `#/`; `homeGroups(pages)` returning the same groups as Android (ids `monitor`, `buttons`, `media`, `input`; titles Monitor, Buttons, Media, Input); group view with back link and segments; home watches the system, macros and media streams while active.

- [ ] **Step 1: Write the failing model tests first.** `homeGroups` mirrors the Android cases (membership, order, disabled pages, empty groups); the home route resolves to the home view; segment selection routes to the right page; the old nav helpers are gone.
- [ ] **Step 2: Run to verify they fail.** `node --test 'web/test/**/*.test.js'`.
- [ ] **Step 3: Implement the home and group views** per the spec: header with PC name, connection dot and the full screen button; Monitor, Buttons (macro keys with favicons and confirm handling), Media (transport), Input (chips), Settings row opening the existing sheet; opened groups with back header and segments; page routes unchanged; landscape uses the two-column grid; the pairing landing and its iPhone hint stay untouched.
- [ ] **Step 4: Run the web gate.** `node --test 'web/test/**/*.test.js'` and `unset DISPLAY WAYLAND_DISPLAY && ./scripts/verify-web.sh` (the driver's page routes may need updating for the home/group paths; keep the checks' intent).
- [ ] **Step 5: Commit**

```bash
git add web/public/js/core/home-model.js web/public/js/ui/home.js web/test/ui/home.test.js web/test/core/home-model.test.js
git commit -m "web: grouped remote home replaces the bottom bar and rail"
```

(Add every modified and deleted file with its explicit path.)

## Power control tasks (owner approved the design on 2026-12-21)

Spec: `docs/superpowers/specs/2026-12-21-pc-power-control-design.md`. Off by default; the PC window
grants per device; the phone shows a disabled section with the hint while off; wake is a separate
Wake-on-LAN path not gated by the grant; the host refuses power actions in `--dev` mode.

### Task 13: Power wire: scope 6 and the system power request

**Files:**
- Modify: `protocol/deck/v1/deck.proto`: add `SCOPE_SYSTEM_POWER = 6` to `enum Scope`; add `enum PowerAction { POWER_ACTION_UNSPECIFIED = 0; POWER_ACTION_POWER_OFF = 1; POWER_ACTION_SUSPEND = 2; POWER_ACTION_RESTART = 3; }`, `message SystemPowerRequest { PowerAction action = 1; }`, `message SystemPowerResult { PowerAction action = 1; }`; add `SystemPowerRequest system_power = 18;` to the `Request` oneof and `SystemPowerResult system_power_result = 15;` to the `Response` oneof (new numbers only).
- Regenerate `web/public/js/core/proto-schema.js` with `python3 scripts/gen-web-proto.py` (the Node suite checks it is current; the web client itself gets no power UI).
- Modify: `docs/protocol.md` (the new scope and messages), `crates/host/src/router.rs` (dispatch arm for `Request::SystemPower`: require `SCOPE_SYSTEM_POWER`, refusing with the same generic non-enumerating error as other scopes; until Task 14 lands, reply a plain not-available error).
- Test: `crates/protocol/tests/roundtrip.rs` (encode/decode of the new request, result and scope value), a router scope-gate test (a request without scope 6 is refused; the error is generic), `node --test 'web/test/**/*.test.js'` (schema freshness).

**Interfaces:**
- Consumes: existing `Scope`, `Request`, `Response`, router scope check.
- Produces: proto messages above; `Request::SystemPower(SystemPowerRequest)` and `Response::SystemPowerResult(SystemPowerResult)` on the Rust side; Android protobuf-javalite classes generated from the proto at build (no manual edit); regenerated web schema.

- [ ] **Step 1: Write the failing tests** (proto roundtrip, router refusal without scope 6).
- [ ] **Step 2: Run them to verify they fail** (`cargo test -p deck-protocol`, `cargo test -p deck-host router`).
- [ ] **Step 3: Implement** the proto additions, run `python3 scripts/gen-web-proto.py`, add the router arm and scope check, update `docs/protocol.md`.
- [ ] **Step 4: Run the gates** (`cargo test -p deck-protocol`, `cargo test -p deck-host`, `node --test 'web/test/**/*.test.js'`).
- [ ] **Step 5: Commit**

```bash
git add protocol/deck/v1/deck.proto web/public/js/core/proto-schema.js docs/protocol.md crates/host/src/router.rs
git commit -m "proto: system power scope and request"
```

### Task 14: Host executes power actions through a backend

**Files:**
- Create: `crates/host/src/power.rs`.
- Modify: `crates/host/src/lib.rs`, `crates/host/src/router.rs`, `crates/host/src/server.rs` (backend in `ServerDeps`, real backend by default; `--dev` passes a refusing backend), `crates/host/Cargo.toml` (Windows target features for shutdown and suspend on the already-approved `windows` crate; verify exact feature names against 0.57).
- Test: unit tests in `power.rs`; a loopback integration test pairing a device whose stored scopes include scope 6, granting it, sending `SystemPowerRequest`, and asserting the fake backend received the action; and a refusal test without the scope.

**Interfaces:**
- Consumes: Task 13's `SystemPowerRequest`/`SystemPowerResult` and scope gate.
- Produces: `pub enum PowerAction { PowerOff, Suspend, Restart }` with mapping from the proto enum; `pub trait PowerBackend: Send + Sync { fn perform(&self, action: PowerAction) -> Result<(), PowerError>; }`; `PowerError` whose display text is a short plain message (never system output); `FakePowerBackend` (records actions, tests only); `ServerDeps.power: Arc<dyn PowerBackend>`; Linux implementation calling logind over D-Bus via `zbus` (`org.freedesktop.login1` `/org/freedesktop/login1` `org.freedesktop.login1.Manager` methods `PowerOff(false)`, `Suspend(false)`, `Reboot(false)`, Linux-only); Windows implementation using the `windows` crate shutdown/suspend APIs behind `cfg(windows)`; the `--dev` backend refuses every action with a plain message.

- [ ] **Step 1: Write the failing tests** (fake backend records the action; dev backend refuses; router replies ok with `SystemPowerResult` and invokes the backend; missing scope refused; backend error becomes a plain `ok=false` error).
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement** `power.rs`, wire it through `ServerDeps`/`Server`/router, add the Windows feature flags, keep the dev refusal.
- [ ] **Step 4: Run the gates** (`cargo test -p deck-host`, `cargo check -p deck-host --target x86_64-pc-windows-gnu`).
- [ ] **Step 5: Commit**

```bash
git add crates/host/src/power.rs crates/host/src/lib.rs crates/host/src/router.rs crates/host/src/server.rs crates/host/Cargo.toml
git commit -m "host: execute power actions through a backend"
```

### Task 15: PC window grants and revokes power controls per device

**Files:**
- Modify: `crates/host/src/devices.rs` (a method to set one scope on a device's stored `scope_numbers`: `pub fn set_scope(&mut self, device_id: &str, scope: Scope, enabled: bool) -> Result<bool, HostError>`, persisted, unknown id returns `Ok(false)`), `crates/host/src/server.rs` (`DeviceAdmin::set_power_control(&self, device_id: &str, enabled: bool) -> Result<bool, HostError>`: updates the store; when revoking, sends the device id on the `revoked` channel so its live connection closes at once), the desktop paired-devices card in `crates/desktop/src/right_column.rs` and its wiring in `crates/desktop/src/host.rs` (a "Power controls" toggle per device, off by default; reads whether scope 6 is in `scope_numbers`; calls `set_power_control`).
- Test: device store unit tests (grant, revoke, persisted, unknown id); a loopback test that a live connection is closed when its power scope is revoked; desktop display/model tests for the toggle (off by default, label plain).

**Interfaces:**
- Consumes: Task 13's `SCOPE_SYSTEM_POWER`; existing `DeviceStore`, `DeviceAdmin.revoked`, paired-devices card.
- Produces: `DeviceAdmin::set_power_control(device_id, enabled)`; the paired-devices card's per-device "Power controls" toggle.

- [ ] **Step 1: Write the failing tests.**
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement** the store method, the admin method with revocation broadcast, and the toggle in the paired-devices card.
- [ ] **Step 4: Run the gates** (`cargo test -p deck-host`, `cargo test -p deck-desktop`).
- [ ] **Step 5: Commit**

```bash
git add crates/host/src/devices.rs crates/host/src/server.rs crates/desktop/src/right_column.rs crates/desktop/src/host.rs
git commit -m "desktop: per-device power controls toggle"
```

### Task 16: Wake targets in the system snapshot and the phone Wake button

**Files:**
- Modify: `protocol/deck/v1/deck.proto` (add `message WakeTarget { string mac = 1; string broadcast = 2; }` and `repeated WakeTarget wake_targets = 15;` in `SystemSnapshot`), regenerate the web schema (`python3 scripts/gen-web-proto.py`), `docs/protocol.md`; `crates/host/src/system/` (collect wake targets: Linux reads `/sys/class/net/<iface>/address` plus the broadcast address from the existing `if-addrs` dependency; Windows uses `GetAdaptersAddresses` behind `cfg(windows)` with the needed feature flag on the `windows` crate; skip loopback, down and interfaces without a valid MAC or broadcast; pure parsing helpers with tests).
- Android: `PairedHost` gains `wakeTargets` (persisted with the paired host, default empty), `core/net/WakePacket.kt` with a pure `buildMagicPacket(mac: String): ByteArray` (6 bytes of 0xFF followed by 16 copies of the MAC) and `sendWake(targets)` (UDP broadcast, port 9, three packets half a second apart), the controller stores the wake targets from system snapshots, and the connect/pairing screen shows a "Wake this PC" button for a paired host with stored wake targets when the connection is down.
- Test: host parsing tests and a snapshot test; Android JVM tests for the exact 102-byte magic packet, target parsing, and the button-visibility rule.

**Interfaces:**
- Consumes: Task 13's regenerated proto, existing `SystemSnapshot`, `if-addrs`, `PairedHost` persistence.
- Produces: `WakeTarget` proto message; `buildMagicPacket(mac)` and `sendWake(targets)`; the connect screen's "Wake this PC" button.

- [ ] **Step 1: Write the failing tests.**
- [ ] **Step 2: Run them to verify they fail.**
- [ ] **Step 3: Implement** proto + regen, host collection, Android packet, persistence and button.
- [ ] **Step 4: Run the gates** (`cargo test -p deck-host`, `cargo check -p deck-host --target x86_64-pc-windows-gnu`, Android gate).
- [ ] **Step 5: Commit**

```bash
git add protocol/deck/v1/deck.proto web/public/js/core/proto-schema.js docs/protocol.md
git commit -m "system: expose wake targets and wake the pc from the phone"
```

(Add the host and Android files with their explicit paths.)

### Task 17: Phone power controls on the System page

**Files:**
- Modify: `android/app/src/main/java/com/rijhan/deck/ui/pages/system/SystemPage.kt` and a new `PowerSection.kt` beside it (Power group: Power off, Sleep, Restart; a confirm sheet per action in the existing sheet pattern; the section disabled with the hint when scope 6 is not granted), `core/control/DeckController.kt` (`sendSystemPower(action)` sending `SystemPowerRequest` and surfacing a plain notice on failure), `core/net/DeckConnection.kt` (request method for `SystemPowerRequest`), `ui/components/StateCopy.kt` (the hint text and confirm-sheet copy).
- Test: JVM tests for the disabled-section rule with the hint "Turn on power controls for this phone on the PC to use them here.", the confirm-sheet rule per action, the request mapping, and the granted path.

**Interfaces:**
- Consumes: Task 13's generated `SystemPowerRequest`/`PowerAction`, the granted scopes from the handshake (`AuthResult.granted_scopes`), `DeckController`, existing sheet components.
- Produces: the System page Power group, `DeckController.sendSystemPower(action)`.

- [ ] **Step 1: Write the failing tests.**
- [ ] **Step 2: Run them to verify they fail** (`cd android && ./gradlew :app:testDebugUnitTest --no-daemon`).
- [ ] **Step 3: Implement** the section, confirm sheets, controller/connection method and copy.
- [ ] **Step 4: Run the gate** (`./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`).
- [ ] **Step 5: Commit**

```bash
git add android/app/src/main/java/com/rijhan/deck/ui/pages/system android/app/src/main/java/com/rijhan/deck/core/control/DeckController.kt android/app/src/main/java/com/rijhan/deck/core/net/DeckConnection.kt
git commit -m "android: power controls on the system page"
```

(Add the copy and test files with their explicit paths.)

### Task 18: Power control records and gates

**Files:**
- Modify: `docs/security.md` (the power section: a stolen phone with the grant can power off the PC; revoking the grant closes its live connection and unpairing removes it; wake is unauthenticated at the network layer by nature and the BIOS or UEFI setting is the real switch), `docs/setup.md` (turn on Power controls per device on the PC; Wake-on-LAN in the BIOS or UEFI and network driver note), `docs/compatibility.md` (dated addendum: what was run, what was not: Windows power path type-checked only, real WoL untested, real phone confirm sheet untested), `README.md`, `CHANGELOG.md`, `docs/smoke-test.md` (power off, sleep, restart on a real PC; wake with WoL enabled; the disabled hint without the grant), `AGENTS.md` (approved exceptions: the extra Windows crate feature flags for shutdown/suspend and adapter addresses; the layout note for `crates/host/src/power.rs`).

- [ ] **Step 1: Update the records** in plain wording, no exclamation marks or em dashes.
- [ ] **Step 2: Run the full gates:** `export PATH="$HOME/.cargo/bin:$PATH" && export ANDROID_HOME="$HOME/Android/Sdk" && export JAVA_HOME=/home/cane/.jdks/temurin-17 && unset DISPLAY WAYLAND_DISPLAY && ./scripts/check.sh && ./scripts/verify-web.sh`. Record the counts.
- [ ] **Step 3: Commit**

```bash
git add docs/security.md docs/setup.md docs/compatibility.md README.md CHANGELOG.md docs/smoke-test.md AGENTS.md
git commit -m "docs: power control in the records"
```

## Execution order for parallel workers

Wave 1 (files disjoint): Task 1 (capable model), Task 3 (capable model), Task 4, Task 5, Task 8 (capable model, debug). Wave 2: Task 2 (after Task 1's review), Task 6 (after Task 4's review, shared web files). Wave 3: Task 7 after everything. Gradle runs only in Task 5; cargo workers serialize on the target lock, which is expected.

Navbar follow-up (owner approved direction A on 2026-12-21, sharper radii): Task 10 (radii, Android + web) first; then Task 11 (Android home, Gradle) and Task 12 (web home) in parallel (disjoint surfaces); then Task 7's docs and full gates extend to cover them and a final whole-branch review runs on flash.

Power control (owner approved the design on 2026-12-21): Task 13 (proto) first; Task 14 (host execution) after it; then Task 15 (host store + desktop toggle) and Task 17 (Android System page) in parallel (disjoint: desktop/host vs android; Gradle only in 17); then Task 16 (wake targets host + Android wake button; Gradle); then Task 18 (records + full gates). Final whole-branch review on flash after everything; nothing pushed or tagged.
