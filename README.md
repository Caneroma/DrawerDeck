# Deck

**Your phone, in command of your PC.**

Deck is a private controller for your computer. An Android phone pairs with a small desktop host on the same Wi-Fi network and can show live Claude, OpenCode Go and Antigravity usage limits, show CPU and GPU readings, run macros that you define on the PC, and act as a touchpad and keyboard. Pairing uses a QR code and an approval on the PC. There is no cloud account and no relay.

<p>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Android%208%2B%20%C2%B7%20Linux%20x86__64%20%C2%B7%20Windows%20x64-0B0C0A?style=flat-square">
  <img alt="Host" src="https://img.shields.io/badge/host-Rust%20%2B%20eframe-151613?style=flat-square">
  <img alt="Status" src="https://img.shields.io/badge/status-private%20prototype-DAFA9C?style=flat-square">
</p>

> **Private prototype.** The core flows are implemented and tested. The phone app has been checked on one OnePlus phone for its first set of screens. The Linux artifacts have been started in headless containers on distribution images: the current build on Ubuntu 22.04, Debian 12 and Fedora, and an earlier build on eight images. The Windows executable has not been run on Windows. See [Verification](#verification) and [Known limitations](#known-limitations).

## Screenshots

The images below are from the first prototype, which used a teal palette. They do not show the current interface. New captures are pending a run on a device and a desktop session.

<table>
<tr>
<td align="center"><img src="docs/screenshots/desktop-host.png" alt="Deck Host desktop window from the first prototype" width="290"><br><sub><b>Deck Host</b> window (first prototype)</sub></td>
<td align="center"><img src="docs/screenshots/system-live.png" alt="System page from the first prototype" width="190"><br><sub><b>System</b> (first prototype)</sub></td>
<td align="center"><img src="docs/screenshots/usage.png" alt="Usage page from the first prototype" width="190"><br><sub><b>Usage</b> (first prototype)</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/macros.png" alt="Macros page from the first prototype" width="190"><br><sub><b>Macros</b> (first prototype)</sub></td>
<td align="center"><img src="docs/screenshots/touchpad.png" alt="Touchpad page from the first prototype" width="190"><br><sub><b>Touchpad</b> (first prototype)</sub></td>
<td align="center"><img src="docs/screenshots/keyboard.png" alt="Keyboard page from the first prototype" width="190"><br><sub><b>Keyboard</b> (first prototype)</sub></td>
</tr>
</table>

The first-prototype captures were taken on a OnePlus CPH2649 (Android 16). The Usage and Macros screens used `--dev` simulated readings. The desktop window preview was taken in development loopback mode.

## Features

- **Usage limits.** Claude, OpenCode Go and Antigravity limits are shown as used-percent windows with reset times. The host asks providers only while a phone is on the Usage page. Providers that are not installed or not signed in show a compact "Not available" row with the reason. See [Usage polling](docs/setup.md#usage-polling-rate-limits-and-missing-providers).
- **System readings.** CPU, memory, GPU, network, disks, uptime and CPU temperature. Linux reads `/sys/class/hwmon` and `nvidia-smi`. Windows reads LibreHardwareMonitor when it is running with its web server enabled.
- **Macros.** Each macro is defined in `macros.toml` on the PC. A macro has one of three kinds: `command` runs a program with fixed arguments, `hotkey` presses a key chord, and `url` opens an http or https link. The phone receives only a name, an icon, a colour and a state. It never receives the command, the keys or the link. The phone shows macros as a key grid with a run strip.
- **Touchpad and keyboard.** Relative pointer movement, left and right click, two-finger scroll, drag lock, a text field that sends typed text, special keys, shortcuts and a media keys group (previous, play or pause, next, volume up, volume down and mute). Windows uses `SendInput`. Linux creates virtual `/dev/uinput` mouse and keyboard devices.
- **Phone settings.** Pointer speed (0.5x to 2.5x), natural scroll, haptic ticks, and keep screen on. The settings sit in the Pages and settings sheet.
- **Pages.** Each phone chooses which tabs appear and in what order. Macro groups can have their own pages. The layout is stored on the phone.
- **Landscape and compact layouts.** Phones use a bottom tab bar in portrait and a side rail in landscape. The touchpad and keyboard have their own landscape arrangements.
- **Pairing.** Scan the QR code or paste the `deck://pair?...` link. The PC must approve each request. Each phone has its own key, and every request checks the scopes granted to that phone. See [docs/security.md](docs/security.md).
- **Removing a phone.** The desktop window lists paired phones. Removing one closes its live connection and stops it from signing in again. The phone shows "Forget this PC" when the PC no longer recognises it.
- **Discovery on the local network.** The host advertises itself with mDNS (`_deck._tcp.local.`). A paired phone that cannot reach its saved address looks for the PC by its host id and tries the addresses it finds. Certificate pinning still applies. See [Discovery and its limits](docs/setup.md#discovery-and-its-limits).
- **Desktop app.** One window starts the host, shows the pairing QR code, handles approvals, lists paired phones and shows a Checks card. Closing the window keeps the host running in the background when that setting is on. Start at login is off by default.

## How it works

```text
Android app (Kotlin / Jetpack Compose)
        │  TLS 1.3 + protobuf over one LAN WebSocket (pairing, events, input)
        │  mDNS (_deck._tcp) finds the PC when its address changes
        ▼
deck-host core (Rust)  ──  Claude / OpenCode Go / Antigravity adapters
        │              ──  native sensors (hwmon + nvidia-smi / LHM) and disks
        │              ──  macro runner, uinput / SendInput
        ▼
Deck Host desktop window (Rust + eframe/egui): QR, approvals, paired phones, checks
```

The phone pins the host certificate fingerprint from the QR code. It registers a non-exportable Android Keystore P-256 key and signs a fresh challenge on every connection. Provider credentials stay on the PC. See [docs/security.md](docs/security.md) and [docs/protocol.md](docs/protocol.md).

## Run it

### Desktop app

Build the desktop artifacts from the repository root:

```bash
./scripts/build-desktop.sh --no-smoke
```

The Linux binaries are built inside a Debian 11 container through Docker, so they run on older glibc versions. The Windows executable is cross-built with `x86_64-w64-mingw32-gcc`, and the Windows installer is built in a Debian 12 container with NSIS. Use `--linux-only` to skip Windows. The outputs go to `dist/`, which is not committed. The script prints each file name, size and SHA-256 at the end.

| Platform | File | How to use it |
|---|---|---|
| Linux x86_64 | `dist/linux/DeckHost-x86_64.AppImage` | One file. Make it executable (`chmod +x`) and run it. If FUSE is not available, run `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage`. The launcher checks for the desktop libraries first and explains what is missing. |
| Linux (Debian, Ubuntu, Mint) | `dist/linux/deck-host_0.1.0_amd64.deb` | Install with `sudo apt install ./deck-host_0.1.0_amd64.deb`. The package declares its library dependencies. It adds a menu entry and the udev rule for input access. |
| Linux (any distribution, no root) | `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. It installs into `~/.local` and does not use sudo. `./uninstall.sh` removes the files. The installer does not check for desktop libraries. |
| Linux | `dist/linux/deck-host` | The plain binary. It needs the desktop libraries already installed. Run it from a terminal or from a file manager. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost-Setup.exe` | Per-user installer. It needs no administrator rights. It installs into `%LOCALAPPDATA%\Programs\Deck Host`, adds a Start Menu shortcut, and has an optional start at sign-in. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost.exe` | Portable copy. It has no installer step. It is a GUI program, so no console window opens. |

Each artifact has a SHA-256 checksum next to it. The AppImage, the Windows executable and the Windows installer have `.sha256` sidecar files.

`./scripts/build-linux-portable.sh` rebuilds only the Linux artifacts. If Docker is not available, `./scripts/build-desktop.sh --host-linux-build` builds a binary on the host. That binary links the host's newer glibc and will not start on older distributions. It also produces no AppImage, `.deb` or tarball.

#### First run

1. Start **Deck Host**. It listens on `0.0.0.0:47653`, creates its settings and files in the standard data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\deck` on Windows), and shows a pairing QR code and a copyable `deck://pair?...` link.
2. Read the **Checks** card. It has three rows:
   - **Phone connection.** Warns when the host is bound to loopback only, so phones cannot reach it.
   - **Mouse and keyboard control.** On Linux, a row with a **Fix** button appears when `/dev/uinput` is missing or not writable. Click **Fix**, approve the system prompt, and the window restarts the host. The button runs a short fixed script through `pkexec`. The manual steps are in [docs/setup.md](docs/setup.md).
   - **Firewall.** Warns when `firewalld` or `ufw` is running and TCP 47653 is not open.
3. Allow TCP 47653 on private networks if the firewall asks. Allow UDP 5353 as well if you want phones to find the PC automatically.
4. Open the Deck app on the phone on the same Wi-Fi. Scan the QR code or paste the link, then click **Approve** on the pairing request in the window.

#### Background and start at login

- Closing the window minimises it. The host keeps running, so a paired phone can still connect. This is the default. Turn it off in **Settings** if closing should stop the host.
- **Quit Deck Host** and Ctrl+Q always stop the host and release TCP 47653.
- **Start at login** is off by default. On Linux it writes `~/.config/autostart/deck-host.desktop`. On Windows it writes a value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Both start the app with `--minimized`. The app minimises its window on the first frame, so the window may flash for a moment.
- Desktop settings are stored in `desktop.json` in the data directory.

Advanced flags for the desktop binary: `--data-dir <PATH>`, `--bind <ADDR>`, `--minimized` and `--dev`. The terminal host (`deck-host`) remains available for scripted use.

### Android app (build from source)

Requirements: JDK 17 and Android SDK platform 36 with build-tools 36.0.0. The project uses the Gradle 9.3.1 wrapper.

```bash
cd android
./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

The debug APK is written to `android/app/build/outputs/apk/debug/app-debug.apk`.

### Terminal host (development)

```bash
export PATH="$HOME/.cargo/bin:$PATH"
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

`--dev` uses simulated usage, sensors and input so that pairing can be tested without credentials. Without `--dev` the host uses real providers, sensors and input. See [docs/setup.md](docs/setup.md) for provider setup, firewall rules and troubleshooting.

## Compatibility

| Platform | Status | Notes |
|---|---|---|
| **Android 8.0 and later** | Built. Phone checked on one device for the first screens only. | `minSdk 26`, `compileSdk` and `targetSdk` 36. JVM tests run in the check script. A OnePlus CPH2649 (Android 16) was checked for the shell and the first screens: the tab bar and System tiles in portrait, and the shell, Usage, System and Keyboard layouts in landscape. The later features (settings sheet, media keys, macro kinds, usage not-available rows, discovery) have not been run on a device. |
| **Linux x86_64** | Started in headless containers | The current build (rebuilt for this pass) was started on Ubuntu 22.04, Debian 12 and Fedora latest: portable binary, AppImage, tarball, and `.deb` on the two Debian-family images. An earlier build was started on Ubuntu 20.04, 22.04 and 24.04, Debian 11 and 12, Fedora latest, openSUSE Leap 15.6 and Arch Linux latest. Each run used a virtual display with software OpenGL. A PASS does not mean the app works on that distribution's desktop. See [docs/compatibility.md](docs/compatibility.md). |
| **Linux desktop sessions** | Not tested on a session | No KDE, GNOME, XFCE or other session was run for the current build. An earlier prototype was started on the author's own KDE Wayland desktop. |
| **Windows 10 and 11 (x64)** | Cross-built. Not run on Windows. | `DeckHost.exe` and `DeckHost-Setup.exe` are built and checked for their resources. Under Wine 11 (not Windows), the executable started and the installer's silent install and uninstall worked. Wine 8.0 and Wine 10.0 in Debian containers could not run the executable. Nothing has run on real Windows. |

## Verification

```bash
./scripts/check.sh
```

The check script runs Rust formatting, Clippy with warnings treated as errors, the Rust workspace tests, the Windows GNU target checks, the Android JVM tests, and the debug APK build. It exits 0 only when every step passes. Its summary names each step and prints the APK path, size and SHA-256.

At the last full run for this pass: 296 Rust tests passed (`cargo test --workspace`), and 225 Android JVM tests passed in 25 suites (`testDebugUnitTest`, run with `--rerun`). The Linux and Windows runs are recorded in [docs/compatibility.md](docs/compatibility.md).

What has been run, and where the record is:

- Host integration tests use real TLS WebSocket connections for pairing, authentication, watch streams, usage refresh, macros, input and device revocation.
- The Linux artifacts were started in unprivileged containers with Xvfb and software OpenGL. The current build was checked on three images (12 rows pass, one row skipped), and an earlier build on eight. The results and the commands are in [docs/compatibility.md](docs/compatibility.md).
- The Windows executable was started and its installer was run silently under Wine 11.23 on Arch Linux. Wine is not Windows.
- The phone app was installed on one OnePlus phone and checked for the early layout work (see the Compatibility table for the exact screens). The record is in [docs/ui-review.md](docs/ui-review.md).
- The desktop window and its Checks card were screenshotted under Xvfb in a container. Nothing was clicked on a real desktop.

See [docs/ui-review.md](docs/ui-review.md) and [docs/smoke-test.md](docs/smoke-test.md) for the design record and the manual checklist that remains.

## Known limitations

- **Prototype, not a release.** There is no auto-update and no code signing. The installer does not check for a running copy of the app.
- **Windows is unverified on Windows.** Neither the executable nor the installer has run on a real Windows machine. Firewall prompts, the Run value, media keys and `SendInput` are unverified there.
- **The binary panics when a desktop library is missing.** The AppImage launcher checks for the libraries first and explains what is missing. The `.deb` declares its dependencies, so apt installs them. The plain binary and the tarball installer do not check, and a missing library makes the program panic instead of showing a message.
- **Linux input access needs a one-time permission.** The **Fix** button writes a udev rule and a module file, and it grants the active local user access to `/dev/uinput` through `pkexec`. The steps are in [docs/security.md](docs/security.md). Without the fix, the phone can still pair and read data, but it cannot move the mouse or press keys.
- **Discovery is best effort.** Client isolation on the router, blocked UDP 5353 or filtered multicast stop it from working silently. The saved addresses still work. See [Discovery and its limits](docs/setup.md#discovery-and-its-limits).
- **Touchpad drag lock.** If the connection drops or the app is killed mid-drag, the left button release cannot be sent. After reconnecting, tap **Left** once to clear a held button.
- **Linux keyboard text.** Typed text sent to Linux is limited to US-layout printable ASCII plus newline and tab, because uinput has no Unicode event. Special keys, shortcuts, media keys and the touchpad work through the same path.
- **Usage sources can change.** Claude's usage endpoint is an OAuth interface found by the community. OpenCode and Antigravity output can change too. An adapter that fails shows `STALE`, `ERROR`, `AUTH_REQUIRED` or `UNAVAILABLE`. It never shows invented numbers.
- **Hotkey macros need only the macro scope.** A paired phone with the macro run scope can trigger any hotkey macro defined in `macros.toml`, without the mouse and keyboard scope. The PC owner writes those macros. See [docs/security.md](docs/security.md).
- **Hardware sensors need setup.** Linux temperatures come from hwmon, and NVIDIA data needs `nvidia-smi`. Windows temperatures and fans need LibreHardwareMonitor with its web server enabled.
- **Phone layouts after the early screens are unchecked on a device.** The settings sheet, the macro key grid, the usage not-available rows and the discovery label have only been tested with unit tests and compilation.

## Repository layout

```text
protocol/deck/v1/deck.proto        Shared protobuf wire contract
crates/protocol/                   deck-protocol Rust crate (prost types)
crates/host/                       deck-host library, terminal host, adapters, discovery, tests
crates/desktop/                    deck-desktop eframe/egui host window, settings, Checks card
android/                           Kotlin + Jetpack Compose app
docs/screenshots/                  First-prototype screenshots (teal design)
docs/                              Protocol, setup, security, development, UI review, smoke test, compatibility
examples/                          Example config.toml and macros.toml
packaging/linux/                   AppRun launcher, .deb build, tarball installer, udev rule, desktop entry, icon
packaging/windows/                 Resource file, manifest and NSIS installer script
packaging/verify/                  Container runners for the distro matrix and the Wine checks
packaging/icons/, packaging/fonts/ Generated icons and the bundled fonts with their licences
scripts/check.sh                   Full Rust and Android verification
scripts/build-desktop.sh           All desktop artifacts (Linux, Windows exe, Windows installer)
scripts/build-linux-portable.sh    Debian 11 Linux binary, AppImage, .deb and tarball
scripts/verify-linux-matrix.sh     Starts the Linux artifacts on distribution images
scripts/verify-windows-wine.sh     Runs the Windows exe and installer under Wine
scripts/gen-icons.py               Regenerates the PNG and ICO icons
```

## Documentation

- [docs/setup.md](docs/setup.md): desktop app, first run, provider setup, firewall, discovery, Android install, pairing, troubleshooting.
- [docs/security.md](docs/security.md): threat model, pairing and authentication, scopes, credentials, the Linux input helper, removing phones, limitations.
- [docs/protocol.md](docs/protocol.md): wire envelope, handshake, transcripts, streams, errors.
- [docs/development.md](docs/development.md): toolchains, commands, build pipeline, dependencies, architecture, follow-ups.
- [docs/compatibility.md](docs/compatibility.md): distribution matrix, Wine results, what was not tested.
- [docs/ui-review.md](docs/ui-review.md): design record for the current pass and the previous prototype pass.
- [docs/smoke-test.md](docs/smoke-test.md): manual checks that have not been run yet.
