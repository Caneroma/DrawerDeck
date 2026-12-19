# Deck

**Your phone, in command of your PC.**

Deck turns an Android phone into a private, local-first command center for your computer. Check live Claude, OpenCode, and Antigravity usage limits, watch real CPU/GPU temperatures and system health, fire host-owned macros, and use your phone as a touchpad or keyboard — all over your LAN, paired once with a QR code and an explicit approval on the PC.

<p>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Android%208%2B%20%C2%B7%20Linux%20x86__64%20%C2%B7%20Windows%20x64-0A0F14?style=flat-square">
  <img alt="Host" src="https://img.shields.io/badge/host-Rust%20%2B%20eframe-1B2630?style=flat-square">
  <img alt="Status" src="https://img.shields.io/badge/status-private%20prototype-5EEAD4?style=flat-square">
</p>

> **Private prototype.** The core flows are implemented and tested locally; the Linux desktop app is built and smoke-tested on a KDE Wayland laptop. Windows runtime/hardware testing and broader Linux distro testing are still pending. See [Verification](#verification) and [Known limitations](#known-limitations).

## Screenshots

<table>
<tr>
<td align="center"><img src="docs/screenshots/desktop-host.png" alt="Deck Host desktop app with pairing QR" width="290"><br><sub><b>Deck Host</b> desktop app</sub></td>
<td align="center"><img src="docs/screenshots/system-live.png" alt="System page with live CPU, GPU, and sensor readings" width="190"><br><sub><b>System</b> — live sensors</sub></td>
<td align="center"><img src="docs/screenshots/usage.png" alt="Usage page with provider limit meters" width="190"><br><sub><b>Usage</b> — agent limits</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/macros.png" alt="Macros page with host-defined buttons" width="190"><br><sub><b>Macros</b> — host-owned buttons</sub></td>
<td align="center"><img src="docs/screenshots/touchpad.png" alt="Touchpad page" width="190"><br><sub><b>Touchpad</b> — pointer and scroll</sub></td>
<td align="center"><img src="docs/screenshots/keyboard.png" alt="Keyboard page with keys and shortcuts" width="190"><br><sub><b>Keyboard</b> — keys and shortcuts</sub></td>
</tr>
</table>

Captured on a OnePlus CPH2649 (Android 16). The Usage/Macros screens use clearly labelled `--dev` simulated readings; System shows real live sensors. The Deck Host window preview was captured in development loopback mode.

## Features

- **Live agent usage** — Claude, OpenCode Go, and Antigravity quotas normalized into used-percent windows with reset times, stale/error states, automatic host polling, and host-side manual refresh cooldowns.
  - Claude reads Claude Code's existing login; OpenCode Go reads the active credential from OpenCode's local store (or `OPENCODE_API_KEY`); Antigravity runs `agy usage --json`.
- **Real system telemetry** — CPU, memory, network, disk, uptime, and a CPU sparkline. Linux reads `/sys/class/hwmon` temperatures/fans plus best-effort `nvidia-smi` GPU data; Windows uses optional LibreHardwareMonitor.
- **Host-owned macros** — define `[[macros]]` in `macros.toml`; phones only receive metadata, never commands or arguments. Confirm dialogs, concurrency limits, busy protection, timeouts, process-tree termination, and bounded output tails are enforced on the host.
- **Touchpad + keyboard** — relative pointer movement, left/right click, two-finger scroll, drag lock, special keys, common shortcuts, and phone-keyboard text sending. Windows uses `SendInput`; Linux creates virtual `/dev/uinput` mouse and keyboard devices.
- **Configurable pages** — each phone chooses visible, ordered tabs and can add macro-group pages, stored locally in Android DataStore.
- **Secure LAN pairing** — QR or paste link, pinned TLS, per-device ECDSA key, explicit PC approval, and per-device scopes checked on every request.
- **One-click desktop host** — a native **Deck Host** window that starts the host itself, shows the pairing QR, handles **Approve/Deny**, lists paired phones, and needs no terminal. No cloud account, relay, or port forwarding.

## How it works

```text
Android app (Kotlin / Jetpack Compose)
        │  TLS 1.3 + protobuf over one LAN WebSocket (pairing, events, input)
        ▼
deck-host core (Rust)  ──  Claude / OpenCode Go / Antigravity adapters
        │              ──  native sensors (hwmon + nvidia-smi / LHM) and disks
        │              ──  macro runner, uinput / SendInput
        ▼
Deck Host desktop window (Rust + eframe/egui) — QR, approvals, paired phones
```

The phone pins the host certificate fingerprint from the QR, registers a non-exportable Android Keystore P-256 key, and signs a fresh challenge on every connection. Provider credentials never leave the PC. See [docs/security.md](docs/security.md) and [docs/protocol.md](docs/protocol.md).

## Run it

### Desktop app (recommended for users)

Build the one-click desktop artifacts from the repo root:

```bash
./scripts/build-desktop.sh
```

This builds the portable Linux release inside Debian 11 via Docker, packages an AppImage, and cross-builds the Windows GUI executable with mingw. Docker is needed for the portable Linux build and `x86_64-w64-mingw32-gcc` for the Windows cross-build; add `--linux-only` to skip Windows. Build outputs are written to `dist/` and are gitignored.

| Platform | Artifact | How to run |
|---|---|---|
| Linux | `dist/linux/Deck Host-x86_64.AppImage` | One-file AppImage. Rename it without spaces if convenient. Run directly; if FUSE is unavailable, use `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage`. |
| Linux | `dist/linux/deck-host` + `dist/linux/Deck Host.desktop` | Portable stripped GUI binary (glibc 2.31 ceiling) and `.desktop` launcher with `Terminal=false`. Double-click the launcher or run the binary. |
| Windows 10/11 x64 | `dist/windows/DeckHost-Setup.exe` | Per-user installer (no administrator rights): Start Menu shortcut, optional start at sign-in, uninstaller. Cross-built, not yet runtime-tested on Windows. |
| Windows 10/11 x64 | `dist/windows/DeckHost.exe` | Portable GUI-subsystem executable with the app icon and version info embedded; no install step. Cross-built, not yet runtime-tested on Windows. |

`./scripts/build-linux-portable.sh` rebuilds only the Linux portable binary and AppImage (`--no-appimage` skips the AppImage, `--appimage-only` repackages an existing binary). If Docker is unavailable, `./scripts/build-desktop.sh --host-linux-build` falls back to a host build, which links the host's newer glibc and is not portable to older distros.

#### First run

1. Launch **Deck Host**. It binds `0.0.0.0:47653`, creates its config/macros/identity in the standard data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\deck` on Windows), and shows a pairing QR plus copyable `deck://pair?...` link.
2. Allow **TCP 47653** on private networks if prompted (on Linux with UFW: `sudo ufw allow in on wlan0 to any port 47653 proto tcp`).
3. Open the Deck Android app on the same Wi-Fi, scan the QR (or paste the link), and click **Approve** on the pairing-request card in the Deck Host window.
4. Closing the window hides it and keeps the host running, so an already-paired phone can keep connecting. Use **Quit Deck Host** to stop it. Settings can turn background running off and start Deck Host when you sign in.

Advanced/testing flags for the desktop binary: `--data-dir <PATH>`, `--bind <ADDR>`, and `--dev`. The original terminal CLI (`deck-host`) remains available for development and scripted workflows.

### Android app (build from source)

Requirements: JDK 17 and Android SDK platform 36 / build-tools 36.0.0. The project uses the Gradle 9.3.1 wrapper.

```bash
cd android
./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

The debug APK is generated at `android/app/build/outputs/apk/debug/app-debug.apk`.

### CLI host (development)

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

`--dev` uses simulated usage, sensors, and input so pairing can be tested without credentials. Omit `--dev` for real providers, sensors, and input. See [docs/setup.md](docs/setup.md) for Windows/Linux host setup, provider configuration, firewall, and troubleshooting.

## Compatibility

| Platform | Status | Notes |
|---|---|---|
| **Android** | Built + tested | `minSdk 26` (Android 8.0+), `compileSdk`/`targetSdk` 36. JVM tests pass (130); USB device smoke passed on OnePlus CPH2649 (Android 16): install/cold launch, paste-link pairing, live Usage/System/Macros/Touchpad/Keyboard/Pages, foreground service, Forget/unpair. Camera QR scanning and same-LAN pairing are left for manual device verification. |
| **Linux x86_64** | Built + smoke-tested | Portable binary built in Debian 11 links no `GLIBC_` symbol newer than `GLIBC_2.30`. Intended for Ubuntu 20.04+, Debian 11+, Linux Mint 21+, RHEL/Rocky/Alma 9+, Fedora, Arch/Manjaro, openSUSE Leap 15.5+ with Wayland/X11 and OpenGL. Native sensors via hwmon/`nvidia-smi`; native input via `/dev/uinput` (needs write access; ACL/`input` group). Tested on CachyOS KDE Wayland, not on every listed distro. Not covered: older glibc (Ubuntu 18.04, Debian 10, RHEL 8), ARM64, headless/no-OpenGL, Alpine/musl-only. |
| **Windows 10/11 x64** | Cross-built; Wine smoke only; runtime pending | `DeckHost.exe` is a stripped PE32+ GUI-subsystem executable with embedded icon, version info and manifest, importing only standard Windows/UCRT DLLs. `DeckHost-Setup.exe` is a per-user NSIS installer. Wine (not Windows) results are in `docs/compatibility.md`. Real Windows MSVC builds, Firewall, `SendInput`, and LibreHardwareMonitor have not been run here. |

## Verification

```bash
./scripts/check.sh
```

The full check runs Rust formatting and Clippy, workspace tests (**177 Rust tests** at the last run, including desktop helpers and host integration tests over real TLS WebSocket), the Windows GNU target checks when `x86_64-w64-mingw32-gcc` is available, Android JVM tests (**130 tests**), and builds the debug APK, printing its path/size/SHA-256.

Other verified baselines:

- Host integration tests cover real TLS pair/auth/watch/refresh/macro/input flows, scope enforcement, protocol failures, usage adapters with local fixtures, and secret redaction.
- A real-device USB smoke test verified install/cold launch, link pairing, notification permission, foreground service, live dev Usage/System/Macros/Touchpad/Keyboard/Pages screens, a dev macro run, and Forget/unpair.
- The Linux desktop host was visually launched on this KDE Wayland desktop in development loopback mode (QR, copyable link, running status).
- Linux live mode auto-read the local OpenCode Go credential and displayed real limits without an environment variable; native hwmon/NVIDIA sensors showed real CPU/GPU temperatures; `/dev/uinput` created `Deck Virtual Mouse` and `Deck Virtual Keyboard` devices.

See [docs/ui-review.md](docs/ui-review.md) and [docs/smoke-test.md](docs/smoke-test.md) for the detailed UI record and manual hardware checklist.

## Known limitations

- **Prototype, not hardened release:** no auto-update, tray/start-at-login, host-side revoke UI, or code-signed Windows installer yet. Device revocation is a manual `devices.json` edit with the host stopped ([docs/security.md](docs/security.md)).
- **LAN only:** no remote relay or VPN built in. Phone↔PC traffic stays on the local network; the host itself makes outbound HTTPS requests to configured Claude and OpenCode usage APIs and optionally runs local `agy`/`nvidia-smi`.
- **Windows runtime unverified:** the `.exe` is carefully cross-built and PE-checked, but has not been launched on Windows in this environment.
- **Linux compatibility is inferred across distros:** the AppImage/portable binary was smoke-tested on the development KDE Wayland desktop; specific distro/desktop combos still need real-world runs. AppImage may need FUSE or `APPIMAGE_EXTRACT_AND_RUN=1`.
- **Touchpad drag lock:** if the connection drops or the app is killed mid-drag, left-button-up cannot be delivered; after reconnecting tap **Left** once to clear a held button.
- **Linux keyboard text:** real Linux keystrokes are US-layout printable ASCII plus newline/tab (uinput has no Unicode codepoint event); special keys, shortcuts, and touchpad input work normally.
- **Third-party usage APIs may change:** Claude's usage endpoint is a community-discovered OAuth interface and OpenCode/Antigravity outputs can evolve. Adapters fail visibly (`STALE`/`ERROR`/`AUTH_REQUIRED`/`UNAVAILABLE`) and never fabricate data.
- **Kernel/Hardware requirements:** Linux live input needs write access to `/dev/uinput`; Linux temperatures come from hwmon (NVIDIA telemetry from `nvidia-smi` when installed); Windows temperatures/fans need LibreHardwareMonitor with its local web server enabled.

## Repository layout

```text
protocol/deck/v1/deck.proto        Shared protobuf wire contract
crates/protocol/                   deck-protocol Rust crate (prost types)
crates/host/                       deck-host library, CLI, adapters, tests
crates/desktop/                    deck-desktop eframe/egui host window
android/                           Kotlin + Jetpack Compose app
docs/screenshots/                  README screenshots
docs/                              Protocol, setup, security, development, UI review, smoke test
examples/                          Example config.toml and macros.toml
packaging/linux/                   Icon + Debian 11 portable Docker build
scripts/check.sh                   Full Rust + Android verification
scripts/build-desktop.sh           Portable Linux AppImage + Windows exe builds
scripts/build-linux-portable.sh    Debian 11 Linux binary + AppImage pipeline
```

## Documentation

- [docs/setup.md](docs/setup.md) — host setup, provider credentials, firewall, Android install, pairing, troubleshooting.
- [docs/security.md](docs/security.md) — threat model, pairing/auth, scopes, credential handling, limitations, lost-phone steps.
- [docs/protocol.md](docs/protocol.md) — wire envelope, handshake, transcripts, streams, errors.
- [docs/development.md](docs/development.md) — toolchains, commands, architecture, build pipeline, follow-ups.
- [docs/ui-review.md](docs/ui-review.md) — Apple-design polish record for the Android app and Rust PC interfaces.
- [docs/smoke-test.md](docs/smoke-test.md) — manual real-hardware verification checklist.
- [docs/superpowers/specs/2026-12-19-deck-prototype.md](docs/superpowers/specs/2026-12-19-deck-prototype.md) — approved prototype specification.
