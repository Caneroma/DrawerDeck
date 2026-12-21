# Open Deck: release handover

> **Android app removed (2026-12-21).** Everything below about the Android app, its APK, Gradle, JDK, the
> keystore secrets and the phone checks is stale. The web client served by the PC is the phone and tablet client.
> Current steps are in `docs/releasing.md` and `AGENTS.md`.

Internal handover note for finishing the work in a new chat. It names local paths of the owner's machine, so delete it or keep it out of any public push.

Written 2026-12-20. Branch `feat/product-polish`, last commit when this was written: `dbff132`. Nothing has been pushed, tagged or released.

## 1. What this project is

**Open Deck** is a free, local-first alternative to Stream Deck and touchpad apps.

- **PC app** (Rust, Linux AppImage and Windows exe): `crates/host` (library and CLI: pairing, TLS WebSocket server, usage, system telemetry, macros, input, media, updates, static web server) and `crates/desktop` (the eframe/egui window).
- **Android app** (Kotlin, Jetpack Compose, package `com.rijhan.deck`): `android/`.
- **Browser client** (plain JavaScript, no dependencies): `web/public`, served by the PC over HTTPS on the same port as the phone protocol.
- **Wire protocol**: protobuf over a TLS WebSocket, `protocol/deck/v1/deck.proto`, version 1 (frozen except additive changes: media stream, config stream, macro icons).

The PC app is the single place where everything is configured: macros (key combination, web link, program, script), the page layout, the PC name. Phones, tablets and browsers pull that from the PC they are paired with, live. The phone only keeps personal settings (theme, pointer speed, natural scroll, haptics, keep awake).

Brand: Open Deck. Colours: ink `#0b0c0a`, cream, lime `#dafa9c`; fonts Funnel Sans, Funnel Display, Martian Mono. Both the PC app and the Android app are called "Open Deck". File names, crate names, `deck-host` binary, `deck://` URIs and install paths keep older names on purpose.

## 2. What is done

Everything below is committed locally.

1. Product polish pass: new brand, Linux packaging (AppImage, .deb, tarball), Windows exe and per-user installer, Android UI rebuild, themes, Media page, Settings sheet.
2. Host-owned macros pass: macro editor in the PC window with script macros (sh, bash, python, PowerShell, cmd, AutoHotkey), PC-owned page layout, PC name defaults to the computer's name, phone top bar removed, volume thumbwheel, pull to refresh.
3. Latest sprint (this handover's subject):
   - **Browser client**: PC serves it (`crates/host/src/web.rs`), Origin check, raw ECDSA signatures accepted, `web.enabled` switch (also in PC Settings as "Allow browsers to connect"). Pages: Usage, System, Macros, Media (with volume wheel), Keyboard, Touchpad, Settings, full screen button. Verified only in headless Chromium by `scripts/verify-web.sh`.
   - **Fixes**: duplicate devices replaced on re-pairing (same name) plus a "remove older copies" button; idle media sources dropped (the phantom "Chrome" source); site icons (favicons) for web macros fetched by the PC at save time and shown on phone, web and in the editor; the stuck run notice on the phone fixed (root cause: the Macros latest-run strip had no time limit); equal-height card rows; desktop redesign with a fixed left sidebar, no decorative pills, plain copy, faster scrolling; Connect page with a large QR and pairing links hidden behind Copy buttons.
   - **Release pipeline**: `VERSION`, `scripts/set-version.sh`, `CHANGELOG.md`, `.github/workflows/ci.yml` and `release.yml`, Dependabot config, `docs/releasing.md`, signing scripts; in-app update checks (PC window banner plus Settings "Updates"; Android Settings, About) against the GitHub Releases API with signed checksums; README rewritten with screenshots and a tutorial.

Last full check run that was green: 712 Rust tests, 512 Android tests (before this sprint). During the sprint workers reported: host 577+, desktop 288, Android 592, web 400 tests passing, but a combined final run has **not** been done.

## 3. What remains

### 3.1 Final verification (task "R5", started and deliberately stopped, no results recorded)

Run these in order from the repo root. Fix real failures only, one commit per fix.

```bash
export PATH="$HOME/.cargo/bin:$PATH"
export ANDROID_HOME="$HOME/Android/Sdk" JAVA_HOME=/home/cane/.jdks/temurin-17
unset DISPLAY WAYLAND_DISPLAY          # never open windows on the owner's desktop
```

1. **Investigate the web wheel check first.** `scripts/verify-web.sh` once failed the check "media volume wheel: volume stayed at 60%" (a short drag worked earlier, a longer one was added). Decide whether the web wheel (`web/public/js/pages/media-*.js`, `wheel-*.js`) or the check is at fault: read the drag code, run the check three times, look at pointer events, fix the root cause and add a unit test. If it is only timing, drive a long drag with several `pointermove` steps.
2. `./scripts/check.sh` (Rust fmt and clippy, all Rust tests, Windows target checks if mingw is present, Android unit tests and debug APK, web tests). Wait for Gradle.
3. `./scripts/build-desktop.sh --no-smoke` (AppImage, .deb, tarball, portable binary, Windows exe, installer into `dist/`). `dist/` is currently **stale**: it predates the latest desktop commits. Then `./scripts/verify-linux-matrix.sh`, `./scripts/verify-windows-wine.sh`, `packaging/verify/run-mpris-check.sh` (all Docker).
4. Serve check of the built binary: run `dist/linux/deck-host --dev --bind 127.0.0.1:<random free port> --data-dir <temp dir>`; `curl -k https://127.0.0.1:PORT/` returns the web client index with a `Content-Security-Policy` header, `/version.json` works, an unknown path gives 404. Stop only that process. Never use port 47653 or `~/.local/share/deck`.
5. `scripts/release-dry-run.sh` and the workflow YAML check described in `docs/releasing.md`.
6. Update the verification tables in `docs/compatibility.md` and the Verification section of `README.md` with dated results, sizes and sha256 of every `dist/` artifact and `android/app/build/outputs/apk/debug/app-debug.apk`. State what was not run.

### 3.2 Install on the owner's machine

- Copy `dist/linux/DeckHost-x86_64.AppImage` to `~/Applications/` and `~/Downloads/` (copy to a `.new` file, `chmod +x`, then `mv -f` over the old one; compare sha256 with `dist/linux/DeckHost-x86_64.AppImage.sha256`). The launchers (`~/.local/share/applications/deck-host.desktop`, `~/Desktop/Deck Host.desktop`) already say "Open Deck".
- `adb install -r android/app/build/outputs/apk/debug/app-debug.apk` (phone id `d99158f5`, OnePlus CPH2649, 1440x3168). Adb can flip auto-rotate: afterwards run `adb shell settings put system accelerometer_rotation 1` and `user_rotation 0`.
- The owner must quit and relaunch the running PC app. Do not kill it for them.
- The owner's real macros file `~/.local/share/deck/macros.toml` was emptied earlier (backup `macros.toml.bak-before-cleanup-20261220`). Their macros now live there, made in the new editor (for example a "Youtube" web macro). Never overwrite it.

### 3.3 Look at the phone

Only the owner's own screens, no macros run, no typing, no media or volume controls. Check: bottom nav (Settings last, connection dot), Macros with site icons (needs the new PC build running), Media wheel, Settings About with the update row, landscape rail (scrolls with a fade; Touchpad is below the fold on short screens).

### 3.4 Before anything goes public (needs the owner, ask first)

Do **not** push, tag, create a release or change repository visibility without the owner's explicit go-ahead. Remote: `origin` = `https://github.com/Caneroma/deck.git` (private).

1. Generate the update signing key: `scripts/gen-update-key.sh` prints the public key and the private key. Paste the public key into `crates/host/src/update_key.pem` (replacing the placeholder; until then update downloads fail closed and the app says updates are not set up). Store the private key as the GitHub secret `UPDATE_SIGNING_KEY`. Never commit the private key (`*.pem` is git-ignored except the embedded public key).
2. Optional Android signing secrets: `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`. Without them the release job builds a debug-signed APK named `OpenDeck-android-debug-signed.apk`, which the in-app update check does not recognise (it only looks for `OpenDeck-android.apk`).
3. Decide repository visibility. A private repo cannot serve anonymous release downloads or API reads, so update checks and downloads only work for other people once the repo is public. The app shows "Couldn't check for updates" until then.
4. Decide a licence (the repo has no licence file; the README says so).
5. The workflows in `.github/` have never run on GitHub (only checked locally). Actions are pinned to major tags; let Dependabot pin them before the first public release.
6. Release steps are in `docs/releasing.md`: `scripts/set-version.sh X.Y.Z`, edit `CHANGELOG.md`, commit, tag `vX.Y.Z`, push the tag; the release workflow builds Linux and Windows artifacts and the APK, writes `SHA256SUMS`, signs it (`SHA256SUMS.sig`, ECDSA P-256 SHA-256 DER) and creates the GitHub Release.

## 4. Where things are

| What | Where |
|---|---|
| Project rules, commands, frozen toolchains | `AGENTS.md` (read first) |
| Beginner overview, setup, tutorial | `README.md`, `docs/setup.md` |
| Wire format, browser clients, streams | `docs/protocol.md` |
| Threat model, script macros, browser trust, update trust | `docs/security.md` |
| Release process | `docs/releasing.md`, `CHANGELOG.md`, `VERSION` |
| UI decisions and review history | `docs/ui-review.md` |
| Manual hardware checklist | `docs/smoke-test.md` |
| Verification results | `docs/compatibility.md` |
| Specs and plans | `docs/superpowers/specs/`, `docs/superpowers/plans/` (the latest: `2026-12-20-web-client-fixes-release.md`) |
| Worker briefs, reports, ledger, screenshots (git-ignored, local only) | `.superpowers/sdd/2026-12-20-web-client-fixes-release/` (`RESUME.md`, `progress.md`, `task-*-report.md`, `shots/`) |
| Web client | `web/public/` (code), `web/test/` (tests), `scripts/verify-web.sh`, `scripts/web-screenshot.sh` |
| Update core | `crates/host/src/update.rs`, `crates/host/src/update/`, UI in `crates/desktop/src/update_*.rs` and Android `core/update`, `ui/settings/` |
| Release scripts | `scripts/set-version.sh`, `gen-update-key.sh`, `sign-release.sh`, `verify-release-signature.sh`, `release-dry-run.sh` |

## 5. Commands

```bash
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p deck-host --target x86_64-pc-windows-gnu && cargo check -p deck-desktop --target x86_64-pc-windows-gnu
# Android
cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
# Web (Node 22; the shorter "node --test web/test" does not work)
node --test 'web/test/**/*.test.js'
# Everything
./scripts/check.sh
# Artifacts and verification (Docker)
./scripts/build-desktop.sh --no-smoke
./scripts/verify-linux-matrix.sh
./scripts/verify-windows-wine.sh
./scripts/verify-web.sh
./scripts/release-dry-run.sh
```

Machine: CachyOS (Arch), KDE Wayland, 14 GB RAM, 16 cores, Docker running, Node 22. It cannot run Windows (Wine in Docker only). Three heavy jobs at once is about the limit. Two Gradle builds in one checkout collide: use a `git worktree` for the second (copy `android/local.properties` into it) and cherry-pick the commits back.

## 6. Rules the owner set (keep following them)

- Never mention app stores or store publishing in docs or UI. No em dashes, no exclamation marks, plain wording, no jargon or decorative status pills in UI text.
- Do not touch the owner's running app or data: `~/.local/share/deck`, `~/Applications`, `~/Downloads`, port 47653. Tests use temp dirs and random ports.
- Never open a window on the owner's desktop: run GUI binaries and browsers only in Docker (Xvfb, headless). No `sudo`, no `pkexec`, no real uinput, no real media players in tests.
- Frozen toolchains and dependencies (see `AGENTS.md`). Approved direct dependency exceptions: `mdns-sd`, `embed-resource`, `zbus` (Linux), extra `windows` features, tokio `test-util`, `egui` with `monochrome_emoji_fonts`, `image` 0.25 (png only) in `deck-desktop`.
- Do not push, tag, release, add remotes or change visibility without being asked.
- Do not claim device, real-Windows or real-browser verification that was not done. Say what was run.
- The owner prefers: work in parallel where files do not conflict, keep long gates for the end, short replies, small effort for mechanical tasks.
- Privacy: public README screenshots must not show real media titles, macro names, PC names or the phone status bar.

## 7. Known gaps (do not hide them)

- Nothing tested on real Windows (scripts via PowerShell or AutoHotkey, installer, installer run after the app quits, tray).
- Browser client tested only in headless Chromium: no Safari, no Firefox, no real touch, no Add to Home Screen, no iPhone full screen (not supported there; a hint is shown). The certificate warning flow is not tested on a real browser.
- Not seen on screen: the PC approval card for a browser request, and for a pairing that replaces an earlier device (wording is unit tested).
- A real signed update download, the AppImage replacing itself and restarting, and the Windows installer launch are untested. The embedded update key is a placeholder.
- "Online now" in the device list means "seen in the last two minutes"; the host does not expose live connections.
- The desktop editor previews only PNG site icons and rejects other formats (the phone and browser could show them). Android's decoder does not read ICO files unless they contain a PNG.
- The run output sheet on the phone opens only from the run strip, which now leaves after a few seconds.
- The macro editor saves rewrite `macros.toml` and drop hand-written comments (a `.bak` of the previous file is kept).
- A public site name that resolves to a private address is not blocked by the site icon fetch (DNS rebinding); the owner types those URLs on their own PC.
- Dev only flag `--auto-approve` (requires `--dev`) exists for the browser check; production approval is unchanged.
- The `.deb` Maintainer field still reads "Deck <noreply@localhost>"; AppStream metadata for the AppImage is missing.
- Commit trailers mix "Claude Sonnet 5.5" and "Claude Haiku 5.5".

## 8. Tips for the next chat

- Start with `git status`, `git log --oneline | head -20`, `git worktree list` (there should be no stale worktrees under `../deck-wt`) and `ps` for leftover processes.
- If you use subagents, give each a brief file path and the few task-specific rules; require them to commit with explicit paths (`git add <paths>`, never `git add -A`) and to leave nothing running.
- Review diffs yourself before accepting a worker's report; a worker's "tests pass" is only as good as what it ran.
- After each step tell the owner what is done and what remains.
