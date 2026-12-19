# Deck

Deck turns an Android phone into a command center for a Windows PC over the local network.
It shows live Claude, OpenCode, and Antigravity usage limits, live PC health, host-owned
macros, a touchpad, and a phone-keyboard bridge. Pairing uses a QR code, a pinned
self-signed TLS certificate, and explicit approval on the PC. Phone↔PC control traffic stays
on the LAN: there is no Deck relay, cloud account service, or remote access. The PC host
itself makes outbound HTTPS requests to the configured Claude and OpenCode provider APIs, and
optionally runs the local `agy` CLI, and reads local hardware sensors: LibreHardwareMonitor on
Windows, or on Linux read-only `/sys/class/hwmon` plus best-effort local `nvidia-smi`.

> **Prototype status:** local-only repository, no git remote. The functional prototype and
> its final Apple-design presentation pass are complete locally. An initial Android USB smoke
> baseline passed on a OnePlus CPH2649 (Android 16); broader device checks, Windows hardware
> runtime tests, and screenshots committed to the repo are still pending. See Verification
> status and [docs/ui-review.md](docs/ui-review.md).

## What the prototype includes

- **Secure pairing and auth:** Rust `deck-host` serves TLS 1.3 + WebSocket with a persisted
  ECDSA P-256 certificate. The phone scans or pastes a single-use `deck://pair` link, proves
  possession of an Android Keystore P-256 key, and waits for explicit approval on the PC
  (`y`/`yes` in the CLI terminal, or **Approve** in the one-click desktop window). Later
  connections authenticate with a signed nonce challenge. Each request checks the device's
  granted scopes on the host.
- **Usage page:** Claude (Claude Code credentials file), OpenCode Go (OpenCode Go local store, or `OPENCODE_API_KEY` env override),
  and Antigravity (`agy usage --json`), normalized into used-percent windows with reset
  times, stale/error states, and a host-side manual refresh cooldown. `--dev` serves clearly
  labeled simulated readings.
- **System page:** CPU, memory, network rate, disks, uptime, CPU sparkline, and hardware
  sensors. Windows uses optional LibreHardwareMonitor; Linux natively reads
  `/sys/class/hwmon` temperatures/fans (plus power/voltage/clock when plausible) and
  best-effort first-NVIDIA-GPU temp/utilization/memory from local `nvidia-smi`. `--dev`
  sensor values are simulated (clearly labeled).
- **Macros page:** host-defined `macros.toml` buttons with confirm dialogs, busy protection,
  timeout/process-tree kill, and the latest run's bounded output tail. Phones only receive
  macro metadata, never commands, arguments, working directories, or env values.
- **Touchpad page:** one-finger drag to move, one-finger tap for left click, two-finger tap
  for right click, two-finger drag for scroll, Left/Right buttons, and drag lock. Leaving the
  page or switching tabs while still connected sends a left-button-up, but if the connection
  drops or the app is killed mid-drag that release cannot be delivered (known prototype
  limitation: the host has no release-on-disconnect state). After reconnecting, tap **Left**
  once to send a left down+up and clear a stuck held button.
- **Keyboard page:** local text buffer with Send/Backspace, special-key grid, and common
  shortcuts. On Windows the host injects input with `SendInput`; on Linux it creates
  `/dev/uinput` virtual mouse and keyboard devices (requires write access to
  `/dev/uinput`, e.g. via a udev ACL or the `input` group; works under KDE Wayland and
  X11). Linux text input supports printable ASCII plus newline/tab only (uinput has no
  Unicode codepoint event), while special keys, shortcuts, and pointer input work; other
  platforms or missing `/dev/uinput` access fall back to an unsupported sink. `--dev` uses
  mock input.
- **Configurable pages:** each phone stores its own tab layout (show/hide, reorder, add macro
  group pages, remove, reset; at least one page stays visible) in Android DataStore.
- **Foreground service:** while paired, a low-importance notification keeps the connection
  process alive; Android 13+ asks for notification permission.

## Repository map

```text
protocol/deck/v1/deck.proto     Shared protobuf wire contract (source of truth)
crates/protocol/                Rust deck-protocol crate (prost-generated types)
crates/host/                    Rust deck-host binary, library modules, integration tests
crates/desktop/                 Rust deck-desktop GUI host (eframe/egui 0.38.1) wrapping deck-host
android/                        Native Kotlin + Jetpack Compose app (Gradle 9.3.1, AGP 8.12.0)
android/app/src/main/java/com/rijhan/deck/
  core/net/                     Pairing URI parser, TLS pinning, signing, WebSocket lifecycle
  core/crypto/                  Android Keystore device signer
  core/control/                 DeckController state machine
  core/storage/, core/pages/    DataStore-backed pairing and page layout
  ui/                           Pairing, home tabs, usage/system/macros/touchpad/keyboard pages
docs/                           Protocol, setup, security, development, smoke-test checklist
examples/                       Example host config and macros TOML files
packaging/linux/deck-host.svg   Desktop app icon source
packaging/linux/Dockerfile.build Debian 11 (glibc 2.31) portable desktop build image
scripts/check.sh                Full local verification (Rust + Android + APK hash)
scripts/build-desktop.sh        Release builds + one-click Linux/Windows artifacts (dist/)
scripts/build-linux-portable.sh Portable Linux binary + AppImage build (Docker)
```

## Desktop app (one click)

Deck Host also ships as a native desktop window so nobody has to run the CLI in a terminal.
`./scripts/build-desktop.sh` builds the release binaries and writes one-click artifacts to
`dist/` (gitignored, so they live on disk but are not committed):

| Platform | Artifact | Notes |
|---|---|---|
| Linux | `dist/linux/Deck Host-x86_64.AppImage` | One-file AppImage wrapping the portable binary, with a `.sha256` checksum file; run it directly (needs FUSE, or set `APPIMAGE_EXTRACT_AND_RUN=1` on systems without FUSE). |
| Linux | `dist/linux/Deck Host.desktop` | Launcher with absolute `Exec`/`Icon` paths and `Terminal=false`; double-click it (KDE may ask once to trust/allow launching) or run `dist/linux/deck-host`. |
| Linux | `dist/linux/deck-host` | Portable stripped GUI binary (`deck-desktop`), built in Debian 11 (glibc 2.31, so it links only `GLIBC_` symbols up to `GLIBC_2.31`); icon at `dist/linux/deck-host.svg`. |
| Windows | `dist/windows/Deck Host.exe` | Release PE32+ GUI-subsystem executable (no console window); `dist/windows/deck-host.exe` is an identical copy. Copy it to the Windows PC and double-click. |

**Portable Linux build:** by default `./scripts/build-desktop.sh` builds Linux in Docker from
`packaging/linux/Dockerfile.build` (Debian 11 bullseye, glibc 2.31, Rust 1.100.1), checks
that `dist/linux/deck-host` requires no `GLIBC_` symbol newer than `GLIBC_2.31`, then packages
it as an AppImage. `./scripts/build-linux-portable.sh` builds only the portable Linux binary
and AppImage (`--no-appimage` skips the AppImage; `--appimage-only` repackages an existing
binary). Rebuilds reuse the Docker image `deck-linux-portable-builder`, Cargo caches in the
named volumes `deck-portable-target` / `deck-portable-registry`, and `appimagetool` plus the
AppImage type-2 runtime under `${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/` (the tool is run
from its extracted `AppRun`, so building needs no system `appimagetool` or FUSE). If Docker is unavailable, or with
`--host-linux-build`, the script falls back to a host cargo build with a warning; that binary
links the host's newer glibc (not portable to older distros) and produces no AppImage.
Windows stays a GNU cross-build with `x86_64-w64-mingw32-gcc` (add `--linux-only` to skip it).
`dist/` is never committed; the build script keeps the artifacts on disk.

**Linux compatibility (x86_64, X11/Wayland + OpenGL):** the intended range for the portable
binary is Ubuntu 20.04+, Debian 11+, Linux Mint 21+, RHEL/Rocky/Alma 9+, Fedora,
Arch/Manjaro, and openSUSE Leap 15.5+, with a working graphical session (X11 or Wayland) and
OpenGL/EGL. Not covered: glibc older than 2.31 (for example Debian 10, Ubuntu 18.04, RHEL 8),
non-x86_64 architectures, headless or no-OpenGL systems, and musl-only distros such as
Alpine. The AppImage does not bundle X11/Wayland/OpenGL system libraries. This build was
smoke-launched on the KDE Wayland development desktop here (glibc 2.44), not on every listed
distribution; the compatibility range follows from the `GLIBC_2.31` symbol ceiling and the
linked sonames.

No flags are needed. Launching opens a dark **Deck Host** window and immediately starts the
host in the background:

- **Live mode by default:** real Claude/OpenCode/Antigravity usage adapters (including the
  read-only OpenCode Go store lookup), native PC sensors (Linux hwmon/`nvidia-smi`; optional
  LibreHardwareMonitor on Windows), real platform input, and your real `macros.toml`.
- **Standard data directory:** `~/.local/share/deck` on Linux and `%LOCALAPPDATA%\deck` on
  Windows (never `.deck-dev`). First run creates `config.toml` (default bind `0.0.0.0:47653`),
  the comment-only `macros.toml` template, and the host identity with the same permissions as
  the CLI; a small `deck-desktop.log` in that directory records diagnostics.
- **Pairing in the window:** the header shows the host name, a green **Running** status with
  the primary listening address, and the mode chip (`Live — real providers and PC sensors` or
  `Development — simulated usage, sensors, and input`). A crisp black-on-white QR code is the
  centerpiece, followed by three short steps, a selectable monospace `deck://pair?...` well
  with **Copy link**, and the refresh cadence ("A fresh code appears automatically every 240
  seconds… each code is single-use"). The QR and link rotate on the same
  `max(pairing_ttl_secs - 60, 30)` schedule as the CLI.
- **Explicit approval:** when a phone scans or pastes the link, a prominent **Pairing request**
  card appears at the top of the window with the sanitized device name, remote address,
  human-readable access list (Usage limits, PC metrics, Macros (view), Macros (run), Mouse &
  keyboard; Unspecified access), and the trust cue "Only approve if you just scanned or pasted
  a pairing code from this PC." Choose **Approve** (teal) or **Deny**; nothing is auto-approved.
  Closing the window while a request is pending denies it.
- **Paired devices:** a read-only card lists paired phone names and pairing dates from
  `devices.json`, refreshed about once a second and right after an approval (no keys or secrets
  are shown).
- **Loopback notice:** if the host is bound to loopback only (for example the `--dev` default),
  an amber banner explains that real phones cannot reach the PC and to set
  `bind = "0.0.0.0:47653"` in `config.toml` (or launch with `--bind 0.0.0.0:47653`), then
  restart.
- **Closing the window stops the host** and releases the port. If startup fails (for example
  `Address already in use`, invalid config, or bad macros file), the window shows "Couldn't
  start Deck Host" with the exact error plus **Retry** and **Quit** buttons so you can fix the
  problem and retry without relaunching; a fatal server error lands in the same state.

Optional advanced/testing flags for the binary: `--data-dir <PATH>`, `--bind <ADDR>`, and
`--dev` (development only: simulated usage, sensors, and input, with the CLI's loopback dev
default bind). Rebuild both platforms with `./scripts/build-desktop.sh` (Linux uses Docker
and Debian 11 for the portable binary + AppImage; Windows needs `x86_64-w64-mingw32-gcc`; add
`--linux-only` on machines without mingw, or `--host-linux-build` for a non-portable host
Linux build). The `deck-host` CLI remains available and unchanged for terminal workflows.

**Compatibility status:** the portable Linux binary (`dist/linux/deck-host`, Debian 11 build)
requires no `GLIBC_` symbol newer than `GLIBC_2.31` and was smoke-tested here (window opens,
host listens on the configured port, dev-loopback mode starts cleanly; process stays alive
and is stopped by the script/test timeout). The AppImage built from the same binary was
extracted, inspected, and launched with `APPIMAGE_EXTRACT_AND_RUN=1` on this desktop; it was
not booted on every distro in the matrix above, and no FUSE mount/desktop-click launch was
exercised here. Earlier host-built Linux binaries linked this machine's newer glibc and are
not portable to older distros. The Windows executable was cross-built with mingw
(PE32+ GUI subsystem, imports only standard Windows DLLs), but it has **not** been executed on
Windows in this environment — its runtime behavior, rendering, and pairing are unverified.
Pairing a real phone through the desktop window's Approve button is also left to the
controller's device test.

## Quick start (development host on Linux)

Prerequisites for the dev loop are Rust stable with Cargo, JDK 17, and the Android SDK
(platform 36, build-tools 36.0.0) as described in [docs/setup.md](docs/setup.md) and
[docs/development.md](docs/development.md).

Run the host in simulated mode with an isolated data directory:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

On first run this creates `.deck-dev/config.toml`, `.deck-dev/macros.toml` (with two sample
dev macros), and the host identity; the device store starts as an in-memory empty device list
and is written to `devices.json` only after the first successful pairing. It prints a pairing
panel with the host details, a terminal QR code, and the raw `deck://pair?...` link, then
waits. When the phone submits a pairing request, the terminal shows a `PAIRING REQUEST` block
(device, address, and requested access in plain names) and asks `Approve this phone? [y/N]`;
type `y` or `yes` plus Enter to approve, anything else (or EOF) denies. Stop the host with
Ctrl+C.

The pairing code rotates and the QR is reprinted periodically. With the default
`pairing_ttl_secs = 300`, the host reprints every 240 seconds and invalidates the previous
token. Invalid or expired tokens, denied approvals, and wrong signatures are rejected.

`127.0.0.1` is loopback only (emulator or local testing); a loopback bind skips LAN
address discovery, lists only loopback plus any explicitly configured advertised addresses,
and the panel warns that a real phone requires `--bind 0.0.0.0:47653` (`--advertise` only
adds another advertised address). For a real phone, bind and advertise a LAN-reachable
address, for example:

```bash
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 0.0.0.0:47653 --advertise 192.168.1.20:47653
```

Real (non-dev) mode uses the default `0.0.0.0:47653`, discovered LAN IPv4 addresses, and
the configured real adapters. Pass `--advertise` or `host.advertised_addrs` if discovery
does not match the address the phone can reach.

### Android build and install

```bash
cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
```

The debug APK is at `android/app/build/outputs/apk/debug/app-debug.apk`. Install it from
the repository root:

```bash
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
```

### Pairing a phone

1. Start `deck-host` (dev or real mode) so it prints the QR and pairing link.
2. Open Deck on the phone and tap **Scan QR on PC**. That opens the in-app **Allow camera**
   screen; tapping **Allow camera** triggers the system permission prompt, and granting it
   shows the camera preview. Alternatively use **Paste pairing link** with the raw
   `deck://pair?...` URI. The scanner accepts only valid Deck pairing links; malformed links
   are rejected with an error.
3. On the PC, approve the request in the host terminal (`y` or `yes`). After acceptance the
   phone saves the host, closes the pairing connection, reconnects with its device key, and
   opens the home screen. Android 13+ asks for notification permission so the ongoing
   connection notification can be shown.
4. To unpair, open **Pages** -> **Forget this PC**. The phone clears its stored pairing and
   stops the connection, but the host keeps the device record until you remove it manually
   (see [docs/security.md](docs/security.md#lost-or-stolen-phone)).

Phone and host must reach each other on the same LAN. See [docs/setup.md](docs/setup.md)
for Windows prerequisites, provider configuration, firewall rules, and troubleshooting.

## Verification status

Verified locally on Linux in this environment:

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  and `cargo test --workspace` pass (Rust host unit and integration tests, including real TLS
  WebSocket pairing/auth/watch/macro/input flows on loopback).
- `cargo check -p deck-host --target x86_64-pc-windows-gnu` passes with the installed mingw
  cross-compiler (`x86_64-w64-mingw32-gcc` 16.2.0) and is executed by `scripts/check.sh`
  when that compiler is available (the script skips it with a clear message otherwise). The
  new `deck-desktop` crate is type-checked for the same Windows GNU target, and
  `./scripts/build-desktop.sh` cross-builds `dist/windows/Deck Host.exe` as a PE32+ GUI
  subsystem executable.
- The desktop crate (`crates/desktop`, package `deck-desktop`) adds 25 pure unit tests
  (scope labels, approval prompt sanitization, QR matrix/finder pattern/layout, refresh
  interval, advertised-address selection, CLI arg parsing, GUI approver channel, host
  runtime bind-failure/retry/port-release, macros template). `cargo test --workspace` now
  passes 177 tests. The Linux release binary `dist/linux/deck-host` was launched on this KDE
  Wayland session (temporary data dirs, loopback ports only): the window rendered the Deck
  Host running state, QR, and pairing link, and the host listened on the configured port in
  both `--dev` and live mode. The `.desktop` launcher passes `desktop-file-validate`.
- Android JVM unit tests pass (`:app:testDebugUnitTest`) and the debug APK builds
  (`:app:assembleDebug`).
- The Task 16 Apple-design presentation pass on the Android UI and Rust PC terminal UI is
  complete and reviewed; it changed presentation only plus a loopback advertised-address
  truthfulness fix. See [docs/ui-review.md](docs/ui-review.md) for what was and was not
  verified.

Not verified here:

- Native Windows MSVC build/runtime (`cargo build -p deck-host --release` on Windows with
  MSVC Build Tools), firewall, `SendInput`, live Claude/OpenCode/Antigravity endpoints, and
  LibreHardwareMonitor on Windows hardware. The GNU target type-check is not a Windows
  runtime test. The Windows desktop executable (`dist/windows/Deck Host.exe`) is cross-built
  only and has not been run on Windows; the GUI window's Approve/Deny buttons, copy-link
  button, Retry button, and real-phone pairing through the window were not clicked/scanned
  end-to-end here (approval channel, QR/pairing state, and restart behavior are unit-tested;
  the running, approval-card, and error-state visuals were checked locally with debug
  harnesses, not a real phone). Linux native sensor parsing is covered with fake sysfs and `nvidia-smi`
  output fixtures; live sensor display was not re-tested by that automated suite. Linux
  `/dev/uinput` input is covered by pure mapping/ASCII-encoder unit tests only; live
  virtual-device injection still needs manual smoke verification.
- Broader Android device testing. An initial USB smoke baseline passed on a OnePlus CPH2649
  (Android 16, SDK 36) with the debug APK and Linux `deck-host --dev` over `adb reverse`:
  install/cold launch, paste-link pairing with host approval, notification permission, live
  Usage/System/Macros/Touchpad/Keyboard/Pages screens, foreground service, one dev macro run,
  and Forget/unpair. Still untested on device: camera/ML Kit QR scanning, same-LAN pairing,
  real touchpad/keyboard effect on a PC (dev mode uses mock input), reconnect, rotation/large
  fonts, real providers, and Windows hardware/runtime. Details are in
  [docs/ui-review.md](docs/ui-review.md#real-device-smoke-addendum-2026-12-19).

Use [docs/smoke-test.md](docs/smoke-test.md) for the pending real-hardware checklist.

## Documentation

- [docs/setup.md](docs/setup.md) — one-click desktop app, Windows host setup, provider
  credentials, firewall, running the CLI host, Android install, pairing, troubleshooting.
- [docs/security.md](docs/security.md) — threat model, pairing/auth, scopes, credential
  handling, file permissions, limitations, lost-phone steps.
- [docs/protocol.md](docs/protocol.md) — wire envelope, handshake, transcripts, messages,
  streams, errors, and semantics (with `protocol/deck/v1/deck.proto` as the authority).
- [docs/development.md](docs/development.md) — toolchains, commands, test strategy,
  architecture decisions, follow-ups.
- [docs/smoke-test.md](docs/smoke-test.md) — manual real-hardware checklist (pending).
- [docs/ui-review.md](docs/ui-review.md) — Apple-design UI polish record for the Android
  app and Rust PC terminal, review findings resolved, verification, and what still needs
  hardware visual checks.
- [docs/superpowers/specs/2026-12-19-deck-prototype.md](docs/superpowers/specs/2026-12-19-deck-prototype.md)
  — approved prototype specification.
