# Compatibility

> **Android app removed (2026-12-21).** The Android test, APK and phone-hardware records below are dated
> history for a build that is no longer shipped. The browser client, served by the PC, is the phone and tablet
> client. Its checks are the web Node tests and the headless browser check (`scripts/verify-web.sh`).

Records in this file are dated. Window titles, Start Menu folder names, file names and default PC names quoted
in the older records are the names of the build that was run at the time (for example "Deck Host"). Current
names are Open Deck for the window, the Start Menu and the default PC name. File names, paths and the
Windows install folder and sign-in value keep their earlier names.

Date of the run: 2026-12-19. Build: version 0.1.0 artifacts in `dist/linux` produced by
`scripts/build-linux-portable.sh` (portable binary built in Debian 11, glibc 2.31 ceiling).
Windows: `dist/windows/DeckHost.exe` (stripped, with icon, version info and manifest) and
`dist/windows/DeckHost-Setup.exe` (per-user NSIS installer), both cross-built and packaged by
`scripts/build-desktop.sh`, with `.sha256` sidecars.

These results come from containers on one development machine (CachyOS, KDE Wayland host).
Each app run used `--dev --data-dir <temp> --bind 127.0.0.1:<port>`, Xvfb or a headless
Wayland compositor, and software OpenGL (`LIBGL_ALWAYS_SOFTWARE=1`). A headless Xvfb display
with software GL is not a real desktop: it has no window manager, no compositor, no GPU
driver, and no session services. A PASS below means the binary started, listened, and drew
its window in that environment. It does not mean the app works on that distribution's
desktop.

## Icons, one-scan pairing, grouped remote home and fixes (2026-12-21)

This section is the current record for the plan that added site icons for every web macro, one QR code
for the app and the browser, the iPhone Add to Home Screen hint, the certificate warning explainer, the
touchpad fix, the sharper radius family, the grouped remote home on Android and the web client, and the
browser check's pairing-token fix. The older sections below are kept as history.

### Full gates (`./scripts/check.sh` and `./scripts/verify-web.sh`)

Run once on 2026-12-21 from the repository root with `PATH`, `ANDROID_HOME` and `JAVA_HOME` set for the
pinned toolchains and `DISPLAY` and `WAYLAND_DISPLAY` unset. Both scripts exited 0.

| Step | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (exit 0, no warnings) |
| `cargo test --workspace` | PASS: 957 passed, 0 failed, 0 ignored (33 test result groups) |
| `cargo check -p deck-host --target x86_64-pc-windows-gnu` | PASS (exit 0) |
| `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` | PASS (exit 0) |
| Web client tests (`node --test 'web/test/**/*.test.js'`) | PASS: 435 tests, 435 pass, 0 fail |
| Android JVM tests (`:app:testDebugUnitTest`) | PASS: 59 classes, 592 tests, 0 failures, 0 errors, 0 skipped |
| Android debug APK (`:app:assembleDebug`) | built: 36806364 bytes, SHA-256 `3d75669b884caf414965afa2b43654479e3d9c81dc4d5e0496c9839b8739f2dd` |

The Windows checks are GNU cross-target type-checks, not an MSVC build and not a Windows runtime test.
Gradle reported all 49 tasks `UP-TO-DATE`, including `:app:testDebugUnitTest` and `:app:assembleDebug`,
so the APK is the one built for the grouped-home Android commits; the 592 test results were read from
the JUnit XML reports and were not re-executed in this run. The APK size and SHA-256 are the values
`scripts/check.sh` printed for the existing APK. The Android class count went from 62 to 59 with the
deleted shell test classes, and the total stayed at 592 after the 22 new `HomeModelTest` cases, read
from the JUnit XML of the up-to-date Gradle outputs.

### Browser client (`scripts/verify-web.sh`, headless Chromium in Docker)

One run, exit 0, no failures and no flakes observed. The media volume wheel check passed on this run
(`volume 60% then 100%`).

- Origin rule: 3 checks passed (wrong Origin refused with 403, own Origin accepted with 101, no Origin
  accepted with 101).
- Phase `pair`: 15 checks passed, including pairing with the browser link, usage, system, a macro run,
  the media volume wheel, keyboard input, touchpad pointer events, a drag leaving the pad with capture,
  a touch stream, a finger-sized touch contact (Chrome reported `width: 40, height: 40`), the home's
  grouped cards and Settings row, the group header segment and Back link, the theme switch, the full
  screen button and reload keeping the pairing.
- Phase `layout`: 2 checks passed (turning Media off removes it from the home; Forget clears the pairing
  and returns to the pairing screen).

### Not run, and why

- Real phone hardware: the camera-app scan with and without the app, the `deck://pair` intent on cold
  start and `onNewIntent`, the already-paired notes, the iPhone Add to Home Screen hint, the real
  certificate warning screen, touchpad input with a real finger in Chrome, the grouped home on a device
  and favicons on the phone. These are listed in [smoke-test.md](smoke-test.md), sections 6, 10, 15 and 21.
- No desktop-window screenshot recapture for the new pairing copy and copy buttons; the copy is unit
  tested only.
- Windows runtime, the desktop artifact builds, the Linux distro matrix, Wine and the MPRIS check were
  not re-run for this record; they are unchanged from the sections below.

## Final verification, web client and release pipeline (2026-12-20, Task R5)

This section is the current record for the sprint that added the browser client, the fix wave and the
release pipeline. The sections below it (Task 10a and earlier) are kept as history.

Build under test: the working tree at commit `f068b5a` (the web check driver fix; clean). The one commit
after it (`5487c81`) changes only `scripts/release-dry-run.sh` and `docs/releasing.md`, so the Rust
sources and all artifacts match the tree at `5487c81`. All runs below happened on 2026-12-20.

### Build

`./scripts/build-desktop.sh --no-smoke`, run once, exit 0 in 86 s (Docker caches were warm). The
portable Linux binary was compiled in Debian 11 (GLIBC ceiling GLIBC_2.30, limit 2.31), packaged as the
AppImage, `.deb` and tarball, the Windows exe was cross-built with mingw (GUI subsystem, `.rsrc`
present), and the NSIS installer was built in a Debian 12 container. No window was opened on the host.

Warnings seen in the build (known, not changed here): the AppImage AppStream metadata is missing,
NSIS warning 9100 (no `LegalCopyright` key), and the desktop entry `Categories` hint.

Artifacts (bytes and SHA-256 of each file in `dist/`, plus the debug APK from the full check):

| Artifact | Bytes | SHA-256 |
|---|---|---|
| `dist/linux/deck-host` | 24839288 | `d96fd1744238107e1f7ed658bc94b22f03301c1305269f802deaed8a799fa1bd` |
| `dist/linux/deck-host_0.1.0_amd64.deb` | 7887048 | `91ea4f82e191d3327d4a8535ca3793062fe9a844afe2237521d855e8353cce7d` |
| `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | 10764208 | `ede0deeaa9dfa31fb066e0651b26323a39dc69effe4a2f5f65d146de2c1d6f03` |
| `dist/linux/DeckHost-x86_64.AppImage` | 10844664 | `73fb62193d5e2c28c207048132bfa5ffd2836601444bcdb2f27e000dbb6a0856` |
| `dist/linux/DeckHost-x86_64.AppImage.sha256` | 91 | `8973e3b450cd8ffc9a5d5e3b7ecbe0c6405d6a3b534bb85c4d93a978c6cf8da4` |
| `dist/windows/DeckHost.exe` | 20330496 | `e1ec3625bc5052643177b6cdb035cd2bee0544982560c7dbdf8a78f55c261875` |
| `dist/windows/DeckHost.exe.sha256` | 79 | `1b6319ffc54c54b90a839aac19d88b8b7e8d81f4fded60be1b080e999fef490f` |
| `dist/windows/DeckHost-Setup.exe` | 6912772 | `7932f6ff9da0cfe700fce19b062a010ab4b6bbe88c38331edaaa4f8eb709ddf8` |
| `dist/windows/DeckHost-Setup.exe.sha256` | 85 | `22b9ab5d8f3ff2c583621a3ad35c408988ce8b338bc36b33480ea3bf938124ac` |
| `android/app/build/outputs/apk/debug/app-debug.apk` | 36790355 | `1b6b7344a27d4b56feddfe9087809fa9234453a38820c59a515947579cf073e0` |

The three `.sha256` sidecars were checked from their own directories with `sha256sum -c`: all OK.

### Rust gate, Windows target checks, web and Android (./scripts/check.sh)

`./scripts/check.sh` exited 0 at `f068b5a` on a clean tree. An earlier standalone run of the same Rust
gates at the parent commit gave the same results.

| Step | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (exit 0, no warnings) |
| `cargo test --workspace` | PASS: 929 passed, 0 failed, 0 ignored (deck-host lib 256, deck-desktop lib 288, 25 integration binaries, protocol 16) |
| `cargo check -p deck-host --target x86_64-pc-windows-gnu` | PASS (exit 0) |
| `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` | PASS (exit 0) |
| Web client tests (`node --test 'web/test/**/*.test.js'`) | PASS: 400 tests, 400 pass, 0 fail |
| Android JVM tests (`:app:testDebugUnitTest`) | PASS: 62 classes, 592 tests, 0 failures, 0 errors, 0 skipped |
| Android debug APK (`:app:assembleDebug`) | built |

The Windows checks are GNU cross-target type-checks, not an MSVC build and not a Windows runtime test.
The Gradle tasks were `UP-TO-DATE`: Gradle verified the inputs were unchanged and reused the outputs of
the sprint's last Android build (made seconds before the last Android commit `97a6fb6`; no Android source
changed after it). The 592 test results were read from the JUnit XML reports; the tests were not
re-executed in this run.

### Browser client (`scripts/verify-web.sh`, headless Chromium in Docker)

Five full runs this pass, all green, including the media volume wheel check. Earlier in the sprint the
wheel check failed once with "volume stayed at 60%". Investigation found the wheel code correct
(pointerdown, 16 captured pointer moves, pointerup, volume 60% to 100%) and classified the failure as
the check dispatching its drag before the page was ready or off the wheel element. Commit `f068b5a`
hardens the check driver only: it waits for a real percent readout, settles 150 ms, reads fresh
coordinates from `.wheel`, and sends a well-formed `buttons: 1` drag. Two runs after the fix were green.
No unit test was added for it: the changed code is CDP-driving logic in `scripts/`, which the Node test
suite cannot import. Residual: an environment-level dropped-event flake cannot be proven impossible;
the evidence is the five green runs.

### Serve check of the built binary (throwaway container)

`dist/linux/deck-host` ran with `--dev`, a temp data dir and `--bind 127.0.0.1:47790` under Xvfb inside
a throwaway `ubuntu:24.04` container (the shipped binary is the desktop app, so it never runs on the host
display). `curl -k https://127.0.0.1:47790/` returned the web client index with a
`Content-Security-Policy` header, `/version.json` returned 200 with
`{"name":"Open Deck","version":"0.1.0","protocol":1,"web":true}`, and an unknown path returned 404. The
app log was empty.

### Linux matrix (`scripts/verify-linux-matrix.sh`, all 8 default images and all 4 artifacts)

Result: 31 PASS, 0 FAIL, 3 SKIPPED (the `.deb` on Fedora, openSUSE and Arch, by design). Exit 0.

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 20.04 (`ubuntu:20.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 24.04 (`ubuntu:24.04`) | PASS | PASS | PASS | PASS | PASS (headless weston) |
| Debian 11 (`debian:11`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | PASS (headless weston) |
| openSUSE Leap 15.6 (`opensuse/leap:15.6`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | not run |
| Arch Linux latest (`archlinux:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | not run |

Each PASS: alive 8 s, listening on `127.0.0.1` (ports 47701 to 47773), a window titled "Open Deck" on the
display (or, for the Wayland rows, a toplevel titled "Open Deck"), and a screenshot written to
`.superpowers/matrix/` (untracked). The Wayland rows are headless weston with the pixman renderer, not a
desktop. The image tags were already present locally, so no image was pulled; the image digests are
recorded in `.superpowers/matrix/matrix-summary.txt`. The tarball rows also ran `install.sh` and
`uninstall.sh` as a non-root user, and the uninstall removed the binary and the menu entry.

### Windows under Wine (`scripts/verify-windows-wine.sh`, default image)

Image `archlinux:latest`, Wine 11.23, Xvfb, software GL, a throwaway prefix. Result: exit 0.

| Check | Result |
|---|---|
| `DeckHost.exe --dev --data-dir <tmp> --bind 127.0.0.1:47781` | PASS | Listening on 127.0.0.1:47781, alive at 10 s, window "Open Deck" found, screenshot written. |
| `DeckHost-Setup.exe /S`, then `Uninstall.exe /S` | PASS | Silent install and uninstall; installed files, Start Menu shortcut and uninstall key present, then removed; user data directory kept. |

Wine is not Windows. The Debian 12 Wine 8.0 fallback was not run.

### MPRIS media check (`packaging/verify/run-mpris-check.sh`)

Exit 0. The probe was built in the Debian 11 builder image (glibc 2.31) and ran in a Debian 12 container
with a private session bus and the fake player. The fake player logged `Next`, `PlayPause`, `Seek`,
`SetPosition`, `Set Shuffle` and `Set LoopStatus`. This is the Linux media backend against a fake player
only.

### Release pipeline rehearsal

- `scripts/set-version.sh --check`: `Version check passed: 0.1.0`.
- Workflow YAML: `.github/workflows/ci.yml` and `.github/workflows/release.yml` both parse with
  `yaml.safe_load`. The workflows have still never run on GitHub.
- `scripts/release-dry-run.sh --skip-build` first failed: it asked `gen-update-key.sh` to write its
  throwaway key inside the repository, which that script refuses by design. Commit `5487c81` moved the
  throwaway key to a fresh temporary directory outside the repository (the guard is untouched). The
  rerun was green end to end: 6 assets staged under release names in `dist/release-dry-run/`,
  `SHA256SUMS` written, signed with the throwaway key, all 6 checksums verified. Nothing secret was
  written inside the repository.

### Phone

The debug APK above was installed on the owner's phone (OnePlus CPH2649) with
`adb install -r` and the rotation settings were restored afterwards. The pairing keys survive a
reinstall, so no re-pairing is needed. The new PC build still has to be relaunched by the owner.

### Not run, and why

- Windows: no real Windows run of the exe, the installer, scripts via PowerShell or AutoHotkey, UAC or
  SmartScreen prompts, media sessions or `SendInput`.
- The browser client was checked in headless Chromium only: no Safari, no Firefox, no real touch, no
  Add to Home Screen, no iPhone full screen (a hint is shown there), and the certificate warning flow was
  not seen in a real browser.
- A real signed update download, the AppImage replacing itself and restarting, and the Windows installer
  launching after the app quits.
- The desktop approval card for a browser request and the card for a pairing that replaces an earlier
  device (wording is unit tested only).
- Real desktop sessions (window manager, tray, notifications, desktop-entry integration), `.deb`
  install/upgrade/removal on a real system, and the AppImage mounted through FUSE (all AppImage runs
  used `APPIMAGE_EXTRACT_AND_RUN=1`).
- The Debian 12 Wine 8.0 fallback image.
- A second Android test execution (Gradle reused its up-to-date results as described above).

### Known issues found in this pass (not fixed)

- The `.deb` control file still names the maintainer `Deck <noreply@localhost>`; AppStream metadata for
  the AppImage is missing; NSIS has no `LegalCopyright` key; the desktop entry `Categories` hint stands.
- The update trust anchor `crates/host/src/update_key.pem` is still the placeholder; the owner must run
  `scripts/gen-update-key.sh`, paste the public key and set the `UPDATE_SIGNING_KEY` secret before any
  release. Until then update downloads fail closed.
- The web wheel check driver was hardened (`f068b5a`) but a rare environment-level flake cannot be ruled
  out (see the browser client section).

## Host macros build and verification (2026-12-20, Task 10a)

This section is the current record for the Open Deck desktop host with the PC-owned macros, Pages, PC name and
the Open Deck names. The older sections below it are kept as history.

Build under test: the working tree at commit `96b5f06` (clean). The commits after it (`81a496e` to `4e19ad1`)
change only `android/` and `docs/`, so the Rust sources and the artifacts match the tree at `4e19ad1`.
The Android build was not run for this record (another task was using Gradle).

### Build

`./scripts/build-desktop.sh --no-smoke`, run once, exit 0. Docker and mingw were present. The builder image was
rebuilt from `packaging/linux/Dockerfile.build` (its Docker cache was current, so the image build took 0 s). The
portable binary was compiled in Debian 11 (GLIBC ceiling GLIBC_2.30, limit 2.31). The `desktop-file-validate`
checks passed, the `.deb` payload check passed, the AppImage extract check passed, the Windows exe is a GUI
subsystem binary, and the NSIS installer was built in a Debian 12 container. No build script needed a fix. The
launch smoke test was skipped by the `--no-smoke` flag, so no window was opened on the host.

Warnings seen in the build (not errors, not changed in this pass):

- AppImage: AppStream upstream metadata (`deck-host.appdata.xml`) is missing.
- NSIS: version information for the installer has no `LegalCopyright` key (warning 9100).
- The desktop entry validates with one hint: `Categories=Utility;Network;` lists more than one main category.

Artifacts (bytes and SHA-256 of each file in `dist/`, checked with `sha256sum`):

| Artifact | Bytes | SHA-256 |
|---|---|---|
| `dist/linux/deck-host` | 23849336 | `0c3847fd90213ad9fe79a5bc3df3307f5023d8f60450876d434ebfc8aea8fb64` |
| `dist/linux/deck-host_0.1.0_amd64.deb` | 7496936 | `647adb1aae409174f3dafb83bc33086129ddff0bd3ae87ab045febccc1f7eb9c` |
| `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | 10249413 | `067c2af0f276dc1dcf76216a2f13565b4ff8d3045d4e429fe50adcf892bdb137` |
| `dist/linux/DeckHost-x86_64.AppImage` | 10373624 | `cc72b196d17b11f5c3b8677debf47050d4b808bafa94c944cd3d6d7a6fba74ba` |
| `dist/linux/DeckHost-x86_64.AppImage.sha256` | 91 | `517af1b720e2ae5105977b15d5fdc1c23f6d1349f7b148fb2d679f0b3502c579` |
| `dist/windows/DeckHost.exe` | 19124224 | `69111fc2d80cda8b62ac8b115b02191599892c515b7d53e37e1b1cd22e7a9825` |
| `dist/windows/DeckHost.exe.sha256` | 79 | `07224e441484f63fde18b035ea106bbba57de79604aa3e7ce8c0e1660d663e32` |
| `dist/windows/DeckHost-Setup.exe` | 6543264 | `3652ed6c10131da4be20ee3976847789c237f8d1412a50944dd8f8000690e9a4` |
| `dist/windows/DeckHost-Setup.exe.sha256` | 85 | `10336e7ac37e31be9b20bd2b87119647b69e3851d3d26668effbed96d3b8cb23` |

The three `.sha256` sidecars were checked from their own directories with `sha256sum -c`: all OK.

### Rust gate and Windows target checks

| Step | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS (exit 0) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS (exit 0) |
| `cargo test --workspace` | PASS: 712 passed, 0 failed, 22 test binaries |
| `cargo check -p deck-host --target x86_64-pc-windows-gnu` | PASS (exit 0) |
| `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` | PASS (exit 0) |

### Checks of the artifacts (no real desktop)

| Check | Result | Reason |
|---|---|---|
| AppImage extract (`APPIMAGE_EXTRACT_AND_RUN=1 ... --appimage-extract`) | PASS | Contains `AppRun`, `deck-host.desktop`, `deck-host.png`, `.DirIcon` and `usr/bin/deck-host`. `deck-host.png` and `.DirIcon` are byte-identical (256x256 RGBA), and their SHA-256 equals `packaging/brand/open-deck-256.png`. |
| AppImage desktop entry | PASS | `Name=Open Deck`, `Icon=deck-host`. `desktop-file-validate` exit 0, with the `Categories` hint above. |
| `.deb` contents (`dpkg-deb --info` and `--contents`, Debian 12 container) | PASS | The binary, `deck-host.desktop`, the udev rule, the modules-load file, and the icons for 16, 32, 48, 64, 128, 256 and 512 px. Depends: `libc6 (>= 2.31)`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libgl1 | libegl1`, `libwayland-client0 | libx11-6`, `libx11-xcb1`, `libxcursor1`, `libxi6`. |
| Tarball contents | PASS | `usr/bin/deck-host`, desktop entry, icon set, udev rule, modules-load file, `install.sh` and `uninstall.sh`. |
| Windows exe | PASS | PE32+ for x86-64, GUI subsystem. `Open Deck` appears in the UTF-16 version strings. |
| Windows installer | PASS | PE32 NSIS self-extracting archive. `Open Deck` appears in the UTF-16 version strings. |

### Linux matrix (`scripts/verify-linux-matrix.sh`, all 8 default images and all 4 artifacts)

Result: 31 PASS, 0 FAIL, 3 SKIPPED (the `.deb` on Fedora, openSUSE and Arch, by design). Exit 0.

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 20.04 (`ubuntu:20.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 24.04 (`ubuntu:24.04`) | PASS | PASS | PASS | PASS | PASS (headless weston) |
| Debian 11 (`debian:11`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | PASS (headless weston) |
| openSUSE Leap 15.6 (`opensuse/leap:15.6`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | not run |
| Arch Linux latest (`archlinux:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | not run |

Each PASS: alive 8 s, listening on `127.0.0.1`, a window titled "Open Deck" found on the display (or, for the
Wayland rows, a toplevel titled "Open Deck"), and a screenshot written to `.superpowers/matrix/` (untracked). The
Wayland rows are headless weston with the pixman renderer, not a desktop. The image tags were already present
locally, so no image was pulled. The local image IDs match the digests recorded in the older sections for the
same tags. This run covers every row that the older sections had marked as not valid for the current artifacts.

### Windows under Wine (`scripts/verify-windows-wine.sh`, default image)

Image `archlinux:latest`, Wine 11.23, Xvfb, software GL, a throwaway prefix. Result: exit 0.

| Check | Result | Reason |
|---|---|---|
| `DeckHost.exe --dev --data-dir <tmp> --bind 127.0.0.1:47781` | PASS | Listening on 127.0.0.1:47781 and alive at 10 s. Window "Open Deck" found. Screenshot `.superpowers/matrix/windows-wine-archlinux-latest.png` (untracked). |
| `DeckHost-Setup.exe /S`, then `Uninstall.exe /S` | PASS | Silent install and uninstall. The uninstall key was present, and there was no Run value. The uninstall removed the files, the shortcut and the key, and kept the data directory. |

Wine is not Windows. The Debian 12 Wine 8.0 fallback was not run in this pass.

### MPRIS media check (`packaging/verify/run-mpris-check.sh`)

Exit 0. The probe was built in the Debian 11 builder image (glibc 2.31) and ran in a Debian 12 container with a
private session bus and the fake player. The probe read the snapshot, then sent Next, PlayPause, SeekTo, SetShuffle
and SetRepeat (track). The fake player logged each call (`Next`, `PlayPause`, `Seek`, `SetPosition`, `Set Shuffle`,
`Set LoopStatus`). This is the Linux media backend against a fake player only.

### Screenshots of the AppImage (Xvfb, Ubuntu 24.04 container)

Run inside `ubuntu:24.04` on Xvfb with software GL. The AppImage was run with `APPIMAGE_EXTRACT_AND_RUN=1 --dev`, a
temporary data directory, and the demo macros file `.superpowers/shot/macros/macros-demo.toml` for the Macros shots.
Each screen was set to its size and captured. Files are in `.superpowers/sdd/2026-12-20-open-deck-host-macros/shots/`
(untracked).

| File | What it shows |
|---|---|
| `final-connect-1280x800.png` | Connect in the two-column layout. The sidebar has the Open Deck mark, the PC name (the container hostname, `5826ea642366`), the Running badge, the four section tabs, the Checks card (Needs attention, loopback bind and development mode notes), and the paired devices card. The right column has the pairing QR code, the numbered steps and the `deck://pair` link. Quit button bottom right. No page-name row. |
| `final-macros-1280x800.png` | Macros in the wide layout. The top row holds the PC name, the four section tabs and the Running badge. The left column has the Buttons list with Add macro and Reload from file, grouped Calls, Media and Links. The right column shows the empty "Edit a button" panel. |
| `final-macros-480x800.png` | Macros at phone width. The section tabs sit in one row, and the button list stacks in one column. The first row (Mute mic) is highlighted, probably by the pointer. No clipping seen. |
| `final-pages-1280x800.png` | Pages: six rows (Usage, System, Macros, Media, Keyboard, Touchpad) with toggles and up and down controls. Save and Revert are disabled. |
| `final-settings-1280x800.png` | Settings: PC name field with Save (disabled), keep running on close (on), start at sign-in (off), theme Deck. |
| `final-settings-480x800.png` | The same settings at phone width. The PC name field, toggles and the Quit button stack in one column. |

Concerns seen in the screenshots: the lower parts of the Connect paired devices card and the Macros list continue
below the visible area in the wide layout. They scroll, and no content is clipped mid-row in the saved shots.
The Connect shot shows the loopback-only and simulated-input notes, which are expected in `--dev` mode.

### Android build and tests (2026-12-20, Task 10b, `./scripts/check.sh`)

`./scripts/check.sh` exited 0 on the combined code: Rust format and clippy, Rust workspace tests, the Windows target
checks for `deck-host` and `deck-desktop`, the Android JVM tests (512 tests, 0 failures, 0 errors) and the debug APK build.

| Artifact | Size | sha256 |
|---|---|---|
| `android/app/build/outputs/apk/debug/app-debug.apk` | 36,872,299 bytes | `fb345a3276b7ffd71050457b2ea4902200f1a5a1c402a8c8e83a4a1b537d4d0d` |

The Android screens were seen on one phone only for the Task 7c build (Usage, Macros, Media, System, Keyboard). The volume
wheel, the Settings sheet, pull to refresh and the pairing screens have not been seen on a device.

### Not run, and why

- Windows: no real Windows run, no UAC or SmartScreen prompt, no Start Menu icon check, no Windows media or `SendInput` check.
- Real desktop sessions: no window manager, tray, notifications or desktop-entry integration.
- The AppImage mounted through FUSE (all AppImage runs used `APPIMAGE_EXTRACT_AND_RUN=1`).
- `.deb` install, upgrade and removal on a real system.
- The Debian 12 Wine 8.0 fallback (not part of the default Wine check).
- Real phone pairing, mDNS, LAN reachability and firewall behaviour, and the Android app (Gradle was in use by another task).
- A launch smoke test of the artifacts on the host (`--no-smoke`, by the brief). The containers did the launch checks.
- Screenshots at 880x560 and of the Connect page at phone width (not in the brief's list).

### Known issues found in this pass (not fixed)

- The `.deb` control file still names the maintainer `Deck <noreply@localhost>`. Packaging metadata, not changed here.
- The AppImage AppStream metadata and the desktop `Categories` hint (see Build).

## Earlier final build and verification (2026-12-20, polish pass)

This section is the record for the polish-pass build. The sections after it (Task 16 and the
earlier Task 7 and Task 8 runs) describe earlier builds and are kept as history.

Build under test: the working tree at commit `d6cd7cb` (CLI wording). Commit `5ad33ef` changed only
the verification harness, not the artifacts.

### Build

`./scripts/build-desktop.sh --no-smoke`, run once, with Docker and mingw present. Result: PASS. The
portable Linux binary was compiled in Debian 11 (GLIBC ceiling GLIBC_2.30, limit 2.31), and the AppImage,
`.deb`, tarball, Windows exe and NSIS installer were all built. No build script needed a fix. The
`--no-smoke` flag was passed, so no window was opened on the host desktop.

Artifacts (bytes; SHA-256 values are in the run report, not in this file):

| Artifact | Bytes |
|---|---|
| `dist/linux/deck-host` | 22560632 |
| `dist/linux/deck-host_0.1.0_amd64.deb` | 6918284 |
| `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | 9560390 |
| `dist/linux/DeckHost-x86_64.AppImage` | 9730552 |
| `dist/linux/DeckHost-x86_64.AppImage.sha256` | 91 |
| `dist/windows/DeckHost.exe` | 17770496 |
| `dist/windows/DeckHost.exe.sha256` | 79 |
| `dist/windows/DeckHost-Setup.exe` | 5958643 |
| `dist/windows/DeckHost-Setup.exe.sha256` | 85 |

Build checks that ran inside the build: GLIBC ceiling, desktop-file-validate on the desktop entry, `dpkg-deb`
payload check, AppImage extract and content check, the Windows PE is a GUI-subsystem binary with a `.rsrc`
section, and `sha256sum -c` on each sidecar. The AppImage build printed one warning that is not an error:
AppStream upstream metadata (`deck-host.appdata.xml`) is missing. The desktop entry validates with one hint:
`Categories=Utility;Network;` lists more than one main category.

### Checks of the artifacts (no real desktop)

| Check | Result | Reason |
|---|---|---|
| AppImage `--appimage-extract` | PASS | Extracted; `deck-host.png` and `.DirIcon` are byte-identical, 256x256 RGBA, the Open Deck mark (checked by eye against `packaging/brand/open-deck-256.png`). |
| AppImage `desktop-file-validate` | PASS | Exit 0; one hint about `Categories` (see above). |
| AppImage, exe, installer `sha256sum -c` | PASS | All three sidecars report OK. |
| `.deb` contents (Debian 12 container, `dpkg-deb --contents`) | PASS | Icons for 16, 32, 48, 64, 128, 256 and 512 px `deck-host.png` present, plus the desktop entry, udev rule and modules-load file. |

### Linux matrix (`scripts/verify-linux-matrix.sh`, one run per distro)

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | PASS (headless weston) |

The first Ubuntu 22.04 run was FAIL on all four rows: the harness looked for a window titled "Deck Host",
and the app titled its window "Open Deck Host" at that time. The harness was fixed in commit `5ad33ef`, and the
Ubuntu 22.04 run was repeated and passed. The Debian 12 and Fedora runs used the fixed harness.

Each PASS has the same checks as before: alive 8 s, listening on `127.0.0.1`, a window titled
"Open Deck Host" found by `xwininfo`, and a screenshot written to `.superpowers/matrix/<distro>-<artifact>.png`
(untracked). The Wayland rows are headless weston, not a desktop, and they do not change the exit status.

Image digests (from the run):

- `ubuntu:22.04` ubuntu@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f
- `debian:12` debian@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6
- `fedora:latest` fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c

### Windows under Wine (`scripts/verify-windows-wine.sh`, default image)

Image `archlinux:latest` (archlinux@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c),
Wine 11.23, Xvfb, software GL, throwaway prefix.

| Check | Result | Reason |
|---|---|---|
| `DeckHost.exe --dev --data-dir <tmp> --bind 127.0.0.1:47781` | PASS | Listening and alive at 10 s; window "Open Deck Host" found (informational); screenshot `.superpowers/matrix/windows-wine-archlinux-latest.png` (untracked). |
| `DeckHost-Setup.exe /S`, then `Uninstall.exe /S` | PASS | Installed files and the Start Menu shortcut at `Open Deck Host\Open Deck Host.lnk` were present; uninstall removed files, shortcut and uninstall key; no Run value by default; the data directory was kept. |

The harness checks were updated to the Open Deck Host names (window title and Start Menu folder) in
`5ad33ef`. The install directory `Programs\Deck Host` and the Run value `Deck Host` keep their names on purpose.
The Debian 12 Wine fallback (Wine 8.0) was not run in this pass. Its earlier FAIL (missing
`bcryptprimitives.dll`) stands as recorded in the earlier section.

### Test counts and artifact sizes

`./scripts/check.sh` (exit 0), with `ANDROID_HOME=$HOME/Android/Sdk` and `JAVA_HOME=/home/cane/.jdks/temurin-17`:

- Rust fmt and clippy: passed. Rust workspace tests: 533 passed, 0 failed (summed over the test binaries of `cargo test --workspace`).
- Windows target checks (deck-host and deck-desktop): passed.
- Android JVM tests (`:app:testDebugUnitTest`): passed.
- Android debug APK: `android/app/build/outputs/apk/debug/app-debug.apk`, 36465875 bytes.

Forced Android run (`cleanTestDebugUnitTest :app:testDebugUnitTest :app:assembleDebug`, the test task
executed): 360 tests, 0 failures, 0 errors, 0 skipped, from the JUnit XML under
`android/app/build/test-results/testDebugUnitTest`. The debug APK task was up to date with the sources, so
its size is the one `check.sh` reported.

### Not tested in this pass

- Real Windows of any version: no Windows runtime, no UAC or SmartScreen prompt, no Defender, no
  per-monitor DPI, no real Start Menu or Explorer icon rendering. The Wine results do not count as Windows results.
- The Windows media backend and the Linux media backend against real players, browsers or volume tools.
- Any real desktop session (KDE, GNOME, XFCE and others): no window manager, panel, tray, notifications or desktop-entry integration.
- The AppImage mounted through FUSE. All AppImage runs used `APPIMAGE_EXTRACT_AND_RUN=1`.
- A real Wayland compositor; only headless weston. The Wayland row was not run on Ubuntu 22.04 or Debian 12.
- The `.deb` install, upgrade and removal on a real system; the `.deb` on Fedora was SKIPPED by design.
- The Debian 12 Wine fallback, and the other distros in the matrix (Ubuntu 20.04 and 24.04, Debian 11,
  openSUSE Leap 15.6, Arch Linux as a Linux matrix image). They were not re-run for the final build, so their
  rows in the earlier sections are not valid for these artifacts.
- The NSIS installer and the exe with the autostart checkbox, and `--minimized`.
- The phone pairing, mDNS discovery, LAN reachability, the firewall and the TLS pin.
- uinput input injection, the udev rule's effect, and the touchpad drag-lock path.
- Real hardware of any kind: every run was a container on a software-rendered virtual display.

### Known issues found in this pass (not fixed)

- The default host name in `crates/host/src/identity.rs` was `"Deck Host"`, with the same name as the discovery
  fallback and the desktop's stopped-state label. Resolved later, in the 2026-12-20 macros work: the default is the computer's name, with `Open Deck` as the fallback, and stored names
  `Deck Host` and `Open Deck Host` migrate on load. The dev screenshot above predates that change.
- The AppStream metadata warning and the desktop-file `Categories` hint (see Build).

## Current artifacts: recheck (Task 16)

Date of the run: 2026-12-19. The Linux artifacts were rebuilt with `./scripts/build-desktop.sh --no-smoke`
after the polish pass (the final code, including the em dash sweep in the host and desktop text). Then the
matrix was run for three images only:

```sh
scripts/verify-linux-matrix.sh --distro ubuntu:22.04 --distro debian:12 --distro fedora:latest
```

Result: 12 PASS, 0 FAIL, 1 SKIPPED (required rows; the Wayland row is best effort and not counted).

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | PASS (headless weston) |

The image digests were the same as in the Task 7 run below (the tags resolved to the same images):
`ubuntu@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f`,
`debian@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6`,
`fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c`.

Each PASS row has the same checks as the full matrix: the process stayed alive for 8 s, it listened on
`127.0.0.1` and accepted a connection, a window titled "Deck Host" existed, and a screenshot was written.
The AppImage rows show that AppRun passed its library check. The `.deb` rows show that apt resolved the
Depends line and that the udev rule and modules-load file were present. The tarball rows show that
`install.sh` and `uninstall.sh` ran as a non-root user. The Wayland row is headless weston, not a desktop.

What this recheck does not cover: the other five images in the matrix, the Wine checks, and any real
desktop session. Rows for those images in the Task 7 section below come from an earlier build, before
the Task 8 to Task 15b changes, and they are not valid for the current artifacts.

## Method

- `scripts/verify-linux-matrix.sh` runs one container per distro, without `--privileged`.
  `dist/linux` is mounted read-only. Each container installs the desktop runtime libraries
  (the same set a desktop normally has), then Xvfb and the test tools.
- Per artifact:
  - portable: `deck-host` started as an unprivileged user.
  - appimage: `DeckHost-x86_64.AppImage` with `APPIMAGE_EXTRACT_AND_RUN=1`, so the AppRun
    library check runs as it does at launch.
  - deb (Debian-family only): `apt-get install` of the `.deb` first, so apt resolves its
    Depends line from the distro repositories; then the installed `/usr/bin/deck-host`, and
    the udev rule and modules-load file are checked for presence.
  - tarball: extracted, `install.sh --prefix <tmp>` run as a non-root user, the installed
    binary started, then `uninstall.sh --prefix <tmp>`, and removal confirmed.
- PASS for a launch means: the process is still alive after 8 s; `127.0.0.1:<port>` is in
  LISTEN state and accepts a TCP connection; a window titled "Deck Host" exists on the
  display; and a non-empty screenshot was written.
- Wayland (best effort, reported as `portable-wayland`): headless `weston` with the pixman
  renderer, `WAYLAND_DISPLAY` set and `DISPLAY` unset. PASS means the app stayed alive,
  listened, and sent `xdg_toplevel.set_title("Deck Host")` (checked with `WAYLAND_DEBUG`).
  No screenshot was taken on Wayland.
- Before any desktop library was installed, the AppImage was started once to check that
  AppRun reports the missing libraries. On all eight images AppRun exited 1 and printed the
  missing-library message. This is recorded in the logs, not as a row.
- Wine (`scripts/verify-windows-wine.sh`, default `archlinux:latest`, current Wine from the Arch
  repositories): two checks in one throwaway prefix on Xvfb. (1) `DeckHost.exe --dev` runs and
  listens. (2) `DeckHost-Setup.exe /S` installs, the uninstaller `/S` removes it. Wine is not
  Windows; this does not verify Windows behaviour.

## Results: Linux artifacts (earlier builds)

These are the results from the Task 7 run (2026-12-19), on the build of that time. The Task 8 run
rebuilt the artifacts with the release profile and ran `ubuntu:20.04` and `archlinux:latest` again (7 PASS,
0 FAIL, 1 SKIPPED for the deb on Arch). The Task 16 section above is the current record for
`ubuntu:22.04`, `debian:12` and `fedora:latest`. The other rows below are not valid for the current
artifacts.

Summary of the Task 7 run: 31 PASS, 0 FAIL, 3 SKIPPED (required rows). Full output:
`.superpowers/matrix/matrix-summary.txt` (untracked). The matrix file is overwritten by each run.

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 20.04 (`ubuntu:20.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 24.04 (`ubuntu:24.04`) | PASS | PASS | PASS | PASS | PASS (headless weston) |
| Debian 11 (`debian:11`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED | PASS | PASS (headless weston) |
| openSUSE Leap 15.6 (`opensuse/leap:15.6`) | PASS | PASS | SKIPPED | PASS | not run |
| Arch Linux latest (`archlinux:latest`) | PASS | PASS | SKIPPED | PASS | not run |

Reasons, one line per row (the reason text is what the harness printed):

- Every PASS: alive 8 s, listening on 127.0.0.1, window "Deck Host", screenshot written
  (`.superpowers/matrix/<distro>-<artifact>.png`, untracked). The deb row adds "apt-get
  resolved Depends; udev rule and modules-load file present". The appimage row adds "AppRun
  library check passed". The tarball row adds "install.sh and uninstall.sh ran as a
  non-root user; uninstall removed the binary and menu entry".
- SKIPPED deb on Fedora, openSUSE and Arch: the `.deb` is for Debian-family images only.
- portable-wayland PASS on Ubuntu 24.04 and Fedora latest: headless weston, not a desktop.
  Ubuntu 20.04, 22.04, Debian 11 and 12, Leap 15.6 and Arch were not run for Wayland (the
  harness runs it only on the two images named in the brief).

Image digests used (from `docker image inspect` on the run date):

- `ubuntu:20.04` ubuntu@sha256:8feb4d8ca5354def3d8fce243717141ce31e2c428701f6682bd2fafe15388214
- `ubuntu:22.04` ubuntu@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f
- `ubuntu:24.04` ubuntu@sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18
- `debian:11` debian@sha256:6f519a81440354a85eb592c5f32109ab80605f6b892455983a6f618bf87fabe9
- `debian:12` debian@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6
- `fedora:latest` fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c
- `opensuse/leap:15.6` opensuse/leap@sha256:79be7751205ea84559990fb76b1bec71e38d6fad41c70a4f6c921b803b58f421
- `archlinux:latest` archlinux@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c

## Results: Windows exe and installer under Wine

Date of the run: 2026-12-19, `scripts/verify-windows-wine.sh` with the default image. These checks ran on the Task 8
build. They were not run again on the final polish build.
Image: `archlinux:latest` (archlinux@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c),
Wine 11.23 from the Arch `wine` package, Xvfb inside the container, a throwaway `WINEPREFIX`,
`WINEDLLOVERRIDES=mscoree,mshtml=` (no Mono or Gecko download). Software GL.

| Check | Result | Reason |
|---|---|---|
| `DeckHost.exe --dev --data-dir <tmp> --bind 127.0.0.1:47781` | PASS | Listening on 127.0.0.1:47781, alive at 10 s, window titled "Deck Host" found, screenshot written (`.superpowers/matrix/windows-wine-archlinux-latest.png`, untracked; it shows the dev pairing screen from a throwaway data dir). |
| `DeckHost-Setup.exe /S`, then `Uninstall.exe /S` | PASS | Silent install exit 0. Installed `Programs\Deck Host\DeckHost.exe`, `Uninstall.exe` and the Start Menu shortcut present. HKCU uninstall key present, no HKCU Run value (the autostart box is unchecked by default). Uninstall exit 0, removed the exe, uninstaller, shortcut and both registry entries; the marker file in `%LOCALAPPDATA%\deck` was kept. |

What this does not show: that the exe or installer behaves on Windows. Wine is not Windows.
The installer's Run value with `--minimized` was not exercised (the autostart checkbox was not
selected), and `--minimized` is not implemented in the app yet (a later task adds it).

Debian 12 fallback (`--image debian:12`, Wine 8.0): FAIL in the Task 7 run. The process exited
with status 53 before listening: `Library bcryptprimitives.dll (needed by Deck Host.exe) not
found`. Wine 8.0 does not provide this Windows 10+ DLL. Not re-run after the Task 8 changes.
Debian trixie (Wine 10.0, Task 7): `wineboot --init` aborted with status 134
(`free(): invalid pointer`), so the exe never ran. Not re-run.

## Findings from this run

- Product defect, fixed in packaging: AppRun and the `.deb` Depends line named `libX11.so.6`
  as the display requirement, but on the X11 path winit and xkbcommon load `libX11-xcb.so.1`,
  `libXcursor.so.1`, `libXi.so.6` and `libxkbcommon-x11.so.0` at runtime. On a bare X11 install
  the app panicked (`Library libxkbcommon-x11.so could not be loaded`) instead of printing the
  missing-library message. Fixed in `packaging/linux/AppRun` and `packaging/linux/build-deb.sh`
  (added `libxkbcommon-x11-0`, `libx11-xcb1`, `libxcursor1`, `libxi6` to Depends and the per-family
  package hints), and the artifacts were rebuilt before the final matrix run.
- Rust GUI finding, not changed here: when a library is missing, the binary panics from inside
  the xkbcommon-dl and winit dependencies (`expect` on the library load) instead of showing an
  error. AppRun is the only guard on the AppImage. The `.deb` and the tarball's installed binary
  start the same binary directly, so on a bare X11 install they show the panic text.
- The Wine exe imports standard Windows DLLs. `bcryptprimitives.dll` is the one that blocked the
  Debian 12 run. Windows 10 and later provide it.

## Not tested

- Real hardware of any kind. Every run was a container on a software-rendered virtual display.
- Real Windows (no Windows version was run). Wine results above do not count as Windows results.
- Windows installer behaviour on a real Windows account: UAC and SmartScreen prompts, Start Menu and Explorer icon rendering, the autostart Run value with `--minimized`, per-monitor DPI scaling, and Windows Defender. The Wine round trip covers only the files, shortcut and registry keys listed above.
- KDE Plasma, GNOME, XFCE, Cinnamon, or any other desktop session. No window manager, panel,
  tray, notifications, or desktop-entry integration was exercised.
- A real Wayland compositor (only headless weston with the pixman renderer). XWayland
  behaviour under a real session was not tested.
- Real GPU drivers and hardware OpenGL. Software llvmpipe only.
- The AppImage mounted through FUSE on a real desktop. All AppImage runs used
  `APPIMAGE_EXTRACT_AND_RUN=1`.
- The AppRun dialog path (zenity or kdialog) when a library is missing with a display set.
- Non-`--dev` operation: simulated usage, sensors and input were not replaced by real ones.
- The pairing flow with a phone, mDNS, LAN reachability, the firewall, and the TLS pin.
- Input injection through uinput: the udev rule and modules-load file were checked for presence,
  but not for effect. In containers the `udevadm` steps in postinst are no-ops.
- Installing and removing the `.deb` (purge, upgrade, downgrade).
- Distributions beyond the eight images above, including Fedora releases other than latest, RHEL,
  Rocky, Alma, Linux Mint, Pop!_OS, openSUSE Tumbleweed, Alpine (musl), and aarch64.
- Ubuntu 26.04 and Debian 13 for the Linux artifacts. Debian 13 was only used for the Wine check.

## Harness fixes made while running the matrix

These changed the verification scripts only, not the product:

- Debian 11 is past regular security support. Its mirror's security index listed package
  versions that the pool no longer served (HTTP 404). The harness points the bullseye security
  suite at archive.debian.org and disables `Check-Valid-Until` for that image only.
- The Leap 15.6 base image has no `tar`. `tar` and `gzip` are now in the display package list
  for every family, since a desktop has them.
- Package installs retry once after a fresh index, to tolerate transient mirror errors.
- Debian 12's `wine64` ships under `/usr/lib/wine` with no PATH entry. The Wine runner uses that path.
- The AppImage pre-install probe runs with its own TMPDIR. Earlier, a root probe left an
  extraction directory that the test user could not write.

## Power controls and Wake-on-LAN (2026-12-21, Task 18)

The power work adds the `SYSTEM_POWER` grant, the Windows power backend, the Linux logind backend,
wake targets in the system snapshot and the phone-side Wake-on-LAN packet.

- Covered by unit and integration tests for the power and wake paths, using fakes and a refusing `--dev`
  backend. This docs pass did not run them. The Windows GNU target type-check covers the Windows power
  and wake code.
- Not run on hardware: the Windows power path (shutdown, suspend and restart) was type-checked only.
  No real Wake-on-LAN packet was sent or received. The phone's power confirm sheet was not run on a real
  phone. The Linux logind path has not been run on a real machine or in a desktop session.

## How to reproduce

```sh
./scripts/build-linux-portable.sh --no-smoke          # builds dist/linux (needs Docker)
scripts/verify-linux-matrix.sh                         # all distros and artifacts
scripts/verify-linux-matrix.sh --distro ubuntu:24.04 --artifact tarball
scripts/verify-windows-wine.sh                         # Arch Wine: exe smoke and installer /S round trip
scripts/verify-windows-wine.sh --image debian:12       # Debian 12 fallback (Wine 8.0, known FAIL)
```

Logs and screenshots are written to `.superpowers/matrix/` (untracked). The screenshots show the
development pairing screen from throwaway data directories.
