# Deck Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. Tasks run strictly in order, one implementer at a time. Never dispatch two implementers in parallel (shared Gradle and Cargo state).

**Goal:** Turn the working Deck prototype into a product: distinctive adaptive UI, one-click installs on most Linux distros and Windows, and the features a deck needs.

**Spec:** `docs/superpowers/specs/2026-12-19-deck-polish-design.md` (builds on `2026-12-19-deck-prototype.md`).

**Branch:** `feat/product-polish`. Commit locally per task. Never push, never add remotes.

## Global Constraints

- Read `AGENTS.md` first. Frozen toolchains (Rust 1.100.1 edition 2024, JDK 17 at `/home/cane/.jdks/temurin-17`, Android SDK 36, Gradle 9.3.1, AGP 8.12.0, Kotlin 2.1.20, Compose BOM 2025.06.01). Never run `sdkmanager`, never edit Gradle version files or `gradle/wrapper`, never touch global caches.
- Dependencies are frozen. The only additions allowed in this whole plan: `mdns-sd` (host crate, Task 15) and `embed-resource` (desktop build-dependency, Task 8). Do not edit `Cargo.lock` by hand and do not add any other crate or Gradle dependency. If you believe you need one, stop with status BLOCKED.
- Rust commands: first `export PATH="$HOME/.cargo/bin:$PATH"`. Gate for every Rust task: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`. When Windows-specific or shared code changed also run `cargo check -p deck-host --target x86_64-pc-windows-gnu && cargo check -p deck-desktop --target x86_64-pc-windows-gnu`.
- Android gate for every Android task: `export ANDROID_HOME="$HOME/Android/Sdk" JAVA_HOME=/home/cane/.jdks/temurin-17 && cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`. All existing tests must keep passing; never weaken or delete a test to make it pass.
- Wire protocol v1 is frozen: no change to `protocol/deck/v1/deck.proto`. New accepted `KeyChord.key` names are allowed only in Task 12 and must be documented in `docs/protocol.md`.
- Security invariants in `AGENTS.md` stay true: no secrets in logs, macros never use an implicit shell, scopes enforced, TLS pin unchanged.
- Visual identity (Android and desktop): background ink `#0B0C0A`, surface `#151613`, raised `#1C1D19`, highest `#262721`, well `#0D0E0B`, text cream `#F3F1E8`, soft text `#D5D3C8`, muted `#A3A599`, faint `#8A8C80`, accent lime `#DAFA9C` (on-accent `#0B0C0A`) used only for "act here" and "live", hairline cream at 10 to 14 percent alpha. Semantic colours (success `#4ADE80`, warning `#FBBF24`, danger `#F87171`, info `#60A5FA`) stay. Radii family 12, 16, 22, 28. Press feedback on pointer down (scale 0.97, about 90 ms, no bounce). Respect reduced motion.
- UI copy: plain, specific sentences. No exclamation marks, no em dashes, no words like seamless, supercharge, elevate. Do not add comments that narrate the task.
- Docs and UI never mention store publishing.
- No visual verification is possible here (no emulator, no phone attached). Put layout decisions in pure Kotlin or Rust functions with unit tests, and never claim on-device verification in docs or reports.
- Keep each file focused. If a file you must edit is already huge, add a new file for new logic instead of growing it.
- Commit message format: `<area>: <summary>` and end the message with the line `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

---

### Task 1: Android brand foundation (icon, palette, fonts)

**Why:** The app installs with the default Android icon and uses a generic teal-on-navy skin. Everything later builds on these tokens.

**Files:** `android/app/src/main/AndroidManifest.xml`, `android/app/src/main/res/{mipmap-anydpi-v26,drawable,values,font}/*`, `android/app/src/main/java/com/rijhan/deck/ui/theme/{Color,Type,Theme}.kt`, `android/app/src/main/java/com/rijhan/deck/ui/components/DeckComponents.kt` (only `DeckMark`), `scripts/gen-icons.py` (new), `packaging/icons/*` (generated), `packaging/fonts/*` (new, with OFL licence files), new test `android/app/src/test/java/com/rijhan/deck/ui/theme/ContrastTest.kt`.

**The mark:** a 2 by 2 grid of rounded keys. In a 108 by 108 viewport: key size 28, gap 6, radius 8, top-left corner of keys at (23,23), (57,23), (23,57), (57,57). Three keys cream `#F3F1E8`, the top-right key lime `#DAFA9C`. Background ink `#0B0C0A`.

**Requirements:**
1. Adaptive launcher icon: `mipmap-anydpi-v26/ic_launcher.xml` and `ic_launcher_round.xml` (background colour resource `deck_icon_bg` = `#0B0C0A`, foreground vector `drawable/ic_launcher_foreground.xml` with the mark, `monochrome` layer using a single-colour copy of the mark). Set `android:icon` and `android:roundIcon` in the manifest. The foreground must stay inside the central 66 by 66 safe zone (the geometry above does).
2. Retune `Color.kt` values only (keep every existing token name so no call site changes): `DeckBackground #0B0C0A`, `DeckSurface #151613`, `DeckSurfaceRaised #1C1D19`, `DeckSurfaceHighest #262721`, `DeckSurfaceWell #0D0E0B`, `DeckHairline` cream `#F3F1E8` at 10 percent alpha, `DeckHairlineStrong` cream at 20 percent, `DeckText #F3F1E8`, `DeckMuted #A3A599`, `DeckFaintMuted #8A8C80`, `DeckPrimary #DAFA9C`, `DeckPrimaryDim #B8D67E`, `DeckOnPrimary #0B0C0A`. Keep success/warning/danger/info. Update `DeckScrim` and `DeckSheetScrim` to ink-based. Update `Theme.kt` colour roles and `res/values/themes.xml` window background to `#0B0C0A` (and set the theme parent to a modern NoActionBar dark theme only if it needs no new dependency, otherwise leave the parent).
3. Fonts: convert the variable woff2 files from `/home/cane/Projects/pecularity/site/assets/fonts/` (`funnel-sans-v3-latin.woff2`, `funnel-display-v3-latin.woff2`, `martian-mono-v6-latin.woff2`) to TTF with fontTools (`python3 -c "from fontTools.ttLib import woff2; woff2.decompress('in.woff2','out.ttf')"`; fontTools and brotli are installed). Put TTFs in `packaging/fonts/` with the matching OFL licence text files, and copy to `android/app/src/main/res/font/funnel_sans.ttf`, `funnel_display.ttf`, `martian_mono.ttf`. In `Type.kt` define `DeckSans` (Funnel Sans), `DeckDisplay` (Funnel Display) and `DeckMono` (Martian Mono) families using `Font(R.font.x, weight, variationSettings = FontVariation.Settings(FontVariation.weight(n)))` for weights 400, 500, 600. Use Display for display and headline slots, Sans for title, body and label slots, Mono for `DeckMicroLabel` (uppercase, 11sp, positive tracking) and the numeric styles (`DeckMonoNumeric`, `DeckMonoSmall` and hero value styles). Keep the existing size-specific tracking scheme. If a converted font fails to render a weight, fall back to the platform family for that slot and say so in the report.
4. `DeckMark` composable in `DeckComponents.kt` draws the same 2 by 2 key mark (lime top-right key), replacing the old mark. Keep its signature.
5. `scripts/gen-icons.py` (Python standard library only, no Pillow): rasterizes the mark with 4x supersampling and writes `packaging/icons/deck-{16,32,48,64,128,256,512}.png` and a multi-size `packaging/icons/deck-host.ico` (PNG-compressed entries at 16, 32, 48, 64, 128, 256). Ink rounded-square tile (radius 22 percent of size) behind the mark. Run it and commit the outputs.
6. `ContrastTest.kt`: WCAG contrast ratio helper and assertions that DeckText, DeckMuted and DeckFaintMuted are at least 4.5 on DeckBackground, DeckSurface and DeckSurfaceRaised; DeckPrimary at least 4.5 on DeckBackground and DeckSurface; DeckOnPrimary at least 4.5 on DeckPrimary; success, warning, danger and info at least 4.5 on DeckSurface. If a pair fails, adjust only the failing token minimally and note it in the report.

**Verify:** Android gate. Also confirm `aapt2 dump badging` (build-tools 36.0.0) on the built APK lists an application icon, and list the new resource files.

**Commit:** `android: Pecularity palette, fonts and adaptive launcher icon`

---

### Task 2: Android adaptive shell (bottom tabs, landscape rail, slim header)

**Why:** The ~170dp header plus top tab strip dominates portrait and almost fills a landscape screen.

**Files:** new `android/app/src/main/java/com/rijhan/deck/ui/layout/DeckLayout.kt`, new `ui/shell/DeckShell.kt` (header, tab bar, rail), `ui/DeckHome.kt` (use the shell; keep all watch, pages-store, sheet and forget logic unchanged), `AndroidManifest.xml`, new test `src/test/java/com/rijhan/deck/ui/layout/DeckLayoutTest.kt`.

**Requirements:**
1. `DeckLayout.kt`: pure `data class DeckLayout(val widthDp: Int, val heightDp: Int)` with derived `isLandscape` (width greater than height), `isCompactHeight` (height under 480), and `fun deckLayoutFor(widthDp: Int, heightDp: Int): DeckLayout`; plus `@Composable fun rememberDeckLayout(): DeckLayout` reading `LocalConfiguration`. Unit-test the derivations including 360x800, 800x360, 411x891, 915x412 and a square 600x600 (not landscape).
2. Portrait: slim top header (one row, about 56dp): host name (title style, ellipsized), connection dot and label, RTT in Mono, and a quiet `Pages` text button on the right. The `DECK` micro label above the name is removed. Page navigation moves to a bottom tab bar on a surface with a hairline top edge: uppercase Mono labels (11sp), the selected tab in lime with a 2dp lime indicator, unselected muted, scrollable horizontally only when the labels do not fit, each target at least 48dp high, `Role.Tab` and `selectable` semantics preserved. Press feedback via the existing `pressScale`.
3. Landscape: a left rail (88dp wide) with the page labels stacked vertically (scrollable), `Pages` at the bottom; a 36dp status strip at the top of the content area with host name, status and RTT on one line. Content fills the remaining area. Respect display cutouts and system bars via `safeDrawingPadding` (keep).
4. Manifest: add `android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboardHidden|keyboard|uiMode"` and `android:windowSoftInputMode="adjustResize"` to `MainActivity` so rotation does not recreate the activity (drag lock, typed text and the camera scanner survive). Do not set `screenOrientation`.
5. Do not change page composables yet. Existing tests must pass unchanged.

**Verify:** Android gate.

**Commit:** `android: adaptive shell with bottom tabs and landscape rail`

---

### Task 3: Macros as a Stream Deck key grid

**Why:** Macros are the headline feature but render as two text tiles.

**Files:** `ui/pages/macros/MacrosPage.kt`, `ui/pages/macros/MacrosFormat.kt`, new `ui/pages/macros/MacroGridSpec.kt`, tests `src/test/.../ui/pages/macros/MacroGridSpecTest.kt` and the existing `MacrosFormatTest.kt` (extend, never weaken).

**Requirements:**
1. Pure `fun macroGridSpec(widthDp: Int, heightDp: Int, count: Int, gutterDp: Int = 16, gapDp: Int = 10): MacroGridSpec(columns, keySizeDp, gapDp)`. Keys are square. Aim for keys between 84 and 120dp: columns = clamp(floor((width minus 2 times gutter plus gap) divided by (84 plus gap)), 3, 8), then key size = (width minus 2 times gutter minus gap times (columns minus 1)) divided by columns, capped at 120. Test 360x800 gives 3 columns, 800x360 content width about 700 gives 6 or 7, one macro still yields a normal-size key, and 8-column cap.
2. Rebuild the grid with `LazyVerticalGrid(GridCells.Fixed(spec.columns))`. Each key: square, 22dp radius, `DeckSurfaceRaised` fill, hairline border, the host-provided `icon` string rendered large and centred (if empty use the first letter of the label; short symbols like `>_` use the Mono style), the macro `color` used to tint the icon, the label below in 12sp (2 lines max, ellipsis). Macros with `confirm = true` show a small lime dot in the corner. Running macro: dimmed key with the existing `DeckSpinner`. Not connected: keys dimmed and non-clickable. Press feedback via `pressScale`; keep the duplicate-tap guard and confirm dialog behaviour exactly.
3. Group headers: when macros have several groups, show each group name as a full-width micro-label row (`GridItemSpan(maxLineSpan)`) above its keys. A single group shows no header. A page with a `groupFilter` shows only that group.
4. Latest run: replace the large card with a 56dp strip pinned under the grid (label, state dot and word, duration). Tapping the strip opens a `ModalBottomSheet` (same style as the Pages sheet) with state, exit code, error and the output tail in a scrollable Mono well. Reuse the existing formatting helpers. No stale output while running.
5. Improve the empty states copy but keep them honest: loading, no macros on this PC, no macros in this group.

**Verify:** Android gate.

**Commit:** `android: macros as a key grid with run strip`

---

### Task 4: Touchpad and Keyboard layouts for landscape and compact screens

**Files:** `ui/pages/input/TouchpadPage.kt`, `ui/pages/input/KeyboardPage.kt`, new `ui/pages/input/InputLayout.kt`, tests `InputLayoutTest.kt` plus the existing `InputHelpersTest.kt` (unchanged).

**Requirements:**
1. Pure functions with tests: `touchpadArrangement(widthDp, heightDp)` returning `PadAndSideButtons` when landscape (width greater than height) and `PadAboveButtons` otherwise; `keyGridColumns(availableWidthDp)` returning 3 below 480, 4 from 480 to 719, 6 from 720.
2. Touchpad landscape: the pad fills the area (weight 1), with a right column about 112dp wide holding Left, Right and Drag as stacked 56dp or taller segments; the hint text collapses into a single quiet line inside the pad that fades once the first touch happens (state resets when the page is left). Portrait keeps the pad above the tray but gives the pad the full remaining height. Gesture, drag-lock and release-on-dispose logic stays byte-for-byte equivalent in behaviour; do not touch `PointerAccumulator`.
3. Keyboard: the page scrolls vertically and works with the IME open (use `imePadding` once at the page root, not twice). Landscape uses two panes: left pane holds the text field with Send and Backspace; right pane holds special keys and shortcuts in `keyGridColumns` columns. Portrait stacks as today. Keep every key, label and event mapping the same. Keycap targets stay at least 48dp.
4. Both pages keep their offline banner behaviour.
5. Shell follow-up (file `ui/shell/DeckShell.kt`): `DeckHome` already applies `safeDrawingPadding`, which includes the IME inset, so the portrait bottom tab bar currently rides above the open keyboard and wastes space. Hide the bottom tab bar (and in landscape the rail's page labels may stay) while the IME is visible, using `WindowInsets.isImeVisible` (`@OptIn(ExperimentalLayoutApi::class)`), and animate nothing. Also use `DeckLayout.isCompactHeight` to drop the status strip height to 28dp when the height is under 480dp.

**Verify:** Android gate.

**Commit:** `android: landscape and compact layouts for touchpad and keyboard`

---

### Task 5: Usage and System layouts for landscape

**Files:** `ui/pages/usage/UsagePage.kt`, `ui/pages/system/SystemPage.kt`, new `ui/layout/Columns.kt`, test `ui/layout/ColumnsTest.kt`.

**Requirements:**
1. Pure `fun columnsFor(contentWidthDp: Int, minCardDp: Int): Int` (at least 1, at most 3) with tests.
2. Usage: provider cards in a grid (1 column portrait, 2 in landscape) using `columnsFor(width, 320)`. Cards keep content and behaviour. Page headers must not hide under the shell (previous screenshots showed the first card cut off under the tab row after scroll).
3. System: CPU hero spans the full width; Memory, GPU, CPU temp, Network tiles flow into `columnsFor(width, 220)` columns; sensors and storage sections use the two-column layout in landscape. Keep the sparkline and all formatting logic, and keep existing `SystemFormatTest` and `UsageFormatTest` untouched and green.
4. Large-font safety: no fixed heights that clip text; tiles use `heightIn(min = ...)`.

**Verify:** Android gate.

**Commit:** `android: multi-column usage and system pages`

---

### Task 5b: Fixes from the first on-device review (OnePlus CPH2649, 1440x3168, density 640)

**Why:** The controller installed the Task 1 to 5 build on the real phone and found these defects. Fix exactly these.

**Files:** `ui/shell/DeckShell.kt`, `ui/pages/system/SystemPage.kt`, `ui/pages/input/TouchpadPage.kt`, `ui/pages/usage/UsagePage.kt` (only the column rule), `ui/theme/*` only if a stale colour constant lives there, tests for any new pure helper.

**Requirements:**
1. Portrait tab bar: with the five default pages the last label (`KEYBOARD`) is cut off and the bar scrolls. Make five default tabs fit a 360dp wide screen without scrolling: use the Mono family at 10sp with 0.3sp tracking (instead of 11sp with wide tracking) and equal-weight tabs when they fit (`tabsFitSideBySide` already exists). When there are more tabs than fit, keep horizontal scrolling and scroll the selected tab fully into view whenever the selection changes (use `ScrollState.animateScrollTo` with the tab's measured offset; no animation is required, an instant `scrollTo` is fine). Add a pure helper and a unit test for the scroll-target offset (selected tab centred when possible, clamped to the scroll range).
2. Landscape rail: `TOUCHPAD` and `KEYBOARD` labels touch the rail's right edge. Widen the rail to 112dp (and keep 16dp inner horizontal padding on each side), or shrink the rail label to 10sp so there are at least 12dp of padding on both sides at 88dp; choose widening. Update any constant or test that referenced 88.
3. System page, `CPU temp` tile: its label is garbled (clipped, shows stray marks) and the value sits cramped. Network tile: `Down`/`Up` values ellipsise (`236...`, `55....`). Make both the CPU temp tile and the Network tile span the full row width (like the CPU hero) in every layout, keep Memory and GPU two-up, and make the Network tile show Down and Up side by side as two columns with the value style reduced one step (use `DeckMonoSmall` or a 18sp Mono style) and `maxLines = 1` with no ellipsis at 320dp width (reason it through; if a value is still too long, `softWrap = false` plus `TextOverflow.Clip` is better than an ellipsis for numbers). The CPU temp tile gets a normal label row (`CPU TEMP` micro label, then the value) with no clipping.
4. System page landscape: the CPU hero card is taller than the whole visible area. When `DeckLayout.isLandscape` cap the hero height at 200dp (sparkline shrinks with it); keep portrait unchanged.
5. Touchpad: the pad surface still uses a stale blue-navy gradient (`TouchSurfaceTop`, `0xFF17212B`). Replace it with the ink palette: a vertical gradient from `DeckSurfaceRaised` to `DeckSurface`, no blue anywhere. Search the whole `ui/` tree for any other hard-coded blue or teal `Color(0x...)` literal left over from the old palette and replace each with a token; list what you found in the report.
6. Usage page in landscape shows one very wide card where two would fit; use `columnsFor(width, 300)` instead of 320 for provider cards and add a test row for it.

**Verify:** Android gate.

**Commit:** `android: fixes from first on-device review`

---

### Task 6: Linux packaging (AppImage hardening, .deb, installer tarball)

**Files:** `scripts/build-linux-portable.sh`, `scripts/build-desktop.sh`, `packaging/linux/*` (new `deck-host.desktop` template, `70-deck-uinput.rules`, `deck-uinput.conf`, `install.sh`, `uninstall.sh`, `AppRun`), `packaging/linux/deck-host.svg` (new mark), generated outputs only under `dist/`.

**Requirements:**
1. Replace `packaging/linux/deck-host.svg` with the Task 1 mark (same geometry on an ink rounded tile). Keep its filename.
2. Standardise artifact names without spaces: `dist/linux/DeckHost-x86_64.AppImage` (+ `.sha256`), `dist/linux/deck-host_<version>_amd64.deb`, `dist/linux/deck-host-<version>-linux-x86_64.tar.gz`, `dist/linux/deck-host` (portable binary). Version comes from the workspace (`0.1.0`). Remove generation of the old spaced `Deck Host-x86_64.AppImage` name and the dev-only `Deck Host.desktop` launcher that points at absolute paths; update the build scripts' header comments.
3. `AppRun` wrapper (POSIX sh, shipped inside the AppImage): resolve its own directory, check with `ldconfig -p` (fall back to scanning `/usr/lib*`, `/lib*`) that `libxkbcommon.so.0`, one of `libGL.so.1` or `libEGL.so.1`, and one of `libwayland-client.so.0` or `libX11.so.6` are present. If something is missing, print a short plain message naming the packages by family (Debian/Ubuntu: `libxkbcommon0 libgl1 libegl1 libwayland-client0 libx11-6`; Fedora: `libxkbcommon mesa-libGL mesa-libEGL libwayland-client libX11`; Arch: `libxkbcommon mesa libglvnd wayland libx11`; openSUSE: `libxkbcommon0 Mesa-libGL1 Mesa-libEGL1 libwayland-client0 libX11-6`) and, when `zenity` or `kdialog` exists and a display is set, show the same text in a dialog; exit 1. Otherwise `exec` the binary. Must be shellcheck-clean if shellcheck exists.
4. `.deb` built inside the Debian 11 container with `dpkg-deb --build` from a staged tree: `/usr/bin/deck-host`, `/usr/share/applications/deck-host.desktop` (Terminal=false, StartupWMClass=deck-host, Categories=Utility;Network;), hicolor icons from `packaging/icons/` plus the scalable SVG, `/usr/lib/udev/rules.d/70-deck-uinput.rules` and `/usr/lib/modules-load.d/deck-uinput.conf` (contents: `uinput`), `Depends: libc6 (>= 2.31), libxkbcommon0, libgl1 | libegl1, libwayland-client0 | libx11-6`, `postinst` that runs `udevadm control --reload-rules` and `udevadm trigger --subsystem-match=misc --sysname-match=uinput` and `modprobe uinput`, each guarded with `|| true`, and `postrm` that refreshes icon and desktop caches if the tools exist. The udev rule is exactly: `KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"`. Validate with `dpkg-deb --info/--contents` and `desktop-file-validate`.
5. Tarball: contains the binary, icons, desktop template, rules, `install.sh` and `uninstall.sh`. `install.sh` installs per user without root (binary to `~/.local/bin/deck-host`, desktop entry with absolute `Exec` to `~/.local/share/applications/deck-host.desktop`, icons under `~/.local/share/icons/hicolor`), runs `update-desktop-database` and `gtk-update-icon-cache` if present, prints that mouse and keyboard control needs one extra step done from the Deck Host window (the app offers a button), and never uses sudo. `uninstall.sh` reverses it. Both support `--prefix DIR` for testing. Test both scripts into a temp prefix in your report.
6. Update the portable build's launch smoke so it still passes. Document nothing in README yet (Task 16 does docs).

**Verify:** `./scripts/build-linux-portable.sh` completes (Docker is available), outputs listed, `sha256sum -c`, `dpkg-deb --info` of the deb, install and uninstall into a temp prefix, and `desktop-file-validate` on every desktop file. Rust gate not needed unless Rust files changed.

**Commit:** `packaging: AppRun checks, deb package and tarball installer`

---

### Task 7: Linux distro matrix and Wine smoke harness

**Why:** Compatibility is currently inferred. Docker is available, so run the real artifacts on many distros.

**Files:** new `scripts/verify-linux-matrix.sh`, new `scripts/verify-windows-wine.sh`, new `packaging/verify/` (Dockerfiles or inline package lists per distro), output reports under `.superpowers/matrix/` (untracked) and a short tracked summary `docs/compatibility.md`.

**Requirements:**
1. `verify-linux-matrix.sh [--distro NAME]... [--artifact portable|appimage|deb|tarball]`. Default distros: `ubuntu:20.04`, `ubuntu:22.04`, `ubuntu:24.04`, `debian:11`, `debian:12`, `fedora:latest`, `opensuse/leap:15.6`, `archlinux:latest`. For each: start a container with the repo `dist/linux` mounted read-only, install only the runtime packages a typical desktop already has plus a virtual display stack (xvfb, a software GL driver such as mesa dri, x11-utils or xdotool, ImageMagick for `import`), run the portable binary as a non-root user under `xvfb-run` with `LIBGL_ALWAYS_SOFTWARE=1` and `--dev --data-dir <tmp> --bind 127.0.0.1:<port>`, and assert: process alive after 6 s, TCP port listening, a window titled `Deck Host` exists (`xwininfo -root -tree` or `xdotool search --name`), and take a screenshot to `.superpowers/matrix/<distro>-<artifact>.png`. Also run the AppImage with `--appimage-extract-and-run` semantics (`APPIMAGE_EXTRACT_AND_RUN=1`), and on Debian-family images install the `.deb` with `apt-get install ./file.deb` and run the installed binary; on every image run the tarball `install.sh` into a temp prefix.
2. Each run prints one PASS or FAIL line per (distro, artifact) with the reason, and the script ends with a matrix summary and a non-zero exit if anything failed. It must clean up its containers. Image pulls may take time; use a persistent apt/dnf cache volume where practical.
3. Wayland attempt (best effort, never fatal): on `ubuntu:24.04` and `fedora:latest` try a headless Wayland compositor (weston headless or sway headless, whichever installs) and report PASS, FAIL or SKIPPED with the reason.
4. `verify-windows-wine.sh`: in a Debian 12 container with wine and xvfb installed, run `dist/windows/DeckHost.exe` (see Task 8 naming; until then use `dist/windows/Deck Host.exe`) with `--dev --data-dir <tmp> --bind 127.0.0.1:<port>` using a throwaway `WINEPREFIX` and `WINEDLLOVERRIDES="mscoree,mshtml="`, assert the port listens within 40 s and the process stays alive, and take a screenshot. State plainly in the output that Wine is not Windows.
5. Run the whole matrix once. Every FAIL gets investigated: fix real defects that live in packaging scripts or AppRun, and report any that live in the Rust GUI code as findings (do not edit Rust in this task). Write results to `docs/compatibility.md`: a plain list of what ran, what passed, what failed and why, the exact date, and what was not tested (real hardware, real Windows, KDE or GNOME specifics, FUSE-mounted AppImage on a real desktop).

**Verify:** the scripts run to completion; attach the summary lines to your report.

**Commit:** `scripts: Linux distro matrix and Wine smoke harness`

---

### Task 8: Windows build hardening (profile, resources, installer)

**Files:** `Cargo.toml` (workspace profile), `crates/desktop/Cargo.toml`, new `crates/desktop/build.rs`, new `packaging/windows/{deck-host.rc,deck-host.manifest,installer.nsi}`, `scripts/build-desktop.sh`, generated outputs only under `dist/windows/`.

**Requirements:**
1. Workspace `[profile.release]`: `strip = true`, `lto = "thin"`, `codegen-units = 4`, `panic = "unwind"` (leave unwinding). Confirm both the Linux Docker build and the Windows GNU build still succeed and report the size change.
2. `embed-resource` as a build-dependency of `deck-desktop` only for Windows targets (`[target.'cfg(windows)'.build-dependencies]` does not fire when cross-compiling from Linux, so gate on the `CARGO_CFG_TARGET_OS` env var inside `build.rs` and put the dependency under plain `[build-dependencies]`). `build.rs` compiles `packaging/windows/deck-host.rc` only when the target OS is windows and does nothing otherwise. The `.rc` embeds `packaging/icons/deck-host.ico` as the application icon, a `VERSIONINFO` block (FileDescription `Deck Host`, ProductName `Deck`, FileVersion and ProductVersion `0.1.0.0`, OriginalFilename `Deck Host.exe`, InternalName `deck-host`; no company or copyright line), and the manifest as `RT_MANIFEST`. Manifest: `asInvoker`, `PerMonitorV2` DPI awareness, UTF-8 active code page, long-path aware, Windows 10 and 11 supported-OS GUID. Confirm cross-compilation with mingw works (`x86_64-w64-mingw32-windres` exists).
3. Per-user NSIS installer `packaging/windows/installer.nsi`: installs to `$LOCALAPPDATA\Programs\Deck Host`, no admin rights (`RequestExecutionLevel user`), Start Menu shortcut, uninstaller with an entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall`, an optional "Start Deck Host when I sign in" checkbox that writes the `HKCU\...\Run` value with `--minimized`, and a "Run Deck Host" finish option. Output `dist/windows/DeckHost-Setup.exe`. Built in a Debian 12 container with the `nsis` package from `scripts/build-desktop.sh` (skip with a clear message if Docker is unavailable).
4. `build-desktop.sh` produces `dist/windows/DeckHost.exe` (no spaces, plus keep `Deck Host.exe` only if needed for back-compat; prefer a single no-space name and update the Task 7 Wine script reference) and `DeckHost-Setup.exe`, with sha256 sidecars. Verify with `file`, `x86_64-w64-mingw32-objdump -x` (subsystem 2 GUI, icon resource present via `wrestool` if available or `objdump -s -j .rsrc` size check) and by running the installer under Wine silently (`/S`) in the Task 7 container, then checking the installed exe exists and the uninstaller removes it. Wine is not Windows: say so in the report. Task 7 found that Wine 8 (Debian 12) and Wine 10 (Debian trixie) could not run the exe in a container (Rust's standard library needs `bcryptprimitives.dll`, a Windows 10 DLL that old Wine lacks; trixie's wineboot aborted). Try a current Wine from an `archlinux:latest` container (`pacman -S wine xorg-server-xvfb`, throwaway prefix, still under Xvfb, never on the host display) for both the exe smoke and the installer `/S` check, and update `scripts/verify-windows-wine.sh` to support it (keep the Debian path as a fallback). If current Wine still cannot run the exe, record the exact error in `docs/compatibility.md` and do not claim a pass.

**Verify:** Rust gate including both Windows checks; `./scripts/build-desktop.sh` completes.

**Commit:** `build: stripped Windows exe with icon and version info, per-user installer`

---

### Task 9: Host health checks and Linux input-access helper (library only)

**Why:** On Linux the touchpad silently does nothing without `/dev/uinput` access, and firewalls block the port. The window must detect and fix this.

**Files:** new `crates/host/src/health.rs` (export from `lib.rs`), tests in the same file or `crates/host/tests/health.rs`.

**Requirements:**
1. Types: `HealthStatus { Ok, Warn, Action }`, `HealthCheck { id: &'static str, status, title: String, detail: String, fix: Option<HealthFix> }`, `HealthFix { EnableLinuxInput, CopyCommand(String) }`. A `HealthProbe` trait (real impl reads the system; tests use a fake) with methods for: uinput node exists, uinput writable by the current user, bound address is loopback, LAN addresses found, firewall state (Linux: detect `ufw` active via `ufw status` output is root-only, so read `/etc/ufw/ufw.conf` ENABLED and treat unreadable as unknown; detect `firewalld` via the running state of `firewall-cmd --state` with a 2 s timeout), current OS. `pub fn run_health_checks(probe: &dyn HealthProbe, port: u16, dev_mode: bool) -> Vec<HealthCheck>`.
2. Checks: `network` (Ok with a LAN address; Warn when only loopback, with the existing guidance), `input` (Linux: Ok when writable; Action with `EnableLinuxInput` when node missing or not writable; Windows: Ok plus a detail line that elevated windows and the lock screen cannot be controlled; dev mode: Ok with detail "Simulated input in development mode"), `firewall` (Linux with ufw enabled or firewalld running: Warn with `CopyCommand("sudo ufw allow 47653/tcp")` or `CopyCommand("sudo firewall-cmd --add-port=47653/tcp --permanent && sudo firewall-cmd --reload")`, port interpolated; otherwise Ok; Windows: Ok with the detail that Windows asks once and Private networks must be allowed).
3. Linux fix script as a constant string plus a function `pub fn enable_linux_input_command() -> (String, Vec<String>)` returning `("pkexec", ["/bin/sh", "-c", FIXED_SCRIPT])`. FIXED_SCRIPT is a compile-time constant containing no interpolated values: it writes `/etc/udev/rules.d/70-deck-uinput.rules` with exactly `KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"`, writes `/etc/modules-load.d/deck-uinput.conf` containing `uinput`, runs `modprobe uinput`, `udevadm control --reload-rules` and `udevadm trigger --subsystem-match=misc --sysname-match=uinput`, and `set -e` at the top. `pub async fn apply_linux_input_fix() -> Result<(), String>` spawns it with a 90 s timeout, returns a short user-facing error (never raw stderr) on failure, and treats a cancelled polkit dialog (exit 126 or 127) as a calm "Cancelled" result.
4. Tests: every check branch via the fake probe; the fix command is the exact constant and contains no `{`-style interpolation; the rule text is exact; the function is compiled on Windows too (cfg-gate the spawn, return an Unsupported error there).

**Verify:** Rust gate with Windows checks.

**Commit:** `host: health checks and Linux input access helper`

---

### Task 10: Desktop window re-skin and health UI

**Files:** `crates/desktop/src/app.rs`, `crates/desktop/src/main.rs` (icon), `crates/desktop/src/helpers.rs` only if needed, new `crates/desktop/src/theme.rs`, fonts from `packaging/fonts/`.

**Requirements:**
1. Move the colour constants into `theme.rs` and retune to the Global Constraints palette (ink, cream, lime accent; amber, red, green semantic). Embed Funnel Sans as the proportional font and Martian Mono as monospace with `include_bytes!` and egui `FontDefinitions`; keep egui defaults as fallbacks so missing glyphs still render. Window and taskbar icon drawn in code use the new 2 by 2 key mark (replace `make_icon`).
2. Replace the old teal accents with lime for "act here" (primary buttons, Copy link) and live state; keep semantic colours for status. Keep every existing behaviour, text, size limit and test.
3. New "Checks" card between the header and the pairing card showing `run_health_checks` results (run on a background thread at start and after each Retry and fix; re-run every 30 s). Row: status dot, title, one-line detail, and the action: `Fix` runs `apply_linux_input_fix` and then restarts the host runtime exactly as Retry does, showing "Restarting Deck Host" and a calm result line; `Copy command` copies to the clipboard with brief "Copied" feedback. All-Ok collapses the card to a single quiet "Ready to pair" line.
4. Keep the QR the largest element. Update the loopback banner and footer copy only if needed for tone.
5. Unit tests for any new pure helpers (check-row formatting, state transitions). Provide a screenshot only if you can run it under Xvfb in Docker with the Task 7 approach; otherwise say not captured.

**Verify:** Rust gate with Windows checks; run the release binary with `--dev` under the Docker Xvfb recipe from Task 7 if feasible and attach the screenshot path.

**Commit:** `desktop: Pecularity skin and health checks card`

---

### Task 11: Background run, start at login, remove phones

**Files:** new `crates/desktop/src/settings.rs`, new `crates/desktop/src/autostart.rs`, `crates/desktop/src/{app,main,host}.rs`, `crates/host/src/devices.rs` plus whatever the server needs to drop live connections, tests.

**Requirements:**
1. `settings.rs`: `DesktopSettings { keep_running_on_close: bool (default true), start_at_login: bool (default false) }`, stored as `desktop.json` in the data dir, loaded tolerantly (missing or invalid file gives defaults) and saved atomically with owner-only permissions on Unix.
2. Close behaviour: when `keep_running_on_close` is true, a window close request is cancelled and the window is minimised (`ViewportCommand::CancelClose` then `Minimized(true)`); a one-time line under the footer reads "Deck Host keeps running in the background. Quit from here to stop it." A visible `Quit Deck Host` button always really exits and stops the host. With the setting off, close exits as before. Add `--minimized` to the CLI parser (starts the window minimised) with parser tests.
3. `autostart.rs`: pure builders plus thin appliers. Linux writes `~/.config/autostart/deck-host.desktop` (`Exec` quoted, using `$APPIMAGE` when set else `current_exe()`, with `--minimized`, `X-GNOME-Autostart-enabled=true`, `Terminal=false`); Windows runs `reg.exe add/delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v "Deck Host"` through `std::process::Command` with an argv array and `CREATE_NO_WINDOW`. Unit-test the generated desktop file text, the quoting of paths with spaces, and the reg argv.
4. Settings card in the window with two switches (Keep running when closed, Start when I sign in) wired to the above, plus errors shown inline.
5. Remove phones: `DeviceStore::remove(device_id) -> Result<bool, HostError>` persisting to `devices.json`; the server must reject authentication for a removed device and close any live connection of that device promptly. Investigate how `server.rs` and `router.rs` hold the store and implement the smallest correct mechanism (for example a shared handle plus a per-connection revocation check or channel). Add an integration test proving a connected device is disconnected and cannot re-authenticate after removal. In the Paired devices card add a `Remove` button per row with an inline two-step confirm ("Remove Pixel? Remove / Cancel"), no modal.
6. Android: when authentication fails for a previously paired host, the failure message must say the PC does not recognise this phone and offer the existing Forget flow. Find where the Failed state is displayed and keep the change minimal, with a test if the logic is pure.

**Verify:** Rust gate with Windows checks and the Android gate.

**Commit:** `desktop: keep running in background, start at login, remove paired phones`

---

### Task 12: Media keys end to end

**Files:** `crates/host/src/input/{mod,linux,windows}.rs` and their tests, `docs/protocol.md` (key list), Android `ui/pages/input/{KeyboardPage,InputHelpers}.kt` plus tests.

**Requirements:**
1. New accepted key names (no proto change): `volume_up`, `volume_down`, `mute`, `play_pause`, `next_track`, `prev_track`, `stop_media`. Update `validate_key` and its tests (exact accepted set, boundary rejects).
2. Linux: add `KEY_VOLUMEUP`, `KEY_VOLUMEDOWN`, `KEY_MUTE`, `KEY_PLAYPAUSE`, `KEY_NEXTSONG`, `KEY_PREVIOUSSONG`, `KEY_STOPCD` to the virtual keyboard capabilities and the logical-key mapping, with mapping tests. Windows: `VK_VOLUME_MUTE 0xAD`, `VK_VOLUME_DOWN 0xAE`, `VK_VOLUME_UP 0xAF`, `VK_MEDIA_NEXT_TRACK 0xB0`, `VK_MEDIA_PREV_TRACK 0xB1`, `VK_MEDIA_STOP 0xB2`, `VK_MEDIA_PLAY_PAUSE 0xB3` in the key table (these are extended keys: set the extended-key flag only if the existing code does so for similar keys; add a unit test on the table if the table is testable on Linux).
3. Android Keyboard page: a `MEDIA` group above shortcuts with keys Previous, Play/Pause, Next, Volume down, Volume up, Mute using the same `DeckKey` styling and the key names above, and a pure test that the media key table maps labels to the exact key strings.
4. `docs/protocol.md`: add the names to the documented key list, and state that unknown names are still rejected by older hosts (a phone should hide nothing, hosts reject politely).

**Verify:** Rust gate with Windows checks, Android gate.

**Commit:** `input: media keys across host and phone`

---

### Task 13: Hotkey and URL macros, starter pack

**Files:** `crates/host/src/macros/{registry,service,mod}.rs`, `crates/host/src/main.rs` (macros template), `crates/desktop/src/host.rs` if the template lives there, `examples/macros.example.toml`, `crates/host/tests/macros_service.rs` and `tests/config_examples.rs`, `docs/setup.md` (macros section only).

**Requirements:**
1. `MacroDefinition` gains `kind`: `command` (default, existing behaviour), `hotkey`, `url`. Registry validation: `hotkey` requires `keys` (1 to 5 strings: zero or more of `ctrl`, `alt`, `shift`, `meta` followed by exactly one key that passes `validate_key`), rejects `command` mixed in; `url` requires `url` starting with `http://` or `https://` (parsed, no spaces, max 2048 bytes); `command` keeps all current rules and the other kinds forbid `command`, `args`, `cwd` and `env`. Existing files without `kind` must parse unchanged. Phone-facing `Macro` metadata stays identical (no new fields leak).
2. Service: `hotkey` macros press the chord through the existing `InputController` (inject a small trait or closure so tests use a fake), producing run state SUCCEEDED with output tail `Pressed ctrl+alt+t`; `url` macros open the URL with an argv array and no shell (Linux `xdg-open <url>`, Windows `rundll32 url.dll,FileProtocolHandler <url>`), SUCCEEDED when the opener exits 0, FAILED with a short message otherwise. Confirm flag, busy guard, concurrency limit, timeout and process-tree kill behaviour stay for `command` macros; hotkey and url macros still count against busy and confirm rules.
3. Starter pack: when the live-mode `macros.toml` is first created, write real macros (not comments): group `Media`: Play/Pause, Next, Previous, Volume Up, Volume Down, Mute as `hotkey` macros with icons (`>`, `>>`, `<<`, `+`, `-`, `x` or similar plain glyphs) and lime or neutral colours; keep a commented section showing `command` and `url` examples. Existing files are never overwritten. Dev mode mock macros unchanged.
4. Update `examples/macros.example.toml` (validated by `config_examples.rs`) and the macros section of `docs/setup.md`.

**Verify:** Rust gate with Windows checks.

**Commit:** `macros: hotkey and url kinds with a media starter pack`

---

### Task 14: Android settings and feel (sensitivity, natural scroll, haptics, keep awake)

**Files:** new `core/settings/InputSettings.kt` and `InputSettingsStore.kt` (DataStore Preferences, same pattern as `PageConfigStore`), `ui/settings/PagesSheet.kt` (becomes "Pages and settings"), `ui/pages/input/{InputHelpers,TouchpadPage}.kt`, `ui/pages/macros/MacrosPage.kt`, `ui/DeckHome.kt`, `DeckApplication.kt`, tests.

**Requirements:**
1. `InputSettings(pointerSpeed: Float = 1.0, naturalScroll: Boolean = false, haptics: Boolean = true, keepScreenOn: Boolean = false)` with clamping (speed 0.5 to 2.5) and a store exposing a `Flow`. Unit tests for clamping and defaults.
2. Pointer speed multiplies dx and dy before the existing accumulator rounding, natural scroll flips scroll direction. Implement as pure functions applied before `PointerAccumulator` calls so the accumulator stays unchanged; test with fixed inputs (speed 2.0 doubles, 0.5 halves, natural scroll flips sign, defaults are identity).
3. Haptics: a light tick on macro key press, keyboard key press and Drag toggle, using `LocalHapticFeedback` (`HapticFeedbackType.TextHandleMove` or `LongPress` as appropriate), only when enabled.
4. Keep screen on: when enabled, set `keepScreenOn` on the host view while the home screen is composed (clear on dispose).
5. Settings UI inside the Pages sheet, a `Settings` section below the page list: a slider for pointer speed (with the value shown in Mono), and three switches with plain labels. Same sheet styling.

**Verify:** Android gate.

**Commit:** `android: pointer speed, natural scroll, haptics and keep-awake settings`

---

### Task 15: Automatic discovery (mDNS)

**Files:** `crates/host/Cargo.toml` (add `mdns-sd`), new `crates/host/src/discovery.rs`, wiring in `crates/host/src/main.rs` and `crates/desktop/src/host.rs`, Android new `core/net/HostLocator.kt`, `core/control/DeckController.kt`, `core/storage/PairedHostStore.kt`, `AndroidManifest.xml` if a permission is required, tests.

**Requirements:**
1. Host: advertise `_deck._tcp.local.` with instance name = host name, the bound port, and TXT records `v=1`, `id=<host_id>`. Start only when the bind address is not loopback and not in dev loopback mode; stop with the runtime. Failures to start mDNS are logged at warn without secrets and never stop the host. Addresses advertised are the discovered LAN IPv4 addresses already used for the pairing QR. Confirm the new crate builds for the Debian 11 Docker target and `x86_64-pc-windows-gnu`.
2. Android: `HostLocator` interface (`fun candidates(hostId: String): Flow<List<String>>`) with an `NsdManager` implementation (discover, serialise `resolveService` calls, match TXT `id` to the paired host id, emit `ip:port` strings) and a fake for tests. `DeckController` starts discovery only while the connection is not `Ready` for more than 5 seconds, stops it when Ready or on forget, merges resolved addresses to the front of the stored address list (deduplicated, capped at 8) and persists them, then lets the existing reconnect logic try them. Certificate pinning is unchanged: a discovered address is only a candidate and still must present the stored fingerprint. Test the merge logic and the start-stop policy with the fake and virtual time.
3. No UI change except one quiet line in the reconnecting state ("Looking for this PC on your network").
4. Document in the report that discovery is best effort (multicast can be blocked by routers, client isolation and firewalls).

**Verify:** Rust gate with Windows checks, `./scripts/build-linux-portable.sh --no-smoke` still builds, Android gate.

**Commit:** `discovery: mDNS advertise on the host and self-healing addresses on the phone`

---

### Task 15b: Gentler usage polling and "Not available" providers

**Why (user report):** The provider usage endpoints rate limit the host ("Claude usage is rate limited, try again later" is already visible on the phone). Today the host polls Claude every 60 s, OpenCode every 30 s and Antigravity every 60 s all the time, even with no phone watching; it fetches immediately on every start (ignoring the cache and any earlier backoff); the manual refresh cooldown is only 5 s; and providers that are not set up retry at the normal poll rate. The phone also gives a provider that is missing or signed out a full card with empty windows. Fix both ends.

**Files:** `crates/host/src/usage/{mod,claude,opencode,antigravity}.rs` (cadence and gating only, keep adapter parsing and the `AuthRequired` / `Unavailable` classification exactly as is), `crates/host/src/config.rs` and `examples/config.example.toml`, `crates/host/tests/usage_service.rs` and `usage_adapters.rs`, router if the watch count needs plumbing (`crates/host/src/router.rs`, `server.rs`), Android `ui/pages/usage/{UsagePage,UsageFormat}.kt`, `core/control/DeckController.kt` (only if the refresh error needs plumbing), tests, and the usage part of `docs/setup.md`.

**Host requirements:**
1. New defaults: Claude `poll_secs = 300`, OpenCode Go `120`, Antigravity `180`. Clamp configured values to minimums (Claude 120, OpenCode 30, Antigravity 60) so a config file cannot hammer an endpoint; document the clamp. Add `[usage]` settings `manual_cooldown_secs` (default 60, minimum 30), `idle_retry_secs` (default 600, minimum 120) and `max_backoff_secs` (default 1800, minimum 300), with serde defaults so existing config files still load.
2. Demand driven polling: scheduled polls run only while at least one connection is watching the usage stream. With no watcher the provider tasks sleep (no network calls, no `agy` runs). When a watcher appears: if the cached reading for a provider is younger than its poll interval and no backoff is active, do not fetch (the cached snapshot is sent as today); otherwise fetch once. The watcher count must be exact: decrement on unwatch, on replace (watch twice counts once per connection) and on disconnect. Implement with the smallest correct mechanism (for example a `tokio::sync::watch<usize>` or counter in the service that the router's usage forwarder increments and decrements with an RAII guard) and unit test it with `tokio::time::pause`.
3. Persisted backoff and freshness: `ProviderUsage.next_refresh_at_ms` and `updated_at_ms` are already cached to disk. At startup honour them: a provider with a cached `next_refresh_at_ms` in the future is not fetched before that time, and a cached reading younger than the poll interval is not refetched at startup. Restarting the host must never reset a rate limit penalty.
4. Rate limit penalty: on `RateLimited` the next attempt is `max(Retry-After, 2 x poll interval)` then doubles with each consecutive rate limit, plus up to 10 percent random jitter, capped by `max_backoff_secs`; success resets. Transient errors keep the existing doubling from the poll interval. Manual refresh must not bypass an active backoff: if a provider is in backoff until T, a manual refresh of that provider answers `RATE_LIMITED` with the remaining seconds as `retry_after`, without calling the endpoint. `refresh all` skips providers that are in backoff or in the not-available idle state and still returns Ack if at least one provider was attempted or all were skipped for those reasons; it returns `RATE_LIMITED` only when every provider is inside the manual cooldown.
5. Not available providers: for `AuthRequired` and `Unavailable` results with no cached windows, the retry delay is `idle_retry_secs` (not the poll interval), and no extra effort is spent re-trying on every watcher change. A manual "check again" is allowed once per `manual_cooldown_secs`. Local-only detection (credentials file present, binary found) is cheap, so those cases may re-check every 60 s without touching the network, but only if it is a pure local check you can do in the adapter without restructuring it; otherwise skip this.
6. Tests with `tokio::time::pause`: no fetch without a watcher; one fetch when a watcher appears and cache is stale; no fetch when cache is fresh; watcher count after watch, unwatch, double watch, disconnect; backoff doubling with jitter bounded (inject the jitter source so tests are deterministic); manual refresh during backoff returns RATE_LIMITED with the remaining time and makes no HTTP call (use the existing fake adapter that counts fetches); startup honours cached `next_refresh_at_ms`; refresh-all skipping rules; config clamps and defaults; existing tests keep passing (update expected defaults only where a test pins the old 60 s and 30 s numbers and say so).

**Android requirements:**
7. Providers whose state is `UNAVAILABLE` or `AUTH_REQUIRED` and that have no windows render as a compact "not available" row instead of a full card: provider name, a muted badge reading `Not available`, one line with the host's message as the reason, and a quiet `Check again` text button (disabled with a visible countdown while the host cooldown is running). They are sorted after providers that have data and never show empty meters. If a provider has cached windows (state `STALE`), keep the full card and show the reason banner as today.
8. Refresh feedback: the `Refresh` and `Refresh all` buttons lock for 30 s after a tap (client side) and also for the `retry_after` the host returns with `RATE_LIMITED` (find how the controller surfaces that error; if the retry-after is only in the message text, parse it in a small pure tested function, falling back to 60 s). While locked the button label reads `Wait 42s` (Mono, updates each second, no animation required). The snackbar for a rate-limited refresh says "Checked recently. Try again in 42s." (plain copy, no exclamation marks, no em dashes). Show `Next check in 4m 12s` under the update time when the provider has `next_refresh_at_ms` in the future (reuse the existing ticking clock).
9. `Refresh all` only asks for providers that are not in the not-available state.
10. Pure formatting and lock logic in `UsageFormat.kt` (or a new `UsageRefreshLock.kt`) with JVM tests. Existing tests stay green.

**Docs:** update the usage and config sections of `docs/setup.md` (new defaults, clamps, demand-driven polling, not-available behaviour). Do not touch other docs.

**Verify:** Rust gate with Windows checks, and the Android gate.

**Commit:** `usage: gentler polling, persisted backoff and not-available providers`

---

### Task 17: Icon tabs (user request)

**Why:** The user finds text labels in the tab bar and rail hard to read at a glance and asked for real icons.

**Files:** new vector drawables `android/app/src/main/res/drawable/ic_tab_{usage,macros,system,touchpad,keyboard,group}.xml`, `ui/shell/DeckShell.kt`, new `ui/shell/PageIcons.kt` (pure mapping plus a small composable), `ui/shell/` tests, and the shell paragraph of `docs/ui-review.md` (one short subsection).

**Requirements:**
1. Six hand-drawn 24dp vector icons in one consistent outline style: 24 by 24 viewport, 1.75 stroke width, round caps and joins, no fills except tiny dots, drawn with `android:strokeColor="#FFFFFF"` (tinted at runtime). Designs: `usage` = three vertical bars of different heights on a baseline; `macros` = 2 by 2 rounded squares; `system` = a chip (rounded square with pins on all four sides and a smaller inner square); `touchpad` = a rounded rectangle with a horizontal divider near the bottom and a short vertical split in the bottom strip (two button zones) and a small dot in the upper area; `keyboard` = a rounded rectangle with a 3 by 3 pattern of small key dots or short dashes and a longer space bar line beneath; `group` = a 2 by 2 grid where the top-right square is a plus sign (macro page). Keep every shape inside a 2dp margin so tinting at 24dp never clips; prefer simple paths (rectangles with rx, lines, circles via arcs).
2. `PageIcons.kt`: `fun pageIconRes(type: PageType): Int` mapping USAGE, MACROS, SYSTEM, TOUCHPAD, KEYBOARD and MACRO_GROUP to the drawables, and `@Composable fun PageIcon(type, tint, modifier)` using `Icon(painter = painterResource(id), contentDescription = null, tint = tint)` at 24dp. Test the mapping covers every enum value, ids are non-zero and the five main types map to distinct drawables.
3. Portrait bottom tab bar: replace the uppercase label with the icon centred in each tab. The selected tab shows its icon in lime and its page title as a tiny label (Mono 10sp, lime) below the icon; unselected tabs show the muted icon only. The lime 2dp indicator line stays. Each tab keeps at least a 48dp touch target and equal weight when they fit; with many pages the bar scrolls and the selected tab still scrolls into view (reuse the existing scroll helper). Accessibility: every tab has `contentDescription` equal to the page title and `Role.Tab` plus `selected` semantics; do not rely on colour alone (the selected tab also shows its label and indicator).
4. Landscape rail: same rule (icon for every item; the selected item also shows its title below the icon). Rail width may drop back to 88dp since labels are mostly gone; keep at least 12dp inner padding; update any constant or test that pins the rail width, and say so in the report.
5. Press feedback unchanged (`pressScale`), no new animation, nothing animated when reduced motion is on.
6. Do not touch page content composables, state logic or tests other than shell tests. Custom macro group pages use the `group` icon and show their title when selected.

**Verify:** Android gate.

**Commit:** `android: icon tabs for the bottom bar and rail`

---

### Task 18: Desktop window, landscape two-column layout (user request)

**Why:** The Deck Host window is a single 560 by 840 portrait column, so on a PC it looks like a phone app in a window. Use a landscape layout that uses the space.

**Files:** `crates/desktop/src/{app,main,theme,checks,devices_card,settings_card}.rs` plus a new `crates/desktop/src/layout.rs` for pure layout logic and its tests; `docs/ui-review.md` (short subsection), `README.md` screenshot caption only if it describes the window size.

**Requirements:**
1. Default window 1120 by 700 logical pixels, minimum 880 by 560 (was 560 by 840 and minimum 460 by 660). Keep it resizable and keep the icon, title, app id and close behaviour.
2. Pure layout function in `layout.rs`: `fn layout_mode(width: f32) -> LayoutMode` with `Wide` (width at least 860), and `Narrow` (below 860, the existing single centred column with a maximum content width of 560, scrolling vertically, behaves exactly as today). Add `fn column_widths(total: f32, gap: f32) -> (f32, f32)` for the wide layout: left column about 40 percent (clamped between 340 and 460), right column the rest. Unit tests for the thresholds (859 narrow, 860 wide), the clamps at 880, 1120 and 1920 widths, and that left + gap + right never exceeds total.
3. Wide layout, two independently scrolling columns with 20 px outer padding and a 20 px gap:
   - Left column (control and status): brand tile, `DECK HOST` micro label and the sub line; host name; status row (dot, `Running`, address, `+N more`); mode chip; the Checks card (collapses to `Ready to pair` when all is well); Settings card; Paired devices card.
   - Right column (pairing): the pairing request card on top when one is pending (amber border, same content and buttons, scrolls into view when it appears as today), then the `Pair a phone` card with the QR code as the dominant element. Size the QR to the space: the largest integer-module square that fits `min(right column inner width, available height minus the heading and the steps area)` while never going below the existing minimum module size and always keeping the white tile with a 4-module quiet zone; steps and the link well sit beside or below the QR depending on room (if the right column inner width is at least 560 px, place the three numbered steps and the copy-link well to the right of the QR with the QR on the left; otherwise stack as today). `Copy link` stays under the link well.
   - A slim footer across the full width under both columns: `Closing this window stops the host.` or the background-run note, plus the `Quit Deck Host` button on the right (move the Quit button here in wide mode; keep today's placement in narrow mode).
4. Status pill `Running` stays top right of the left column header. The error card (`Couldn't start Deck Host`, Retry, Quit) and the starting card (spinner) are shown full width centred with a maximum width of 640 px in wide mode, in place of the two columns.
5. Keep every behaviour, string, colour token and existing test. Move code, do not rewrite behaviour. If `app.rs` becomes unwieldy, extract the two column bodies into functions in new files (`left_column.rs`, `right_column.rs`) rather than growing `app.rs`.
6. Screenshots are required, taken the way Task 10 did (release or debug binary in a container under Xvfb, the earlier harness in `packaging/verify/`, `--dev` mode with a loopback bind so the amber warning also shows): at 1120 by 700 (default), 880 by 560 (minimum), 1600 by 900 and 560 by 840 (narrow fallback). Look at them yourself, fix anything off (clipped text, QR too small, uneven columns), and list the paths in the report. A simulated pending pairing request is not required; say whether you verified that layout.

**Verify:** Rust gate with both Windows checks.

**Commit:** `desktop: landscape two-column window layout`

---

### Task 19: Desktop fonts that really render as Funnel and Martian Mono (user report)

**Why:** The user says the desktop window shows default fonts. The fonts are already embedded with `include_bytes!` (no download is needed, and egui never reads system fonts), but they are VARIABLE fonts whose default instance is weight 300 for Funnel (egui's `ab_glyph` cannot select variation axes), so text renders thin and generic, headings cannot be medium or semibold, and some symbols fall back to egui's built-in fonts.

**Files:** new `scripts/gen-static-fonts.py`, new `packaging/fonts/static/*.ttf` (generated, committed), `crates/desktop/src/theme.rs` plus call sites in `app.rs`, `checks.rs`, `devices_card.rs`, `settings_card.rs` and any new column files from Task 18, tests, short note in `docs/ui-review.md`.

**Requirements:**
1. `scripts/gen-static-fonts.py` (Python with fontTools, which is installed, using `fontTools.varLib.instancer.instantiateVariableFont` with `inplace=False`): from `packaging/fonts/funnel-sans-v3-latin.ttf` produce static instances at wght 400, 500 and 600; from `funnel-display-v3-latin.ttf` at 500 and 600; from `martian-mono-v6-latin.ttf` at 400 and 500 (keep its wdth axis at default). Set sensible name records (family `Funnel Sans`, style `Regular` / `Medium` / `SemiBold`; unique full names) and drop the variation tables. Write to `packaging/fonts/static/<name>-<weight>.ttf`, deterministic, re-runnable. The variable originals stay (Android uses them). Keep the OFL licence files beside them and mention the static files in `packaging/fonts/` licence notes if there is a README (do not invent one if there is none).
2. `theme.rs`: embed the seven static files and register each as its own `FontData`. Families: `Proportional` = Funnel Sans 400; named families `sans-medium` (500) and `sans-semibold` (600); `display` = Funnel Display 600 for the host name and large headings and `display-medium` (500) for card titles; `Monospace` = Martian Mono 400 and `mono-medium` (500). Each family lists egui's default fonts after ours as fallback. Public helpers next to the existing `display(size)`: `sans_medium(size)`, `sans_semibold(size)`, `display_medium(size)`, `mono_medium(size)`. Use the proper weights at the call sites: card titles medium, button labels medium, status text and micro labels as designed, body regular. Do not change colours or sizes except where a weight change forces a different size to keep the same visual width (mono labels are wide).
3. Symbols the fonts lack (`→ ← ✓ ✕ ▸ ✔`): find every use in the desktop crate's UI strings; replace with plain text or with shapes painted via egui `Painter` (a small check mark and cross drawn with line segments, a chevron) so nothing depends on fallback fonts. Keep `·` (present) and `°`.
4. Tests: `theme.rs` unit tests that (a) the first entry of Proportional, Monospace, every named family is one of our font keys, (b) the font data registered are the static files (compare lengths with `include_bytes!` constants), (c) a coverage check over all printable ASCII plus `· ° … ×` for the three base fonts using whatever glyph query egui 0.38 offers on a headless `egui::Context` after `install`, or, if that is not feasible headlessly, a small table-driven check with `ttf-parser` only if it is already in `Cargo.lock` as a dependency of egui (do not add crates; otherwise rely on fontTools in the generator script to assert coverage and print the result).
5. Visual proof: build and run the window in a container under Xvfb as in Tasks 10 and 18 (packaging/verify harness) and capture a screenshot, plus a 2x zoomed crop of a region with headings, body text and the mono address so the glyph shapes are visible (ImageMagick `convert -crop ... -scale 200%`). Look at them yourself and state in the report which font each text role renders in (identify Funnel by its shapes, for example the single-storey `a` is NOT Funnel's, compare against the phone screenshots listed in the report of Task 10 and the TTF specimens you can render with fontTools or PIL if available). Also render the same crop with the OLD variable fonts (git stash or a flag) for a before and after comparison and describe the difference.
6. After code and tests pass, rebuild the Linux and Windows desktop artifacts with `./scripts/build-desktop.sh --no-smoke` so `dist/` contains the final window (this also picks up Task 18's layout), and put the sha256 sums in the report. Do not install anything on the host.

**Verify:** Rust gate with both Windows checks.

**Commit:** `desktop: static font weights so Funnel and Martian Mono render as designed`

---

### Task 20: System tab grouped by hardware, temperatures inside their sections (user request)

**Why:** Today the System page shows a CPU load card, then separate Memory, GPU, CPU temp and Network tiles, then a long list of sensors grouped by raw chip names (GPU, RAM, Wi-Fi, Other, Storage, CPU, Fans) and storage volumes further down. The same hardware is scattered over four places. Group everything per piece of hardware, with that hardware's temperatures, fans, clocks, power and usage together.

**Files:** `ui/pages/system/SystemPage.kt`, `SystemFormat.kt`, new `ui/pages/system/SystemSections.kt` (pure grouping model plus tests in `SystemSectionsTest.kt`), existing `SystemFormatTest.kt` stays green. Android only, no host or protocol change (the existing `HardwareSensor.group`, `label`, `kind`, `value`, `DiskUsage` and the snapshot fields are enough).

**Requirements:**
1. Pure model in `SystemSections.kt`: `enum class HardwareSection { CPU, GPU, MEMORY, STORAGE, NETWORK, COOLING, BOARD_AND_POWER }` and `fun classifySensor(sensor: HardwareSensor): HardwareSection`. Rules on the lower-cased `group + " " + label`, applied in this priority: fans (kind FAN_RPM) go to CPU if the text contains `cpu`, GPU if it contains `gpu`, otherwise COOLING; then GPU keywords (`gpu`, `nvidia`, `geforce`, `radeon`, `amdgpu`, `rtx`, `gtx`, `quadro`, `arc a`), then CPU keywords (`cpu`, `core #`, `core i`, `ryzen`, `package`, `tctl`, `tdie`, `tccd`, `ccd`, `processor`, `xeon`), then MEMORY (`ram`, `dimm`, `dram`, `memory`), then STORAGE (`nvme`, `ssd`, `hdd`, `drive`, `storage`, `composite`, `disk`), then NETWORK (`wi-fi`, `wifi`, `wlan`, `iwlwifi`, `ethernet`, `network`, `nic`), then BOARD_AND_POWER for everything else (motherboard, battery `bat0`, voltages, `vin`, `+12v`, ACPI, Other). Table-driven tests with real labels seen on the user's Linux host (`GPU Core` group GPU, `RAM temp`, `Wi-Fi temp`, `NVMe Composite`, `NVMe Sensor 1`, `CPU Tctl`, `CPU fan`, `BAT0 in0` 16.8 V) and LibreHardwareMonitor style names (`CPU Package` under `Intel Core i7-12700H`, `Core #1`, `GPU Core` under `NVIDIA GeForce RTX 3060`, `Temperature` under `Samsung SSD 980`, `Fan #2` under `Nuvoton NCT6797D`, `CPU Total`).
2. `fun buildSections(snapshot: SystemSnapshot): List<SectionModel>` returns only sections that have data, in this order: CPU, GPU, MEMORY, STORAGE, NETWORK, COOLING, BOARD_AND_POWER. `SectionModel` holds the section, an optional headline (value and caption), an optional temperature summary (the section's primary temperature: for CPU prefer a label containing `package` or `tctl` or `tdie`, else the hottest CPU temperature; for others the hottest temperature in the section), and the ordered rows. Rows: CPU = load percent (with the existing sparkline in the card), temperature rows hottest first, fan rows, clock, power, voltage rows; GPU = load percent and VRAM used of total with a meter when present, then temperatures, fans, power, clocks; MEMORY = used of total with a meter and percent, then any memory temperatures; STORAGE = one row per `DiskUsage` with used of total and a meter, then a `Temperatures` sub-group with the storage sensors (NVMe, SSD); NETWORK = down and up rates side by side, then adapter temperatures (Wi-Fi); COOLING = unattached fans; BOARD_AND_POWER = motherboard temps, voltages, battery and everything unclassified, plus a footer row group with host name, OS and uptime (move them here from the page footer). Sensors of the same section keep a stable order.
3. Temperature status helper: `fun temperatureLevel(celsius: Double): TempLevel` with NORMAL below 70, WARM from 70 up to 85, HOT from 85; tests for 69.9, 70, 84.9, 85, and NaN or negative values (treated as NORMAL). In the UI a section header shows its temperature summary as a small value in Mono next to the section title, coloured: normal muted cream, warm warning amber, hot danger red (never lime; lime means live or act). Individual temperature rows get the same colour on the value only.
4. UI: each section is one card (22dp radius, hairline, same tokens as today) with a header row: section name as a micro label on the left and the temperature summary on the right; the CPU card keeps the big load figure and sparkline at the top; below, the rows as label on the left and value on the right in Mono with hairline dividers between rows; meters (8dp, lime fill, existing `Meter` component) for percent rows, memory and each disk. A section with only a single temperature row is shown compact. Remove the old separate Memory, GPU, CPU temp and Network tiles and the old raw hardware groups list; nothing is lost: every sensor and disk appears exactly once in exactly one section (add a test that builds a snapshot with N sensors and M disks and asserts the total row count across sections equals N plus the disk rows plus the derived rows, and that no sensor id appears twice).
5. Layout: portrait single column of section cards. Landscape and wide screens: reuse `columnsFor` with a 340dp minimum so sections flow into two (or three) columns; the CPU card spans the full width in landscape only when there are fewer than 3 sections, otherwise it flows like the others; sections never split across columns. Large font safe (no fixed heights; rows wrap labels to two lines before ellipsising values, values never ellipsise).
6. Honest empty states: no sensors reported anywhere keeps today's copy for the sensors area ("No temperature or fan sensors reported.") shown inside the CPU card when it has no temperature, and sections with no data are hidden. Loading state and disconnected behaviour unchanged.
7. Keep the existing sparkline code and the `SystemFormat` helpers (byte, rate and uptime formatting) and their tests; add new formatting only where needed (e.g., `82.0 C` style temperature text must keep the existing degree format).
8. `docs/ui-review.md`: one short subsection describing the grouping rules and the temperature colours. No other docs.

9. **Essentials first, the rest under "Other sensors" (user addendum, overrides requirements 2 and 4 where they conflict).** Not every user can use most of the metrics, so the main view shows only what a typical user wants, and everything else stays available but out of the way:
   - Main view sections and what each shows: CPU = load percent with the sparkline and the primary temperature; GPU = load percent, VRAM used of total with a meter, and the primary temperature (section hidden if the host reports no GPU data at all); MEMORY = used of total with a meter and percent; STORAGE = one row per volume with used of total and a meter, and the hottest drive temperature in the section header when drive sensors exist; NETWORK = down and up rates. A slim footer line shows host name, operating system and uptime (uptime is useful to everyone).
   - Everything else goes into ONE card at the bottom titled `Other sensors` with the count (`Other sensors · 12`): all secondary temperatures (individual cores, RAM and Wi-Fi temperatures, extra drive sensors), fans (CPU, GPU and case), clocks, power draw, voltages, battery rails, ACPI and unclassified sensors. The card is collapsed by default, tapping the header toggles it (state kept with `rememberSaveable`, a small chevron drawn with `Canvas` lines, no icon dependency, `Role.Button`, `expanded` state semantics, 48dp target), and when expanded it lists the sensors in sub-groups labelled by hardware (CPU, GPU, Memory, Storage, Network, Cooling, Board and power) using the `classifySensor` result, each sub-group with its rows. The card is hidden when there are no secondary sensors.
   - `buildSections` therefore returns `SystemView(primary: List<SectionModel>, other: List<OtherGroup>, footer: HostFooter)`; the one-row-per-sensor invariant becomes: every sensor and disk appears exactly once across `primary` and `other` (test it with a snapshot of N sensors and M disks, and with a snapshot of a laptop that has only CPU temperature, memory, one disk and network, which must produce four primary cards, no `Other sensors` card, and no empty sections; and with a desktop snapshot that has 30 sensors, which must keep the primary cards compact and put the rest in `Other`).
   - The temperature colour rule still applies to the primary temperatures in section headers and to rows inside `Other sensors`.
   - Wide screens: primary cards flow into columns as in requirement 5; the `Other sensors` card spans the full width.

**Verify:** Android gate.

**Commit:** `android: system page grouped by hardware with temperatures in each section`

---

### Task 21: Remove all paired phones (user request)

**Why:** The Paired devices card only removes one phone at a time. With several phones paired the user wants one button to remove them all.

**Files:** `crates/host/src/devices.rs`, `crates/host/src/server.rs` (the `DeviceAdmin` handle), `crates/desktop/src/{host,devices_card,app}.rs` (and the left column file if Task 18 has already split it out), tests (`crates/host/tests/revocation_flow.rs`, unit tests next to the card), one sentence each in `docs/setup.md` and `docs/security.md`.

**Requirements:**
1. `DeviceStore::remove_all(&mut self) -> Result<Vec<String>, HostError>` removes every record, persists atomically exactly like `remove`, and returns the removed device ids (empty vector when there were none, not an error). Unit tests: none, one, several, persistence across reload, file stays valid JSON when empty.
2. `DeviceAdmin::remove_all_devices(&self) -> Result<usize, HostError>` calls `remove_all`, sends one revocation per removed id on the existing broadcast channel (the lag path already re-checks the store, so a burst larger than the channel capacity is still handled), and returns the count. Expose it as `HostRuntime::revoke_all_devices()` next to the single-device method.
3. Integration test (style of `revocation_flow.rs`): pair and authenticate two devices over the real TLS server, call `remove_all_devices`, assert both live connections close promptly (within a second) and a fresh authentication with either device key fails with the generic auth failure; also a test with zero devices (returns 0, no panic).
4. Paired devices card: when two or more phones are listed, show a quiet `Remove all` button in the card header (right aligned, same quiet style as the per-row `Remove`, danger colour on hover). Clicking turns the header action into an inline confirm: text `Remove all N phones?` with a danger-filled `Remove all` and a `Cancel` button; Escape also cancels; no modal. After it completes, the list refreshes and a transient line `Removed N phones` (singular `Removed 1 phone`) shows for a few seconds, using the same mechanism as the single removal note. Errors show inline in the warning colour and leave the list unchanged. Keep the per-row `Remove` as is; opening one confirm closes the other. With one phone the header button is hidden (the row's own `Remove` is enough).
5. The pure state machine for the card (idle, confirming a row, confirming all, transient note) lives in `devices_card.rs` with unit tests covering every transition, including that confirming a row cancels a pending confirm-all and vice versa, and that the count text pluralises correctly.
6. Copy: plain, no exclamation marks, no em dashes. Docs: add one sentence to `docs/setup.md` (the window can remove one phone or all of them) and one to `docs/security.md` (removing all phones closes their live connections and requires re-pairing; lost-phone procedure can use it).

**Verify:** Rust gate with both Windows checks.

**Commit:** `desktop: remove all paired phones`

---

### Task 22a: Media page, protocol and host core (user request)

**Why:** The user wants a Media page on the phone that shows what is playing on the PC (title, artist, album art, progress, which app) and controls it (play, pause, next, previous, seek, shuffle, repeat, volume, mute). Netflix, YouTube and Spotify are the examples. The PC side does not integrate with each service. It reads the operating system's media session, which Spotify's app and every mainstream browser publish for whatever page is playing (YouTube, Netflix and others set their own title and artwork, quality varies by site). This task builds the platform-neutral half: protocol additions, the media service, a simulated backend for `--dev`, routing and tests. Task 22b (Linux backend), 22c (Windows backend) and 22d (Android) follow.

**Rulings that bind 22a to 22d (the controller made them; do not revisit):**
- Additive protocol change inside wire version 1: new messages, new enum values and new oneof members only, no renumbering, no removal. Older phones and hosts ignore what they do not know. Update `docs/protocol.md` in the same task (required by AGENTS.md).
- No new scope. The media stream, now-playing state and artwork require `SYSTEM_READ`. Media controls (all actions, including volume and mute) require `INPUT_CONTROL`. Existing paired phones keep working without re-pairing.
- Artwork is not embedded in the stream. The snapshot carries an `artwork_id` (a short hash string); the phone asks for the bytes once per id with a unary request and caches them.
- Media is a stream that only polls the operating system while at least one phone watches it, like usage (reuse the watcher guard pattern from `UsageService`).
- New dependencies are limited to what Task 22b and 22c state. 22a adds none.

**Files:** `protocol/deck/v1/deck.proto`, `crates/protocol` (regenerates), new `crates/host/src/media/{mod,service,mock}.rs` (and `artwork.rs` for the shared artwork fetch and validation helpers used by 22b and 22c), `crates/host/src/{router,server,lib,main}.rs`, `crates/desktop/src/host.rs` (wire the service the same way system and usage are wired), tests `crates/host/tests/media_service.rs` and additions to `router_flow.rs`, `crates/protocol/tests/roundtrip.rs`, `docs/protocol.md`.

**Requirements:**
1. Proto additions (field numbers shown are binding): `enum PlaybackState { PLAYBACK_STATE_UNSPECIFIED = 0; PLAYBACK_STATE_PLAYING = 1; PLAYBACK_STATE_PAUSED = 2; PLAYBACK_STATE_STOPPED = 3; }`, `enum RepeatMode { REPEAT_MODE_UNSPECIFIED = 0; REPEAT_MODE_OFF = 1; REPEAT_MODE_TRACK = 2; REPEAT_MODE_ALL = 3; }`, `message MediaPlayer { string id = 1; string name = 2; PlaybackState state = 3; }`, `message MediaSnapshot { uint64 timestamp_ms = 1; bool available = 2; string unavailable_reason = 3; repeated MediaPlayer players = 4; string active_player_id = 5; string title = 6; string artist = 7; string album = 8; string artwork_id = 9; PlaybackState state = 10; uint64 position_ms = 11; uint64 duration_ms = 12; uint64 position_updated_at_ms = 13; bool can_control = 14; bool can_seek = 15; bool can_next = 16; bool can_previous = 17; bool can_shuffle = 18; bool can_repeat = 19; bool shuffle = 20; RepeatMode repeat = 21; optional double volume = 22; optional bool muted = 23; }` (`volume` is the system output volume 0.0 to 1.0 when the host can read it; `position_ms` is the position at `position_updated_at_ms` so the phone can extrapolate while playing; duration 0 means unknown, for live streams), `enum MediaAction { MEDIA_ACTION_UNSPECIFIED = 0; MEDIA_ACTION_PLAY = 1; MEDIA_ACTION_PAUSE = 2; MEDIA_ACTION_PLAY_PAUSE = 3; MEDIA_ACTION_STOP = 4; MEDIA_ACTION_NEXT = 5; MEDIA_ACTION_PREVIOUS = 6; MEDIA_ACTION_SEEK_BY = 7; MEDIA_ACTION_SEEK_TO = 8; MEDIA_ACTION_SET_SHUFFLE = 9; MEDIA_ACTION_SET_REPEAT = 10; MEDIA_ACTION_SET_VOLUME = 11; MEDIA_ACTION_SET_MUTE = 12; MEDIA_ACTION_SELECT_PLAYER = 13; }`, `message MediaControlRequest { MediaAction action = 1; string player_id = 2; int64 seek_offset_ms = 3; uint64 position_ms = 4; bool flag = 5; RepeatMode repeat = 6; double volume = 7; }` (`flag` carries shuffle on/off and mute on/off), `message GetMediaArtworkRequest { string artwork_id = 1; }`, `message MediaArtwork { string artwork_id = 1; string mime_type = 2; bytes data = 3; }`. Enum `Stream` gains `STREAM_MEDIA = 4`. `Request.body` gains `MediaControlRequest media_control = 15; GetMediaArtworkRequest get_media_artwork = 16;`. `Response.result` gains `MediaArtwork media_artwork = 13;`. `Event.body` gains `MediaSnapshot media = 4;`.
2. Host core in `media/mod.rs`: `#[async_trait] pub trait MediaBackend: Send + Sync { async fn snapshot(&self) -> MediaSnapshotData; async fn control(&self, request: MediaCommand) -> Result<(), MediaError>; async fn artwork(&self, artwork_id: &str) -> Result<Artwork, MediaError>; }` using plain Rust structs mirroring the proto (conversion functions to and from the prost types with tests). `MediaError` variants: `Unsupported` (this backend cannot do that action), `NotFound` (unknown player or artwork id), `InvalidArgument`, `Unavailable(String)`; mapped by the router to `INVALID_ARGUMENT`, `NOT_FOUND`, `INTERNAL` with short fixed messages (never raw OS errors).
3. `MediaService` (`service.rs`): constructed with an `Arc<dyn MediaBackend>`; a task samples `backend.snapshot()` once per second only while the watcher count is above zero (same RAII `WatcherGuard` approach as usage; reuse or generalise the existing guard type instead of copying it if that is clean), publishes on a `tokio::sync::watch` channel with latest-value semantics (a stale snapshot never replaces a newer one), emits an immediate snapshot when the first watcher arrives, and re-samples right after a successful control call so the phone sees the change within about 300 ms. `control` and `artwork` forward to the backend. Artwork bytes are cached by id (LRU of 8 entries, each at most 1 MiB) so repeated requests do not refetch.
4. `artwork.rs` shared helpers (used by the backends): `fn artwork_id(source: &str) -> String` (first 16 hex chars of SHA-256 of the source string or bytes), `async fn load_artwork_url(url: &str) -> Result<Artwork, MediaError>` that accepts only `file://` URLs whose canonical path is inside one of the allowed roots (the system temp directory, `$XDG_CACHE_HOME` or `~/.cache`, `~/.local/share`, `$XDG_RUNTIME_DIR`; reject anything else and any path containing `..` after canonicalisation) and `https://` URLs fetched with the shared `reqwest` client (no redirects, 5 s timeout, `Accept: image/*`, abort when the body passes 1 MiB or the response is not `image/png`, `image/jpeg`, `image/webp` or `image/gif`); `http://` is rejected; the MIME type is sniffed from the first bytes (PNG, JPEG, WebP, GIF magic) and a mismatch with the declared type is rejected; empty or oversized data is an error. Unit tests for the id function, the sniffing, path allow-list (accepted and rejected examples including a symlink escape if feasible), size cap, scheme rules (use a local fixture file and a fake HTTP server or inject a fetcher trait; never touch the real internet).
5. `MockMediaBackend` for `--dev` and tests: a scripted two-player scenario with deterministic data (a track that advances position by wall time, play/pause/next/previous switch tracks among three fake tracks, seek works, shuffle and repeat toggle, volume and mute change, `SELECT_PLAYER` switches between "Spotify (simulated)" and "Browser (simulated)", a tiny generated PNG as artwork). Wire it in dev mode in `main.rs` and `crates/desktop/src/host.rs`.
6. Router: `Stream::Media` maps to `Scope::SystemRead` in the existing stream-scope function; `Watch`, `Unwatch` and the forwarder behave exactly like the other streams (current state first, duplicate watch replaces, stale never overwrites, one watcher guard per connection while watching media); `MediaControlRequest` requires `INPUT_CONTROL` and returns `Ack` after the backend call; validate arguments (`SEEK_TO` needs a position, `SET_VOLUME` volume finite and clamped to 0..1, `SELECT_PLAYER` needs a known player id, unspecified action is `INVALID_ARGUMENT`); `GetMediaArtworkRequest` requires `SYSTEM_READ` and returns `MediaArtwork` or `NOT_FOUND`. A rate guard of at most 20 control requests per second per connection (drop excess with `RATE_LIMITED`; volume slider drags will send many).
7. Real-mode wiring: until 22b and 22c land, real mode uses an `UnsupportedMediaBackend` that reports `available = false` with the reason `Media control is not set up on this PC yet.` so the stream works end to end and the phone shows an honest state. 22b and 22c replace it per platform.
8. Tests: proto round trip for every new message; backend conversion tests; service tests with `tokio::time::pause` (no sampling without a watcher, immediate first snapshot, once per second afterwards, re-sample after control, stale-never-overwrites); artwork cache; router integration over the real TLS server (follow `router_flow.rs`): watch media yields the current snapshot, a phone without `SYSTEM_READ` is denied the stream and artwork, a phone without `INPUT_CONTROL` is denied control, valid control actions reach the mock, invalid arguments rejected, artwork fetched by id and `NOT_FOUND` for an unknown id, rate guard.
9. `docs/protocol.md`: document the new stream, snapshot fields (including the position extrapolation rule), actions, the artwork flow and size limit, the scope mapping, the rate guard, and that these additions are backward compatible within version 1.

**Verify:** Rust gate with both Windows checks, plus `./scripts/build-linux-portable.sh --no-smoke --no-appimage` (the Android project regenerates its protobuf classes from the same proto, so also run the Android gate to prove the Android build still compiles with the new proto).

**Commit:** `media: protocol, service and simulated backend`

---

### Task 22b: Media page, Linux backend (MPRIS and system volume)

**Files:** new `crates/host/src/media/linux.rs`, `crates/host/Cargo.toml`, `crates/host/src/{main,lib}.rs` and `crates/desktop/src/host.rs` (select the backend), tests, `docs/setup.md` (a short Linux media section).

**Rulings:** the single new dependency allowed in 22b is `zbus` (pure Rust D-Bus, only for `cfg(target_os = "linux")`, use the tokio runtime feature with `default-features = false`; no libdbus C library may be linked, the Debian 11 portable build must keep its glibc ceiling and add no new shared library requirement). Review the `Cargo.lock` diff afterwards and report every existing package whose version changed; try to keep existing ones pinned. System volume uses command line tools through argv arrays with no shell: `wpctl` when present (`wpctl get-volume @DEFAULT_AUDIO_SINK@`, `wpctl set-volume @DEFAULT_AUDIO_SINK@ <0.00-1.00>`, `wpctl set-mute @DEFAULT_AUDIO_SINK@ 1|0`), otherwise `pactl` (`pactl get-sink-volume @DEFAULT_SINK@`, `pactl get-sink-mute @DEFAULT_SINK@`, `pactl set-sink-volume @DEFAULT_SINK@ N%`, `pactl set-sink-mute @DEFAULT_SINK@ 1|0`), otherwise volume and mute are reported as unknown (`volume` and `muted` absent) and `SET_VOLUME` and `SET_MUTE` fall back to the media keys `volume_up`, `volume_down`, `mute` through the existing `InputController`.

**Requirements:**
1. `LinuxMediaBackend` talks to the user session bus (`DBUS_SESSION_BUS_ADDRESS` or the default `unix:path=$XDG_RUNTIME_DIR/bus`). If the bus cannot be reached the snapshot is `available = false` with `Media control needs a desktop session. Start Deck Host from your desktop.`; if the bus works but no player is running it is `available = true` with no players and empty title (the phone shows "Nothing playing").
2. Players: list bus names starting `org.mpris.MediaPlayer2.` (via `org.freedesktop.DBus.ListNames`, refresh each sample), read per player `org.mpris.MediaPlayer2.Player` properties `PlaybackStatus`, `Metadata` (`xesam:title`, `xesam:artist` as string array joined with `, `, `xesam:album`, `mpris:artUrl`, `mpris:length` in microseconds, `mpris:trackid`), `Position` (microseconds), `Shuffle`, `LoopStatus` (`None`, `Track`, `Playlist`), `CanControl`, `CanSeek`, `CanGoNext`, `CanGoPrevious`, `CanPlay`, `CanPause`, and `org.mpris.MediaPlayer2` `Identity` for the display name (fall back to the bus name suffix without the instance part). Tolerate missing properties (many browsers omit some) and Position reads that fail. The `id` of a player is the full bus name.
3. Active player rule: the player the user selected through `SELECT_PLAYER` while it still exists; otherwise a player that is `Playing` (the one that started playing most recently if several, track the order of state changes between samples), otherwise the most recently active, otherwise the first by name. Selection is remembered in memory only and cleared when that player disappears.
4. Control mapping: `PLAY`, `PAUSE`, `PLAY_PAUSE`, `STOP`, `NEXT`, `PREVIOUS` map to the MPRIS methods; `SEEK_BY` uses `Seek(offset_us)`; `SEEK_TO` uses `SetPosition(trackid, position_us)` with the current trackid (fall back to `Seek` with a computed offset when the trackid is `/org/mpris/MediaPlayer2/TrackList/NoTrack` or missing); `SET_SHUFFLE` and `SET_REPEAT` set the properties (map the enum); `SET_VOLUME` and `SET_MUTE` act on the system output through the tools above; `SELECT_PLAYER` changes the selection. Actions the player does not allow (the `Can*` flag is false) return `Unsupported` before calling D-Bus.
5. Artwork through the shared helpers from 22a (`mpris:artUrl` may be `file://`, `https://` or `data:` is rejected). Spotify's `open.spotify.com` image URLs and browser temp files must work; use the `artwork_id` of the URL string so unchanged art is not refetched.
6. Tests that do not need a bus: a pure parser module that turns the D-Bus property maps (represent them as `HashMap<String, OwnedValue>` or your own small enum so tests can build them) into `MediaSnapshotData`; table tests with real-looking Spotify, Firefox (YouTube) and Chromium (Netflix) metadata fixtures stored under `crates/host/tests/fixtures/mpris/*.json` (write plausible fixtures yourself: Spotify has `mpris:artUrl` https and `xesam:artist` array; Firefox has `mpris:artUrl` as `file:///tmp/firefox_..` and no `mpris:length` sometimes; Chromium has length and no album), the active-player selection rule, volume tool output parsing for `wpctl` (`Volume: 0.45` and `Volume: 0.45 [MUTED]`) and `pactl` (`Volume: front-left: 29490 /  45% / -20.00 dB, ...` and `Mute: yes`), and the fallback to media keys with a fake `InputController`. Do not run `wpctl`, `pactl` or touch the real session bus in tests. One `#[ignore]`d test may document a manual check against a real bus.
7. Selection: in real mode on Linux build `LinuxMediaBackend`; if construction fails log at warn level and use `UnsupportedMediaBackend` with the reason from requirement 1.
8. `docs/setup.md`: short Linux section: it works with players that publish MPRIS (Spotify, Firefox, Chromium and Chrome, VLC, mpv with the mpris script, most others), volume needs PipeWire (`wpctl`) or PulseAudio (`pactl`), and the host must run inside the user's desktop session.

**Verify:** Rust gate with both Windows checks; Debian 11 portable build (`./scripts/build-linux-portable.sh --no-smoke --no-appimage`) with its glibc ceiling check; then in a Docker container with a session bus (`dbus-run-session`) and a tiny fake MPRIS player written in Python (`dbus` is not required on the host: install `python3-dbus` or `python3-gi` inside the container, or write the fake player with `dbus-next`/`jeepney` installed with pip inside the container) run the real backend once against it and report the resulting snapshot and a control call; keep that script under `packaging/verify/` as `mpris-fake-player.py` plus a runner script, and make sure nothing touches the host's real session bus or audio.

**Commit:** `media: Linux backend with MPRIS and system volume`

---

### Task 22c: Media page, Windows backend (Windows media sessions and volume)

**Files:** new `crates/host/src/media/windows.rs`, `crates/host/Cargo.toml` (feature flags of the existing `windows` crate only, no new crate), selection code in `main.rs` and `crates/desktop/src/host.rs`, tests for the pure parts, `docs/setup.md` (short Windows media section).

**Requirements:**
1. `WindowsMediaBackend` uses `Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager` (request it asynchronously, `GetSessions`, `GetCurrentSession`), reading per session: `SourceAppUserModelId` (display name: map known ids such as `Spotify.exe`, `chrome.exe`, `msedge.exe`, `firefox.exe`, `brave.exe`, `vlc.exe`, `Microsoft.ZuneMusic` to Spotify, Chrome, Edge, Firefox, Brave, VLC, Media Player, otherwise the id without `.exe` with the first letter capitalised), `TryGetMediaPropertiesAsync` (title, artist, album title), `GetPlaybackInfo` (status, controls enabled flags, shuffle, repeat mode), `GetTimelineProperties` (position, end time, last updated time; treat a zero end time as unknown duration), thumbnail stream via `Thumbnail().OpenReadAsync()` read into bytes with `DataReader` (cap 1 MiB; its id is a hash of the bytes plus the title). Controls via `TryPlayAsync`, `TryPauseAsync`, `TryTogglePlayPauseAsync`, `TryStopAsync`, `TrySkipNextAsync`, `TrySkipPreviousAsync`, `TryChangePlaybackPositionAsync` (100 ns ticks), `TryChangeShuffleActiveAsync`, `TryChangeAutoRepeatModeAsync`.
2. System volume and mute through Core Audio (`IMMDeviceEnumerator` default render endpoint, `IAudioEndpointVolume::GetMasterVolumeLevelScalar`, `SetMasterVolumeLevelScalar`, `GetMute`, `SetMute`) with COM initialised on a dedicated thread that owns the objects (the backend talks to it over a channel) so the async runtime threads never initialise COM. On any failure `volume` and `muted` are absent and `SET_VOLUME` and `SET_MUTE` fall back to the media keys through the existing input controller.
3. Same active player rule as Linux (selected, else playing, else current session, else first). The same artwork cache and id approach (bytes come from the session thumbnail, not from a URL).
4. All Windows API access lives behind a small internal trait so that the mapping, the display-name mapping, the active-player rule, the tick conversions, and the artwork id can be unit tested on Linux with fakes (put those pure parts in `media/windows_model.rs` compiled on every platform with the Windows-only code behind `cfg(windows)`). Enable the needed `windows` crate features (for example `Media_Control`, `Foundation`, `Foundation_Collections`, `Storage_Streams`, `Win32_Media_Audio`, `Win32_Media_Audio_Endpoints`, `Win32_System_Com`) and confirm `cargo check --target x86_64-pc-windows-gnu` for host and desktop; report the `Cargo.lock` diff (additions only expected; report any existing version that changed).
5. If the media manager cannot be created (old Windows, policy) the snapshot is `available = false` with `Windows media sessions are not available on this PC.`; no active session gives `available = true` with no players.
6. Honesty: there is no Windows machine here, so this backend can only be type-checked and its pure logic unit tested. Say so in the report and in `docs/setup.md` (list it under unverified in the docs task later; here just do not claim otherwise). Add the manual Windows checks to a new section in `docs/smoke-test.md` (Spotify, a Chrome YouTube tab, a Netflix tab in Edge: title, artwork, play, pause, seek, next, volume, mute).
7. `docs/setup.md`: short Windows section (works with anything that shows up in the Windows media overlay).

**Verify:** Rust gate with both Windows checks, Debian 11 portable build ceiling check still passes (the Windows code is not compiled there).

**Commit:** `media: Windows backend with media sessions and Core Audio volume`

---

### Task 22d: Media page on the phone

**Files:** Android only: `core/control/{DeckController,DeckState}.kt` (stream plumbing, artwork cache, control calls), `core/net/DeckConnection.kt` if needed for new request types, `core/pages/{PageConfig,PageConfigOps,PageConfigStore}.kt` (new page type and migration), `ui/DeckHome.kt`, new `ui/pages/media/{MediaPage,MediaFormat,MediaControls}.kt`, new vector icons `ic_tab_media.xml` plus drawn control icons, `ui/shell/PageIcons.kt`, `ui/settings/PagesSheet.kt` (label and description for the new page), tests.

**Requirements:**
1. Page type `MEDIA` (title `Media`, description `Now playing and controls`) added to `PageType`, the default page list (placed after Macros, visible) and a one-time migration: pages stored before this task do not contain it; on load, if the stored list has no MEDIA page and the migration flag (a boolean key `media_page_added` in the same DataStore) is false, insert a visible Media page after Macros (or after the first page if there is no Macros) and set the flag, so a user who later hides or removes it is not overridden. Pure functions with tests (list without media, with media, flag already set, empty list, custom ordering).
2. Streams: `streamsFor(MEDIA) = setOf(STREAM_MEDIA)`; `DeckState` gains `media: MediaSnapshot?`; the controller handles `Event.media` with latest-value semantics like system, and exposes `fun mediaControl(request)` (fire-and-forget with a snackbar notice only for errors other than `PERMISSION_DENIED`, which shows `This phone is not allowed to control media. Re-pair it from the PC if you need that.`) and `suspend fun mediaArtwork(artworkId: String): ByteArray?` with an in-memory LRU of 8 decoded `ImageBitmap`s or byte arrays keyed by id; the page requests artwork when `artwork_id` changes, shows a neutral placeholder tile while loading or if the request fails, and never blocks the controls. All control requests carry `player_id = active_player_id`.
3. Page UI (portrait): a square artwork tile (rounded 22dp, hairline border, falls back to a tile with a music glyph on `DeckSurfaceRaised`), then title (titleLarge, up to 2 lines), artist and album (muted, one line each, ellipsis), then a scrubber: a thin custom seek bar (lime fill, cream thumb only while dragging, 48dp tall touch target, current and total time in Mono, total shows `Live` when duration is 0 and the bar is not interactive). The position extrapolates locally while playing (`position_ms + (now - position_updated_at_ms)`, clamped to the duration, refreshed by each snapshot; pure function with tests). Dragging sends `SEEK_TO` on release only (preview the position while dragging). Then the main control row: previous, a large lime play/pause button (64dp circle, ink glyph), next; below it a secondary row: back 10 s and forward 10 s (`SEEK_BY` -10000 and 10000, disabled when `can_seek` is false), shuffle and repeat toggles (lime when on; repeat cycles off, all, track; hidden when the player cannot do them). Then the volume row: a mute button that reflects `muted` and a slider (0 to 100 percent, shows `42%` in Mono) that sends `SET_VOLUME` while dragging at most every 80 ms and a final value on release; when `volume` is absent (host cannot read it) show two buttons `Vol -` and `Vol +` that send `SET_VOLUME` with the nearest 0.05 step is not possible, so instead send the existing keyboard `volume_down` and `volume_up` key chords. Disabled states follow the capability flags and the connection state, with the same press feedback as other controls. Optimistic UI: play/pause and mute update instantly and reconcile with the next snapshot.
4. Players: when `players.size > 1`, show a horizontally scrolling chip row above the artwork with each player's name and a small state dot; tapping a chip sends `SELECT_PLAYER`. The active chip is lime-outlined.
5. Landscape and wide: artwork on the left (height-fit square), everything else on the right in a column; the scrubber and controls always visible without scrolling at 360dp height (use the compact variants: 56dp play button, 40dp secondary buttons, hide album when height is under 400dp).
6. States: loading (no snapshot yet): skeleton text `Looking for media on this PC`; `available = false`: an `EmptyState` with the host's `unavailable_reason`; available but no player or empty title and `players` empty: `Nothing playing` with the muted line `Start music or a video on this PC and it shows up here.`; player present but stopped: show the last known track dimmed with a play button. Offline banner as other pages.
7. Icons: draw with vector drawables (24dp, same outline style as the tab icons, or filled for play/pause/next/previous which are conventional filled glyphs): `ic_media_play`, `ic_media_pause`, `ic_media_next`, `ic_media_previous`, `ic_media_replay_10`, `ic_media_forward_10`, `ic_media_shuffle`, `ic_media_repeat`, `ic_media_repeat_one`, `ic_media_volume`, `ic_media_volume_off`, `ic_media_music` (note glyph for the placeholder) and the tab icon `ic_tab_media` (a rounded square containing a play triangle, matching the other tab icons). Add `MEDIA` to the `pageIconRes` mapping and its test.
8. The Keyboard page keeps its MEDIA key group (still useful as plain keys).
9. Tests (pure and controller): position extrapolation, time formatting (`3:07`, `1:02:03`, live), the migration, the seek-bar fraction math, repeat cycling, the volume throttle logic, controller handling of media events (latest wins, artwork cache hit and miss, permission denied notice) with the existing fake transport, and `streamsFor`.
10. `docs/ui-review.md`: one short subsection about the Media page.

**Verify:** Android gate.

**Commit:** `android: media page with now playing and controls`

---

### Task 23: Media documentation

**Files:** `README.md`, `docs/{setup,security,smoke-test,development,compatibility}.md`.

**Requirements:** document the Media feature accurately: what it shows and controls, that it reads the operating system media session (Linux MPRIS, Windows media sessions) and therefore works with Spotify, YouTube and Netflix tabs in mainstream browsers and most players but metadata and artwork quality depend on what each site publishes, scope mapping (`SYSTEM_READ` to see, `INPUT_CONTROL` to control) and why no new scope was added, the artwork fetch rules in `docs/security.md` (file roots allow-list, https only, no redirects, 1 MiB cap, MIME sniffing, the host fetches an image URL that a local player supplied), new dependencies (`zbus` on Linux and the extra `windows` crate features, with the `Cargo.lock` facts reported by 22b and 22c), the volume tools (`wpctl`, `pactl`) and fallbacks, the media key fallback, what was verified (unit and integration tests, the Linux backend against a fake MPRIS player in a container) and what was not (real Spotify, real browsers, real Netflix and YouTube sessions, anything on real Windows, the phone UI on a real device unless the controller's report says otherwise), and add the manual checks to `docs/smoke-test.md`. No marketing language, no em dashes, no store language. Run `./scripts/check.sh` at the end.

**Commit:** `docs: document the media page`

---

### Task 24: System page, one Disk space card with a volumes drop-down, CPU and GPU side by side in landscape (user request)

**Why:** After Task 20 the Storage card still shows one row per merged volume plus its note ("/ +6 more mounts"), and in landscape the CPU card takes the whole first row. The user wants the volumes consolidated into one Disk space summary with the detail behind a drop-down, and CPU and GPU sharing a row in landscape.

**Files:** `ui/pages/system/{SystemSections,SystemSectionCards,SystemPage}.kt`, `SystemSectionsTest.kt`, `docs/ui-review.md` (update the System subsection). Android only.

**Requirements:**
1. Storage becomes a card titled `Disk space` (micro label), with the hottest drive temperature in the header as now. Body: ONE summary: used of total across the primary (distinct, real) volumes after the Task 20 merge and hide rules (sum their `used` and `total`), a large percent figure (same style as the Memory card), the line `218.6 GiB of 476.4 GiB used`, and one meter with the existing thresholds (lime, amber from 85 percent, red from 95 percent). A pure function `diskSummary(volumeView): DiskSummary(usedBytes, totalBytes, percent, volumeCount, mountCount)` with tests (one volume, several distinct volumes summed, merged mounts counted once, none).
2. Under the summary, a drop-down row `Volumes` with the count (`Volumes · 3`; count = primary volumes plus hidden and merged-away mounts) and a Canvas chevron, collapsed by default, `rememberSaveable`, 48dp `Role.Button` target, `stateDescription` expanded or collapsed, same visual pattern as the `Other sensors` header. When expanded it lists, first, each primary volume as a row (mount path with the `+N more mounts` note, used of total, meter) and then a muted `Also mounted` sub-heading with the hidden and merged-away mounts (mount path left, used of total right, no meters). The row is hidden when there is only one primary volume and nothing else is mounted.
3. Remove the `Other volumes` sub-group from the `Other sensors` card (the same data now lives in the drop-down), and drop those rows from its count. Keep the one-item-exactly-once invariant test (every disk appears exactly once across the summary rows, the drop-down rows and `Other sensors`), updated to the new places, and re-run it on the real ten-mount list from Task 20.
4. Landscape and wide layouts: CPU and GPU sit side by side in the first row, each taking half the width (so the CPU card no longer spans the full row). Replace `cpuSpansFullWidth` with a pure `primarySpans(sections: List<HardwareSection>, columns: Int): List<Int>` (span per section) with these rules: with 1 column everything spans 1; with 2 or more columns CPU and GPU are placed first and adjacent when both exist, with the remaining sections (Memory, Disk space, Network) flowing in order after them; when there is no GPU CPU spans the full row in landscape only if fewer than 3 primary sections exist, otherwise it takes one cell. The `Other sensors` card and the footer keep spanning the full width. Test the rules for columns 1, 2 and 3 with and without GPU. The compact CPU sparkline must fit a half-width card (it already uses fixed dp heights).
5. Portrait behaviour unchanged except the Disk space card.

**Verify:** Android gate.

**Commit:** `android: disk space summary with volumes drop-down and CPU beside GPU in landscape`

---

### Task 25: Quiet buttons you can actually see (user request, Android)

**Why:** The quiet (low emphasis) buttons and text actions (`Refresh`, `Refresh all`, `Check again`, `Cancel`, `Forget`, `Details`, `Paste pairing link`, header actions) are too faint against the dark surfaces.

**Files:** `ui/components/DeckComponents.kt` (`DeckQuietButton`, `DeckMiniButton`, secondary controls, `Modifier.pressScale` unchanged), `ui/theme/Color.kt` (new `DeckOutline` token), every call site that renders a text-only action (`ui/pages/usage/UsagePage.kt`, `ui/pages/macros/*`, `ui/pairing/*`, `ui/shell/DeckShell.kt` for the current `Pages` action, `ui/DeckHome.kt` dialogs, `ui/settings/PagesSheet.kt`), `ContrastTest.kt`.

**Requirements:**
1. New token `DeckOutline` = cream (`DeckText`) at 34 percent alpha over the surface (opaque equivalent where an opaque colour is needed). Non-text contrast rule: the outline must reach at least 3:1 against `DeckBackground`, `DeckSurface` and `DeckSurfaceRaised` (add these assertions to `ContrastTest`; adjust the alpha upward if a pair fails and say so in the report).
2. One visual language for low emphasis actions (replace the faint text-only look): minimum 44dp height and 48dp touch target, 12dp corner radius (`DeckShapes.key`), 1dp `DeckOutline` border, `DeckSurfaceRaised` fill, label in `DeckText` at labelLarge Medium weight; pressed state fills `DeckSurfaceHighest` and scales 0.97 as today. Accent variant for actions that are the natural next step (`Refresh`, `Check again`, `Open pages`-style): same shape, border and label in `DeckPrimary` (border at 55 percent alpha), label contrast at least 4.5 against the fill. Danger variant (`Forget`, `Remove`): border and label in `DeckDanger`. Disabled: label at 45 percent alpha, border at 50 percent of its normal alpha, not clickable, no press scale.
3. Compact variant for dense rows (inside cards, rows of Up and Down, `Details` in the macro run strip): 36dp visual height with a 48dp touch target via padding or `minimumInteractiveComponentSize`, same colours.
4. Replace every text-only action listed above with the right variant; keep their labels, semantics (`Role.Button`), enabled logic and the refresh lock countdown text (`Wait 42s` shows in the same button, label width must not jump: use a minimum width of the longest label). Do not change behaviour.
5. `docs/ui-review.md`: one short subsection that names the variants and the contrast rule.

**Verify:** Android gate.

**Commit:** `android: visible quiet buttons with outline and contrast tokens`

---

### Task 26: Header with page name and settings gear, one Settings sheet, compact draggable page rows, no custom pages (user request, Android)

**Why:** The top left shows the app and host name, which is wasted space; the top right says `Pages`; settings are split between a pages sheet and nowhere. The page rows are tall, and users can add pages, which adds complexity the user does not want for now.

**Files:** `ui/shell/DeckShell.kt`, `ui/DeckHome.kt`, `ui/settings/PagesSheet.kt` (becomes `SettingsSheet.kt`; rename the file and class), new `ui/settings/PageRows.kt` (draggable list) and `ui/settings/ReorderMath.kt` (pure), `core/pages/{PageConfig,PageConfigOps,PageConfigStore}.kt`, new drawable `ic_settings.xml` and `ic_drag_handle.xml`, `ui/pages/macros/MacrosPage.kt` (remove the group-page entry points only), tests, short update of `docs/ui-review.md`.

**Requirements:**
1. Header (portrait, one row, 56dp): left, the title of the ACTIVE page (for example `System`, `Macros`) in the display style (titleLarge, one line, ellipsis), no app name and no host name. Right: the connection status (dot plus label, RTT in Mono when ready, as today but compact; the label may shorten to `Connected`, `Reconnecting`, `Offline` to fit 360dp) then the settings gear as a 48dp outlined icon button (the Task 25 quiet outline style, circular or 12dp rounded) with `contentDescription = "Settings"`. Landscape: the same content in the 36dp (28dp compact height) status strip on the content side; the rail no longer has a `Pages` item (rail keeps only the page icons).
2. Gear icon: a recognisable 24dp outline gear (ring with 8 rounded teeth and a small centre circle, 1.75 stroke, round joins, same style as the tab icons). Generate its path data with a small Python script using `math` (so the teeth are symmetric), keep the script at `scripts/gen-gear-icon.py`, rasterise the result with ImageMagick or any available renderer to a PNG and look at it yourself with the Read tool before committing. `ic_drag_handle.xml`: a 2 by 3 grid of dots (6 dots).
3. Settings sheet (`ModalBottomSheet`, same styling as today, scrollable) with these sections in this order, each a micro-label heading:
   - Title row: `Settings`, then a muted line with the PC name and connection state (this is where the host name now lives).
   - `PAGES`: compact reorderable rows (requirement 4) and a quiet `Reset layout` button at the end (restores default order and visibility).
   - `CONTROLS`: `Mouse pointer speed` slider (rename from `Pointer speed`; keep range, step and the `1.0x` value readout), `Natural scroll`, `Haptic feedback`, `Keep screen on while Deck is open` switches, each as a compact two-line row with its caption (rows no taller than needed; caption muted bodySmall).
   - `THIS PC`: PC name, `Forget this PC` danger quiet button with the existing confirmation dialog.
   - A theme section is added by the next task; leave an obvious place.
   - Footer: `Deck` and the version name in muted Mono (read `versionName` from `PackageManager`).
4. Page rows: height 52dp. Layout: drag handle (6-dot icon, 48dp wide touch target) at the left, the page's tab icon (24dp, muted, lime when visible and selected is not needed here), page title (bodyLarge, one line), flexible space, visibility `Switch` at the right. No description text, no Up or Down buttons in the row, hairline dividers between rows inside one rounded inset (16dp radius, `DeckSurface` fill). Hidden pages show dimmed (60 percent alpha title and icon).
   - Reordering: drag by the handle (immediate) or long press anywhere on the row; the row lifts (scale 1.03, 8dp shadow via `graphicsLayer`, `zIndex`), follows the finger vertically, the other rows slide to make room with a critically damped spring (`spring(dampingRatio = 1f, stiffness = 400f)`), and the new order is committed on release (single `PageConfigStore.save`). A light haptic tick on every slot change when haptics are enabled. Release animates to the slot. The sheet itself must not scroll while a drag is in progress (consume the drag on the handle's `pointerInput`; do not nest a lazy list in the sheet, use a plain `Column` with fixed-height rows so the maths is exact). Reduced motion (`Settings.Global.ANIMATOR_DURATION_SCALE == 0`) removes the springs and the lift scale.
   - Accessibility: each row exposes `customActions` `Move up` and `Move down` (and announces the new position), the handle has `contentDescription = "Reorder <title>"`, the switch is labelled with the page title, and the minimum-one-visible-page rule disables the switch of the last visible page.
   - Pure maths in `ReorderMath.kt` with tests: `moveItem(list, from, to)`, `targetIndex(startIndex, dragOffsetPx, rowHeightPx, count)` (clamped, rounds to the nearest slot), and the slot offset of every row while dragging (rows between start and target shift by one row height).
5. Remove the custom page feature everywhere: delete the `Add macro page` form, the per-page remove button, `PageConfigOps.add/remove` and their tests, and the macro group page rendering path in `DeckHome` (`PageType.MACRO_GROUP`). Stored layouts may still contain `MACRO_GROUP` entries: drop them silently on load (the enum value may remain only if the JSON decoder needs it; add a test that a stored list containing group pages loads without them and without losing the order of the others). The Macros page keeps its group headers inside the grid (that is not the same feature).
6. Defaults and migration unchanged otherwise (visible pages, one visible minimum, the stored layout persists).
7. Tests: reorder maths, `moveItem`, group-page removal on load, the minimum-visible rule, header title selection (a pure function from active page to title and from connection state to the short status label), plus keeping the old `PageConfigOpsTest` cases that still apply. Update `docs/ui-review.md` (header, settings sheet, page rows) in place of the old pages sheet text.

**Verify:** Android gate.

**Commit:** `android: page title header, settings sheet with draggable compact page rows`

---

### Task 27: Colour themes on the phone (user request, Android)

**Why:** Let people choose a colour theme. No light mode and no separate dark mode: all themes are dark; each theme is a full palette (background, surfaces, text, accent). Include well known themes.

**Files:** `ui/theme/{Color,Theme,Palettes}.kt` (new `Palettes.kt`), `core/settings/InputSettings.kt` and its store (add `themeId`, new DataStore key `theme_id`), `ui/settings/SettingsSheet.kt` (theme picker), `DeckApplication.kt`/`MainActivity.kt` (collect the setting at the root), tests including an extended `ContrastTest`.

**Design rule that keeps the change small:** keep the existing top-level token names (`DeckBackground`, `DeckPrimary`, ...) and make each a Kotlin property with a getter reading a global Compose snapshot state holding the current palette (`private val current = mutableStateOf(DeckPalettes.Deck)`; `val DeckPrimary: Color get() = current.value.primary`), so no call site changes and reads in composables, drawing code and modifiers recompose when the theme changes. `DeckTheme` builds the Material colour scheme from the current palette. The default palette must equal today's values exactly (add a test).

**Palettes (all dark), ids and names; official hex values for background, text and accent, adjust only intermediate surface steps and the muted text so every pair passes the contrast tests, and say which values you adjusted:**
- `deck` Deck (default, today's ink, cream, lime `#DAFA9C`).
- `github-dark` GitHub Dark: background `#0D1117`, surface `#161B22`, raised `#21262D`, highest `#30363D`, text `#E6EDF3`, muted `#8B949E`, accent `#58A6FF`, success `#3FB950`, warning `#D29922`, danger `#F85149`.
- `github-dimmed` GitHub Dark Dimmed: background `#22272E`, surface `#2D333B`, raised `#373E47`, highest `#444C56`, text `#ADBAC7`, muted `#8B98A5` (official `#768390` is too dim), accent `#539BF5`.
- `catppuccin-mocha` Catppuccin Mocha: base `#1E1E2E`, mantle `#181825`, crust `#11111B`, surface0 `#313244`, surface1 `#45475A`, text `#CDD6F4`, subtext0 `#A6ADC8`, accent mauve `#CBA6F7`, green `#A6E3A1`, yellow `#F9E2AF`, red `#F38BA8`, blue `#89B4FA`.
- `dracula` Dracula: background `#282A36`, current line `#44475A`, foreground `#F8F8F2`, accent purple `#BD93F9`, green `#50FA7B`, yellow `#F1FA8C`, red `#FF5555`; muted derived from the comment colour `#6272A4` lightened until it passes.
- `nord` Nord: `#2E3440`, `#3B4252`, `#434C5E`, `#4C566A`, text `#ECEFF4`, muted from `#D8DEE9` dimmed, accent frost `#88C0D0`, green `#A3BE8C`, yellow `#EBCB8B`, red `#BF616A`.
- `tokyo-night` Tokyo Night: background `#1A1B26`, surface `#1F2335`, raised `#292E42`, text `#C0CAF5`, accent `#7AA2F7`, green `#9ECE6A`, yellow `#E0AF68`, red `#F7768E`.
- `gruvbox-dark` Gruvbox Dark: background `#282828`, surface `#32302F`, raised `#3C3836`, highest `#504945`, text `#EBDBB2`, muted `#A89984`, accent yellow `#FABD2F` (onPrimary `#282828`), green `#B8BB26`, red `#FB4934`.
- `rose-pine` Rosé Pine: background `#191724`, surface `#1F1D2E`, raised `#26233A`, highest `#393552`, text `#E0DEF4`, muted `#908CAA`, accent iris `#C4A7E7`, pine/foam for success `#9CCFD8`, gold `#F6C177`, love `#EB6F92`.
- `one-dark` One Dark: background `#21252B`, surface `#282C34`, raised `#2C313A`, highest `#3E4451`, text `#ABB2BF`, accent `#61AFEF`, green `#98C379`, yellow `#E5C07B`, red `#E06C75`.

**Requirements:**
1. `DeckPalette` data class with: background, surface, raised, highest, well, text, muted, faint, primary, primaryDim, onPrimary, success, warning, danger, info, plus derived hairline (text at 10 percent), hairlineStrong (text at 20 percent), outline (text at 34 percent) and scrims computed from the background. `DeckPalettes.all` (ordered as above) and `byId(id)` falling back to `deck`.
2. Contrast tests iterate over EVERY palette: `text`, `muted` and `faint` at least 4.5 on background, surface and raised; `primary` at least 4.5 on background and surface; `onPrimary` at least 4.5 on `primary`; `success`, `warning`, `danger`, `info` at least 4.5 on surface; `outline` at least 3 on background, surface and raised; `highest` distinguishable from `raised` (luminance difference test, ratio at least 1.1). Fix palette values until all pass; report every adjustment.
3. Settings sheet `APPEARANCE` section (position agreed in Task 26): a theme picker shown as a vertical list of compact rows or a 2 column grid of cards (your choice, whichever fits the sheet better at 360dp) where each item shows the theme name and a mini preview made of three small swatches (background, surface, accent) and a ring or check on the selected one. Selecting applies immediately (live) and persists; the sheet itself restyles as it applies. Each item is one `Role.RadioButton` selectable with the theme name as its description; 48dp minimum height.
4. The system bars stay transparent over the dark theme, the window background in `themes.xml` stays the Deck ink (the first frame before Compose draws is the only place that is not themed; apply the saved theme before first draw if it can be read synchronously from a cached copy in `SharedPreferences`, otherwise accept the brief ink flash and say so in the report).
5. Brand elements that are not themed: the launcher icon and notification icon.
6. The lime accent meaning (`act here` or `live`) becomes the theme accent; nothing else needs to change. Check that no composable hard-codes an old palette colour literal (`Color(0x...)` in `ui/`) other than the palette definitions and the macro colours that come from the host; replace any found.
7. `docs/ui-review.md`: add the theme list with the ids and the contrast rule; update the palette section to say tokens are theme driven.

**Verify:** Android gate.

**Commit:** `android: selectable colour themes`

---

### Task 28: Desktop themes and visible quiet buttons (user request, Rust)

**Why:** The desktop window should offer the same themes and have the same visible quiet buttons.

**Files:** `crates/desktop/src/{theme,widgets,settings,settings_card,app}.rs` and the cards that use quiet tones, `crates/desktop/src/palettes.rs` (new), tests.

**Requirements:**
1. `palettes.rs`: the same ten palettes with the same ids, names and values as Task 27 (copy the final, contrast-adjusted values from `android/.../Palettes.kt`; add a test that parses the Kotlin file for each id and compares the hex values so the two cannot drift, using `include_str!` of the Kotlin source path relative to the crate).
2. `theme.rs`: colours come from the selected palette instead of constants (pass or read the current palette from a thread-safe cell; `install(ctx, palette)` re-applies visuals when the theme changes, no restart needed). Default `deck`.
3. `DesktopSettings` gains `theme_id: String` (default `deck`, tolerant load keeps old files working). Settings card gets a `Theme` row: a compact dropdown (`egui::ComboBox`) listing the themes with a small three-swatch preview next to each name; selecting applies and saves immediately.
4. Quiet buttons: bring `Tone::Quiet`, `QuietDanger` and the small text actions (`Copy link` secondary variants, `Cancel`, `Remove`, `Retry` secondary) to the same language as Task 25: fill `raised`, 1 px border in the theme `outline` colour (text at 34 percent), label in the text colour at medium weight, hover and press states one step lighter, danger variant with danger-coloured border and label, disabled at 45 percent alpha. Contrast rules as in Task 25 on every palette (unit-test the colour maths with a small contrast function in the crate).
5. Screenshots in the Xvfb container harness: default theme and at least two others (for example `github-dark` and `catppuccin-mocha`) of the wide layout, looked at and described in the report.
6. Keep every behaviour and existing test green.

**Verify:** Rust gate with both Windows checks.

**Commit:** `desktop: selectable colour themes and visible quiet buttons`

---

### Task 32: No repeated page titles inside pages, and a page action slot in the header (user report, Android)

**Why:** The header now shows the active page name, but the pages still print their own heading under it (`Agent usage`, `System`, `Keyboard`), which wastes vertical space. `Agent usage` also carries the `Refresh all` action, which needs a new home.

**Files:** `ui/shell/DeckShell.kt` (header and status strip), `ui/DeckHome.kt`, `ui/pages/usage/UsagePage.kt`, `ui/pages/system/SystemPage.kt`, `ui/pages/input/KeyboardPage.kt`, `ui/pages/macros/MacrosPage.kt` and `TouchpadPage.kt` if they print a heading, tests for any pure helper.

**Requirements:**
1. Remove the in-page title row from every page (usage `Agent usage`, system `System`, keyboard `Keyboard`, and any other page-level heading found by reading each page's first composable). Content starts directly under the header with the normal 12dp top padding. Section micro labels inside pages (`MEDIA`, `SPECIAL KEYS`, `CPU`, ...) stay.
2. `DeckShell` gets an optional `pageAction: (@Composable () -> Unit)?` slot rendered in the header between the connection status and the gear (portrait) and in the same place in the landscape status strip. `DeckHome` passes the active page's action: for the Usage page, the `Refresh all` control (today a text button; Task 29 turns it into an icon button, so for now keep the current quiet button but compact variant, and lay it out so Task 29 can swap the component only). Other pages pass nothing.
3. The header must still fit at 360dp with status, action and gear: shorten the status text to the dot plus `Connected` and drop the RTT when the action slot is present and the width is under 400dp (pure function `showRtt(widthDp, hasAction)` with a test); never ellipsise the page title below 8 characters.
4. The space saved goes to content (no extra spacers). Keyboard page: the text field becomes the first element.
5. Landscape keeps the same rule (title strip content unchanged).

**Verify:** Android gate.

**Commit:** `android: remove repeated page titles and add a header action slot`

---

### Task 29: Refresh icons and quieter usage cards (user request, Android)

**Why:** The user wants the text `Refresh` buttons replaced by a refresh icon everywhere in the app, and no `Updated 3m ago` or `Next check in 1m 59s` lines on the usage cards; the refresh icon is enough.

**Files:** `ui/pages/usage/{UsagePage,UsageFormat}.kt`, `core/control/UsageRefreshLock.kt` (keep the logic, change presentation), `ui/components/DeckComponents.kt` (new `DeckIconButton`), new drawable `ic_refresh.xml` (generated by `scripts/gen-refresh-icon.py`, same method as the gear icon: geometry by script, rasterised preview that the worker looks at), every other place the app shows a `Refresh`, `Refresh all` or `Check again` text action (grep for `Refresh` and `Check again` under `ui/`), tests, `docs/ui-review.md` (usage subsection).

**Requirements:**
1. `ic_refresh.xml`: 24dp outline icon, two circular arrows (a ring with two arrow heads, 1.75 stroke, round caps, same style as the tab icons). Script in `scripts/gen-refresh-icon.py`, preview PNG viewed before commit.
2. `DeckIconButton(icon, contentDescription, onClick, enabled, tone, compact)`: 44dp visual circle or 12dp rounded square (match the header gear button from Task 26), 48dp touch target, same outline, fill, pressed and disabled language as the quiet buttons, the icon tinted with the label colour of the tone, `Role.Button`.
3. Usage cards: the per-provider `Refresh` text button becomes a refresh `DeckIconButton` at the top right of the card header row (next to the state badge, badge on its left). `Refresh all` (rendered in the header action slot added by Task 32, no longer next to a page title) becomes the same icon button (content description `Refresh all providers`). `Check again` in the not-available rows becomes the icon button too (`Check again` as its content description). All other refresh style text actions found by the grep follow the same rule; actions that are not refreshes stay text.
4. Lock and rate limit feedback without text on the button: while a lock is active (`refreshLockRemainingSeconds > 0`) the icon button is disabled (45 percent alpha) and its `contentDescription` and `stateDescription` read `Refresh, available in 42s`; it re-enables when the lock ends. On tap, the icon does one 360 degree rotation over 600 ms (`animateFloatAsState`, skipped when the system animator duration scale is 0) and the existing snackbar `Checked recently. Try again in 42s.` remains for a rate-limited response. No countdown text on the page.
5. Remove the `Updated ... ago (stale)` and `Next check in ...` lines from the cards (and their now unused formatting helpers and tests, if nothing else uses them; keep helpers that other code still uses). The state badge (`Live`, `Stale`, `Sign in needed`, ...) and the warning banner stay, they carry the information that matters. A stale provider keeps showing its last windows with the `Stale` badge.
6. Pure tests: the lock-to-description mapping function (`Refresh`, `Refresh, available in 42s`, `Refresh, available in 1m 05s`), and keep the existing `UsageRefreshLock` tests green.

**Verify:** Android gate.

**Commit:** `android: refresh icons and quieter usage cards`

---

### Task 30: Provider logos on the usage cards (user request, Android)

**Why:** The user wants the official Claude, OpenCode and Antigravity logos next to the provider names.

**Rules (binding):** Use only the OFFICIAL marks, fetched from each product's own official site or official repository (for example the Claude mark from Anthropic's or Claude's own brand or site assets, the OpenCode mark from `opencode.ai` or the official OpenCode GitHub repository, the Antigravity mark from Google's Antigravity site). Never draw a look-alike or an approximation by hand and never use a third party icon pack unless that pack is itself the official distribution. If an official asset cannot be fetched or its terms prohibit this use, stop with status `NEEDS_CONTEXT` naming the product and what you found; do not substitute. Downloaded files are untrusted data: download each into its own new empty directory under the scratchpad directory, inspect the content (an SVG may contain scripts or external references; only use files that are plain vector shapes), never execute or open them with anything but a renderer that cannot load external resources, record the exact source URL and SHA-256 of each file.

**Files:** `android/app/src/main/res/drawable-nodpi/logo_{claude,opencode,antigravity}.png` (or `drawable/` vector files when the source is a plain single-colour path set and converts exactly), new `ui/components/ProviderLogo.kt`, `ui/pages/usage/UsagePage.kt`, new `docs/brand-assets.md`, a unit test for the mapping.

**Requirements:**
1. Fetch the official logo of each product (mark only, not the wordmark, square-ish, transparent background). Prefer the version meant for dark backgrounds; if only one colour version exists make sure it has contrast of at least 3:1 against `#0D1117`, `#161B22` and `#1E1E2E` (the darkest and lightest of the app's themes) by looking at the rendering and by computing the contrast of its dominant colour, otherwise use the product's light-on-dark variant. Render to 192 by 192 PNG with transparent padding of 12 percent (ImageMagick or `rsvg-convert` with network access disabled, `-density` high then resize), view the result with the Read tool.
2. `ProviderLogo(providerId, size = 28.dp)`: maps provider ids `claude`, `opencode`, `antigravity` to the drawables (use `Image(painterResource(...), contentDescription = null)` clipped to a 6dp rounded square only if the asset is square without its own container), and for any other id (dev mode simulated providers, future providers) shows a neutral tile with the provider's first letter in Mono on `DeckSurfaceRaised`. Pure `fun logoFor(providerId: String): LogoKind` with a test (the three known ids, case-insensitive, unknown).
3. Usage card header: logo (28dp) left of the provider name; not-available rows too (24dp). Keep the plan micro label (`PRO`) above the name. No tint (official colours must stay); do not apply themes to logos.
4. `docs/brand-assets.md`: table-free list per logo: product, source URL, date fetched, SHA-256, the licence or usage terms found (quote the sentence and the page), and the line that the marks are trademarks of their owners used only to identify the services and are not affiliated with or endorsed by them; that line also goes in the README Documentation section.
5. Do not add a dependency (no image loading library; `painterResource` only). Keep APK growth under 300 KB.

**Verify:** Android gate.

**Commit:** `android: official provider logos on usage cards`

---

### Task 31: Antigravity CLI too old gives an actionable message (user report, Rust)

**Why:** The user's PC has `agy` version 1.4.0 (`~/.local/bin/agy`). That version has no `usage` subcommand (`agy usage --json` prints `Error: unexpected argument "usage".` and exits non-zero), so the phone shows the unhelpful `Antigravity CLI exited with an error.` as a retrying error. Our adapter supports the `usage --json` form that newer CLIs (1.5.22 and later per the prototype spec) provide.

**Files:** `crates/host/src/usage/antigravity.rs`, `crates/host/tests/usage_adapters.rs` (and fixtures), `docs/setup.md` (the Antigravity paragraph only).

**Requirements:**
1. When `agy usage --json` exits non-zero, inspect a bounded prefix (4 KiB) of stderr and stdout. If it contains `unexpected argument "usage"`, `unrecognized subcommand`, `unknown command` or `unknown subcommand` (case-insensitive) the CLI does not support the usage command: run `agy --version` (same timeout and output bounds, argv only) and return `UsageFetchError::Unavailable` with the message `Antigravity CLI <version> cannot report usage. Update it to 1.5.22 or newer.` (omit the version and say `This Antigravity CLI cannot report usage. Update it to 1.5.22 or newer.` when the version cannot be read; the version string is the first token matching `\d+\.\d+\.\d+`, never echo raw CLI output). This classification makes the provider `Not available` on the phone and uses the long idle retry delay instead of retrying every few minutes.
2. Any other non-zero exit stays a transient error but with a better message: `Antigravity CLI could not read usage (exit code N).` when the code is known, still without raw output. Authentication failures keep the existing classification if the adapter already recognises them; if the CLI prints a sign-in hint (`login`, `sign in`, `not authenticated`, `authenticate`) classify as `AuthRequired` with `Sign in to Antigravity (run agy and complete sign-in), then check again.`
3. Tests with a fake runner (follow the adapter's existing test seam for the process runner; never run the real `agy`): the exact 1.4.0 error output above gives `Unavailable` with the version in the message; version unreadable; other exit code; sign-in hint; success path unchanged; output bounds. Keep every existing adapter test green.
4. `docs/setup.md`: one sentence stating the minimum CLI version for usage and that older versions show as Not available with an update hint.

**Verify:** Rust gate with both Windows checks.

**Commit:** `usage: explain an Antigravity CLI that cannot report usage`

---

### Task 33: Official Open Deck logo and name everywhere (user request, least priority)

**Why:** The user supplied the official brand files in `~/Downloads`: `OpenDeckLogo.webp` (the mark, 1024 by 1024 RGBA) and `OpenDeckLogoWithName.webp` (mark plus the wordmark `Open Deck`, 1024 by 1024 RGB on near black `#0B0C09`). The app's official name is **Open Deck**. Replace the generic mark and the name `Deck` throughout.

**What the sources look like (controller inspection):** The mark is a cream (`#F1EEE4` approx) rounded square with a large circular cut-out, a lime (`#DAFA9C` approx) corner region at the top right containing a small black corner bracket. Both files carry a small four-point sparkle in the bottom right corner that is a generator mark and not part of the logo: it must not appear in any output. The RGBA mark has speckled black noise in its transparent surround (alpha is not clean). The circular cut-out must end up transparent (or the theme background) rather than opaque black. The lockup is on an opaque near-black background and its wordmark is Funnel-like sans in cream.

**Files:** new `scripts/process-brand.py` (Python with Pillow and numpy if installed, otherwise ImageMagick; check what exists; no network), outputs under `packaging/brand/` (clean master PNG and lossless WebP of the mark, a cleaned transparent lockup PNG and WebP, size ladder PNGs 16 to 1024, `open-deck.ico`), then consumers: Android resources (adaptive launcher icon, monochrome layer, notification icon, in-app mark), desktop (window icon, header mark), Linux packaging icons, Windows icon resource, README header, docs.

**Requirements:**
1. Processing (`scripts/process-brand.py`, deterministic, re-runnable, reads the two files from a path argument defaulting to `~/Downloads`): (a) load the mark, build a clean mask from its alpha and colour: keep the largest connected component and everything enclosed in it (the bracket, the hole), drop every other component and all speckle (this also removes the sparkle), clean the edge without changing the shape (alpha threshold plus a 2x supersampled re-antialias is fine); the circular cut-out becomes alpha 0; colours stay exactly as in the source (sample the cream and lime fills from large flat areas and flatten each region to its median colour to remove grain); crop to the shape's bounding box plus 6 percent padding on a square canvas. (b) For the lockup, key the near black background out to alpha, keep the connected components that make the mark and the wordmark letters, drop the sparkle and any grain, crop to the lockup bounding box plus 6 percent padding (a wide image, about 2.2 to 1), edge-antialias as above. If the keyed lockup looks rough when you view it at 2x and 1x, instead compose a clean lockup: the cleaned mark at the left and the text `Open Deck` set in Funnel Display (`packaging/fonts/static/*` if present else `packaging/fonts/funnel-display-v3-latin.ttf` with the weight set through fontTools instancer, weight 500) in the same cream, sized so the cap height equals about 38 percent of the mark height with a gap of 0.35 times the mark width; say which method was used. (c) Outputs: `open-deck-mark.png` (1024, transparent), `open-deck-mark.webp` (lossless), `open-deck-lockup.png` and `.webp`, PNG ladder `open-deck-{16,32,48,64,128,192,256,512}.png`, `open-deck.ico` (16, 32, 48, 64, 128, 256 PNG entries). Look at every output with the Read tool, also composited over `#0B0C0A`, `#FFFFFF` and a mid grey, and describe them in the report; there must be no speckle, no sparkle, no halo.
2. Android: (a) adaptive icon: foreground = the mark on a 108dp canvas scaled so it sits inside the central 66dp safe zone (432 px foreground PNG in `res/drawable-nodpi/ic_launcher_fg.png`, transparent), background colour `#0B0C0A` (keep `deck_icon_bg`), monochrome layer = a single-colour silhouette derived from the mask (hole and bracket transparent), `mipmap-anydpi-v26/ic_launcher*.xml` updated; remove the old key-grid vector foreground files. (b) Notification small icon: white silhouette PNGs at 24dp for mdpi to xxxhdpi (24, 36, 48, 72, 96 px) replacing `ic_deck_notification.xml`. (c) In-app mark: `DeckMark` composable draws the new PNG (`painterResource`), no longer the Canvas key grid; the launch/pairing screen shows the lockup image (`open-deck-lockup` drawable-nodpi PNG, 480 px wide) instead of the `Deck` text headline and the old mark, keeping the supporting copy; check it on all ten themes by reasoning (the cream wordmark and cream mark sit on dark backgrounds only; the lockup has transparent background and the cream text reads on every theme background; verify contrast of cream `#F1EEE4` against every palette background is at least 7:1 with a unit test over `DeckPalettes.all`). (d) Name: `app_name` becomes `Open Deck` in `strings.xml`; replace user-visible `Deck` product-name mentions in the app (pairing copy, the foreground service notification title and text, the Settings footer `Open Deck 0.1.0`, `Keep screen on while Deck is open` becomes `Keep screen on while the app is open`, dialogs, snackbars; grep `"Deck` in `ui/` and `core/` and `res/values`), but NEVER change identifiers: package id `com.rijhan.deck`, the `deck://pair` URI scheme, protocol strings, DataStore names and keys, the SharedPreferences names, class and file names. The `PC name` shown for the paired PC (for example `Deck Host`) is data from the host and is not touched.
3. Desktop (Rust): window title `Open Deck Host`, header brand tile replaced by the new mark (embed a 256 by 256 premultiplied-free RGBA byte file generated by the script as `packaging/brand/open-deck-256.rgba` with `include_bytes!`; the egui texture for the header at 2x, and the viewport icon through `egui::IconData` from the same bytes; no new crate and no image decoding crate), the micro label `DECK HOST` becomes `OPEN DECK HOST`, tagline unchanged, tests that pin the old strings updated. The configured PC name (`Deck Host` default for new identities) stays as is for existing identities; for NEW identities keep the default.
4. Packaging: `packaging/linux/deck-host.svg` is replaced by PNG icons from the ladder (AppDir `deck-host.png`, `.DirIcon`, hicolor sizes 16 to 512, desktop file `Name=Open Deck Host`, `GenericName` unchanged, the `.deb` icon set and tarball installer use the PNGs; remove the SVG and its references in `scripts/build-linux-portable.sh`, `packaging/linux/build-deb.sh`, `install.sh`, `uninstall.sh`, `AppRun` notes); Windows: `packaging/windows/deck-host.ico` replaced by `open-deck.ico`, the `.rc` `FileDescription` and `ProductName` become `Open Deck Host` and `Open Deck`, installer display name `Open Deck Host`, shortcut name `Open Deck Host`, uninstall display name likewise; do NOT change executable or archive file names (`DeckHost.exe`, `DeckHost-x86_64.AppImage`, `deck-host`), install directories, registry value names used for start at login (`Deck Host` run value stays so existing installs are not orphaned), data directory names, or the config keys. Autostart `.desktop` entries written by the app use `Name=Open Deck Host` for new writes.
5. Docs: README title and every user-facing product name mention (`Deck` as the product becomes `Open Deck`; `Deck Host` the PC app becomes `Open Deck Host`; keep file names, commands and paths as they are), the lockup image at the top of the README (`docs/brand/open-deck-lockup.webp` or `.png`, width 480), `docs/ui-review.md` palette and mark sections (replace the key-grid mark description with the new mark and say the old mark is retired), `docs/setup.md`, `docs/security.md`, `docs/smoke-test.md`, `docs/development.md` display-name mentions, `AGENTS.md` title line stays technical. Add `docs/brand.md`: where the sources came from (supplied by the owner), what the script does, the output list, how to regenerate, and the sparkle and speckle removal.
6. Verification: Rust gate with both Windows checks, Android gate, `./scripts/build-desktop.sh --no-smoke` is NOT run here (the final rebuild task does it), but run `./scripts/build-deb`-free checks: `desktop-file-validate` on the desktop files and `identify` on the icons. Screenshots: render the Android launcher icon variants (round, squircle, circle masks) with a small script that composes the foreground over the background and view them; render the desktop header from the container harness once if the harness is quick.

**Verify:** Rust gate with both Windows checks and the Android gate.

**Commits:** `brand: process the Open Deck logo and generate icon assets`, then `brand: rename the product to Open Deck in the apps and packaging`, then `docs: Open Deck name and logo` (three commits are fine).

---

### Task 16: Documentation and honesty pass

**Files:** `README.md`, `docs/{setup,development,security,smoke-test,ui-review}.md`, `docs/compatibility.md` (from Task 7), `AGENTS.md` (layout and commands only), `examples/*`.

**Requirements:**
1. README: update install section to the new artifacts (`DeckHost-x86_64.AppImage`, `.deb`, tarball installer, `DeckHost-Setup.exe`, `DeckHost.exe`), the one-click Linux input fix, background and start-at-login behaviour, media keys and macro kinds, landscape support, discovery. Keep the "private prototype" status and the honest compatibility table: only claim what `docs/compatibility.md` shows ran, and keep real-Windows, real-phone-landscape and other-desktop items listed as unverified unless a task report proves otherwise. Remove screenshots that no longer match the UI and say new captures are pending a device run, or leave them clearly marked as the earlier design.
2. `docs/ui-review.md`: add a section for this pass (palette, type, shell, key grid, landscape rules, tokens) and move superseded teal-era statements into a short "previous pass" note instead of deleting history.
3. `docs/setup.md` and `docs/development.md`: new build outputs, scripts, health checks, desktop settings file, discovery and its limits, new dependencies (`mdns-sd`, `embed-resource`) and why. `docs/security.md`: the pkexec helper (exact script, why, what it grants: uaccess ACL on `/dev/uinput` for the active local user), device removal, mDNS exposes only host name, port and host id.
4. `docs/smoke-test.md`: add the manual checks that remain: phone landscape on every page, rotation with drag lock held, keyboard with IME in landscape, media keys on Linux and Windows, health Fix button on a real distro, Windows installer on real Windows.
5. No store-publishing language anywhere. No em dashes in new product copy. Do not edit the prototype spec or plan.
6. Carry the facts the controller collected during the run into the docs, accurately and without padding:
   - New dependencies and why: `mdns-sd` (discovery, five crates added, no existing version changed), `embed-resource` (Windows icon, version info and manifest; its resolver pass moved existing `windows-sys` references from 0.61.2 to 0.101.0 in `Cargo.lock`, builds and tests pass), tokio `test-util` as a dev feature only.
   - Hotkey macros run under the `MACROS_RUN` scope without `INPUT_CONTROL` because the PC owner defines the chords in `macros.toml` and a phone can only trigger those; state this plainly in `docs/security.md`.
   - The Linux input fix: exact script text, `/usr/bin/pkexec` by absolute path, what it writes (`/etc/udev/rules.d/70-deck-uinput.rules`, `/etc/modules-load.d/deck-uinput.conf`), what it grants (an ACL on `/dev/uinput` for the active local user), and the manual equivalent for people who prefer to do it themselves.
   - Usage polling: demand driven, defaults 300 s / 120 s / 180 s with minimums, persisted backoff, 60 s manual cooldown, not-available rows, and that RATE_LIMITED errors now carry the remaining seconds in their message text (no schema change).
   - Discovery: what is advertised (host name, port, host id, LAN IPv4 addresses), that it re-registers within about 30 s of an address change, that certificate pinning is unchanged, and when it silently fails (client isolation, blocked UDP 5353, multicast filtering).
   - Known finding: if desktop libraries are missing the Rust binary itself panics instead of showing a message; only the AppImage launcher (`AppRun`) checks and explains. The `.deb` declares dependencies; the tarball installer does not check. Say so under limitations.
   - Windows facts: resource version is `0.1.0.0` hard-coded in `packaging/windows/deck-host.rc` and the manifest, `strip = true` removes symbols, the installer is per-user and does not check for a running exe, `--minimized` is applied by minimizing on the first frame so the window may flash, Wine 11 smoke passed and Wine 8 and 10 in Debian containers could not run the exe, none of which is Windows.
   - Honest statement of what was verified: Android layouts on one OnePlus phone in portrait and landscape for Tasks 1 to 5b only (later features unverified on device), Linux artifacts in headless containers on eight distro images, the host window screenshot in a container, nothing on real Windows, nothing on a real Linux desktop other than the author's CachyOS KDE Wayland machine.
7. Sweep: remove em dashes from product-facing Rust strings (for example the `--help` text) and update the tests that pin them; make no other Rust changes. Grep the whole repo (excluding `target/`, `dist/`, `.git/`, `.superpowers/`) for store-publishing language and remove any you find in repo documents.
8. The prototype-era README screenshots in `docs/screenshots/` show the old teal design. Keep them only under a heading that says they are from the first prototype and that new captures are pending, or remove them from the README; never present them as the current UI.
9. After the docs are done, rebuild the artifacts with the real scripts so `dist/` matches the final code: `./scripts/build-desktop.sh --no-smoke` (Linux portable binary, AppImage, `.deb`, tarball, Windows exe and installer), then re-run `./scripts/verify-linux-matrix.sh` for ubuntu:22.04, debian:12 and fedora:latest only (portable, appimage, tarball and deb where applicable) to confirm the rebuilt artifacts still start, and put the real results in `docs/compatibility.md`. Record sha256 of each artifact in the report, not in the docs.
10. Run `./scripts/check.sh` at the end and report the real numbers.

**Verify:** `./scripts/check.sh` exits 0.

**Commit:** `docs: refresh README and guides for the polish pass`
