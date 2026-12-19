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
  possession of an Android Keystore P-256 key, and waits for `y`/`yes` approval in the host
  terminal. Later connections authenticate with a signed nonce challenge. Each request checks
  the device's granted scopes on the host.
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
android/                        Native Kotlin + Jetpack Compose app (Gradle 9.3.1, AGP 8.12.0)
android/app/src/main/java/com/rijhan/deck/
  core/net/                     Pairing URI parser, TLS pinning, signing, WebSocket lifecycle
  core/crypto/                  Android Keystore device signer
  core/control/                 DeckController state machine
  core/storage/, core/pages/    DataStore-backed pairing and page layout
  ui/                           Pairing, home tabs, usage/system/macros/touchpad/keyboard pages
docs/                           Protocol, setup, security, development, smoke-test checklist
examples/                       Example host config and macros TOML files
scripts/check.sh                Full local verification (Rust + Android + APK hash)
```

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
  when that compiler is available (the script skips it with a clear message otherwise).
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
  runtime test. Linux native sensor parsing is covered with fake sysfs and `nvidia-smi`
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

- [docs/setup.md](docs/setup.md) — Windows host setup, provider credentials, firewall,
  running the host, Android install, pairing, troubleshooting.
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
