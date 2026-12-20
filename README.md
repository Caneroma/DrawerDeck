# Open Deck

<p align="center">
  <img src="docs/brand/open-deck-lockup-on-ink.png" alt="Open Deck" width="600">
</p>

Open Deck is a private controller for your PC. An Android phone pairs with the Open Deck window on the PC, on the same local network. The phone shows usage limits for Claude, OpenCode Go and Antigravity, shows CPU, GPU, memory, disk and network readings, runs macros that you make on the PC, shows what the PC is playing and controls it, and works as a touchpad and keyboard. The PC is the place where macros and the page layout are set, and the phone follows it. Pairing uses a QR code and an approval on the PC. There is no cloud account and no relay.

<p>
  <img alt="Platform" src="https://img.shields.io/badge/platform-Android%208%2B%20%C2%B7%20Linux%20x86__64%20%C2%B7%20Windows%20x64-0B0C0A?style=flat-square">
  <img alt="Host" src="https://img.shields.io/badge/host-Rust%20%2B%20eframe-151613?style=flat-square">
  <img alt="Status" src="https://img.shields.io/badge/status-private%20prototype-DAFA9C?style=flat-square">
</p>

> **Private prototype.** The phone app was run on one OnePlus phone for parts of its screens, in portrait and landscape. The Linux artifacts were started in headless containers on distribution images. The Windows executable has run only under Wine, which is not Windows. See [Verification](#verification) and [Known limitations](#known-limitations).

Names: the phone app and the PC app are both **Open Deck**. File names, commands, paths and identifiers keep their earlier names (for example `DeckHost-x86_64.AppImage`, `deck-host`, `deck://pair` and `~/.local/share/deck`).

## Screenshots

### Current design (pending)

Screenshots of the current design are pending. They will show the Connect, Macros, Pages and Settings sections of the
Open Deck window, and the phone's Macros, Media and Settings. They will be added after a run on a device and a desktop
session.

### First prototype screenshots (old design)

These captures show the first prototype and are kept as a record.

<table>
<tr>
<td align="center"><img src="docs/screenshots/desktop-host.png" alt="Desktop window from the first prototype" width="290"><br><sub><b>Desktop</b> window (first prototype)</sub></td>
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

- **Usage limits.** Claude, OpenCode Go and Antigravity limits are shown as used-percent windows with reset times. The host asks providers only while a phone is on the Usage page. A provider that is not installed or not signed in shows a compact **Not available** row with the reason. Each card has a refresh icon. Manual refresh of one provider is allowed once per 60 seconds. See [Usage polling](docs/setup.md#usage-polling-rate-limits-and-missing-providers).
- **System readings.** Essentials come first: CPU load with a sparkline and its temperature, GPU (only when the host reports GPU data), memory, a Disk space card with a Volumes drop-down, network rates, and a footer with the host name, operating system and uptime. Other sensors (individual cores, fans, clocks, power, voltages) are grouped by hardware in one collapsed card. Linux reads `/sys/class/hwmon` and `nvidia-smi`. Windows reads LibreHardwareMonitor when it runs with its web server enabled.
- **Macros, made on the PC.** Macros are made in the Macros section of the Open Deck window: key combinations, web links, programs and scripts. A script runs with sh, bash, python, PowerShell, cmd or AutoHotkey, whichever the PC has installed. The list is saved to `macros.toml`, and every paired phone shows it live. A new install has no macros. The phone shows macros as a key grid with a run strip, and it receives only a name, a description, a group, an icon, a colour and a state. Keys, links, commands and script text stay on the PC.
- **Media.** Shows the title, artist, album, artwork, position and the player that is active. It fits one screen in portrait and landscape. It has play and pause, next and previous, seek, shuffle, repeat, volume and mute, and players are chosen from a dropdown. It reads the desktop's media session: MPRIS on Linux and media sessions on Windows. See [Media control](docs/setup.md#linux-media-control).
- **Touchpad and keyboard.** Relative pointer movement, left and right click, two-finger scroll and drag lock. The keyboard page has a text field, special keys, shortcuts and a Media group. Windows uses `SendInput`. Linux creates virtual `/dev/uinput` mouse and keyboard devices.
- **Bottom bar and icon tabs.** One tab per enabled page in portrait, with a side rail in landscape. Settings is the last item, with a dot that shows the connection. There is no header row. When the PC is out of reach, a banner shows at the top of the page.
- **Pages set on the PC.** The Pages section of the Open Deck window turns pages on or off and sets their order. The phone follows that layout live, and it uses the default order when the PC is too old to send one.
- **Phone settings.** One Settings sheet holds the colour theme, mouse pointer speed (0.5x to 2.5x), natural scroll, haptic feedback, keep screen on, the read-only list of pages, and About. About shows the PC name and Forget this PC. Pull down on Usage, System, Macros or Media to refresh that page.
- **Colour themes.** Ten dark themes on the phone and on the PC: Deck (the default), GitHub Dark, GitHub Dark Dimmed, Catppuccin Mocha, Dracula, Nord, Tokyo Night, Gruvbox Dark, Rosé Pine and One Dark. Each device keeps its own choice.
- **Pairing.** Scan the QR code or paste the `deck://pair?...` link on the phone. The PC must approve each request. Each phone has its own key, and every request checks the scopes granted to that phone. See [docs/security.md](docs/security.md).
- **Removing phones.** The desktop window lists paired phones. Remove one phone, or **Remove all** when two or more are paired. Removed phones lose their live connection and cannot sign in again.
- **Discovery on the local network.** The host advertises itself with mDNS (`_deck._tcp.local.`). A paired phone that cannot reach its saved address looks for the PC by its host id and tries the addresses it finds. Certificate pinning still applies. See [Discovery and its limits](docs/setup.md#discovery-and-its-limits).
- **Desktop app.** One window starts the host, shows the pairing QR code, handles approvals, shows a Checks card, lists paired phones and holds the Macros, Pages and Settings sections. Ctrl+1 to Ctrl+4 switch between Connect, Macros, Pages and Settings. Wide windows use two columns. The PC name defaults to the computer's name, and it can be changed in Settings. Closing the window keeps the host running when that setting is on. Start at login is off by default.

## How it works

```text
Open Deck (Android, Kotlin / Jetpack Compose)
        │  TLS 1.3 + protobuf over one LAN WebSocket (pairing, events, input, media)
        │  mDNS (_deck._tcp) finds the PC when its address changes
        ▼
deck-host core (Rust)  ──  Claude / OpenCode Go / Antigravity adapters
        │              ──  native sensors (hwmon + nvidia-smi / LHM) and disks
        │              ──  media service (MPRIS, Windows media sessions, volume)
        │              ──  macro runner, uinput / SendInput
        ▼
Open Deck desktop window (Rust + eframe/egui): QR, approvals, paired phones, checks, macros, pages, settings
```

The phone pins the host certificate fingerprint from the QR code. It registers a non-exportable Android Keystore P-256 key and signs a fresh challenge on every connection. Provider credentials stay on the PC. See [docs/security.md](docs/security.md) and [docs/protocol.md](docs/protocol.md).

## Run it

### Desktop app (Open Deck)

Build the desktop artifacts from the repository root:

```bash
./scripts/build-desktop.sh --no-smoke
```

The Linux binaries are built inside a Debian 11 container through Docker, so they run on older glibc versions. The Windows executable is cross-built with `x86_64-w64-mingw32-gcc`, and the Windows installer is built in a Debian 12 container with NSIS. Use `--linux-only` to skip Windows. The outputs go to `dist/`, which is not committed. The script prints each file name, size and SHA-256 at the end.

The files keep the names below. Only the text inside the apps says Open Deck.

| Platform | File | How to use it |
|---|---|---|
| Linux x86_64 | `dist/linux/DeckHost-x86_64.AppImage` | One file. Make it executable (`chmod +x`) and run it. If FUSE is not available, run `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage`. The launcher checks for the desktop libraries first and explains what is missing. |
| Linux (Debian, Ubuntu, Mint) | `dist/linux/deck-host_0.1.0_amd64.deb` | Install with `sudo apt install ./deck-host_0.1.0_amd64.deb`. The package declares its library dependencies, adds a menu entry, and installs the udev rule and the modules-load file for input access. |
| Linux (any distribution, no root) | `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | Unpack it and run `./install.sh`. It installs into `~/.local` and does not use sudo. `./uninstall.sh` removes the files. The installer does not check for desktop libraries and does not install the udev rule. |
| Linux | `dist/linux/deck-host` | The plain binary. It needs the desktop libraries already installed and does not check for them. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost-Setup.exe` | Per-user installer. It needs no administrator rights. It installs into `%LOCALAPPDATA%\Programs\Deck Host`, adds an Open Deck Start Menu shortcut, and has an optional start at sign-in. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost.exe` | Portable copy. It has no installer step. It is a GUI program, so no console window opens. |

The AppImage and the Windows files have `.sha256` sidecar files. `./scripts/build-linux-portable.sh` rebuilds only the Linux artifacts. If Docker is not available, `./scripts/build-desktop.sh --host-linux-build` builds a binary on the host. That binary links the host's newer glibc and will not start on older distributions. It also produces no AppImage, `.deb` or tarball.

#### First run

1. Start **Open Deck**. It listens on `0.0.0.0:47653`, creates its settings and files in the data directory (`~/.local/share/deck` on Linux, `%LOCALAPPDATA%\deck` on Windows), and shows a pairing QR code and a copyable `deck://pair?...` link.
2. Read the **Checks** card. It has three rows:
   - **Phone connection.** Warns when the host is bound to loopback only, so phones cannot reach it.
   - **Mouse and keyboard control.** On Linux, a row with a **Fix** button appears when `/dev/uinput` is missing or not writable. Click **Fix** and approve the system prompt. The window runs a short fixed script through `pkexec`, then restarts the host. The script and what it grants are in [docs/setup.md](docs/setup.md#linux-the-fix-button-input-access) and [docs/security.md](docs/security.md#linux-input-helper-pkexec).
   - **Firewall.** Warns when `firewalld` or `ufw` is running and TCP 47653 is not open. The row shows the command to open the port.

   When every row is fine, the card shows only **Ready to pair**.
3. Allow TCP 47653 on private networks if the firewall asks. Allow UDP 5353 as well if you want phones to find the PC automatically.
4. Open Open Deck on the phone on the same Wi-Fi. Scan the QR code or paste the link, then click **Approve** on the pairing request in the window.

#### Background and start at login

- Closing the window minimises it. The host keeps running, so a paired phone can still connect. This is the default. Turn it off in **Settings** if closing should stop the host.
- **Quit Open Deck** and Ctrl+Q always stop the host and release TCP 47653.
- **Start at login** is off by default. On Linux it writes `~/.config/autostart/deck-host.desktop`. On Windows it writes a value named `Deck Host` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The value keeps its older name so that existing installs are not orphaned. Both start the app with `--minimized`. The app minimises its window on the first frame, so the window may flash for a moment.
- Desktop settings are stored in `desktop.json` in the data directory. Its keys are `keep_running_on_close`, `start_at_login`, `theme_id` and `last_section`.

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

Only what [docs/compatibility.md](docs/compatibility.md) records is listed here.

| Platform | Status | Notes |
|---|---|---|
| Linux x86_64 artifacts | Run in headless containers | On 2026-12-20 the current build (portable binary, AppImage, tarball, and `.deb` on the Debian-family images) started, listened and drew its window on Ubuntu 20.04, 22.04 and 24.04, Debian 11 and 12, Fedora latest, openSUSE Leap 15.6 and Arch Linux: 31 PASS, 0 FAIL, 3 SKIPPED (the `.deb` on the non-Debian images). Headless Wayland runs passed on Ubuntu 24.04 and Fedora. Each run used a virtual display with software OpenGL. A PASS does not mean the app works on that distribution's desktop. The results and hashes are in [docs/compatibility.md](docs/compatibility.md). |
| Linux desktop sessions | Not tested | The container results were produced on the author's CachyOS KDE Wayland machine. No desktop session was exercised: no window manager, panel, tray, notifications or desktop-entry integration. |
| Windows 10 and 11 (x64) | Cross-built. Run under Wine only. | Under Wine 11.23 on Arch Linux, `DeckHost.exe` started and the installer's silent install and uninstall worked, in the 2026-12-20 run on the current `DeckHost.exe` and `DeckHost-Setup.exe`. Wine 8.0 and Wine 10.0 in Debian containers could not run the executable (older runs). Nothing has run on real Windows. |
| Android phone app | Built and unit tested | `minSdk 26`, `compileSdk` and `targetSdk` 36. Device checks are recorded in [docs/ui-review.md](docs/ui-review.md) and listed in [docs/smoke-test.md](docs/smoke-test.md). |

## Verification

```bash
./scripts/check.sh
```

The check script runs Rust formatting, Clippy with warnings treated as errors, the Rust workspace tests, the Windows GNU target checks, the Android JVM tests, and the debug APK build. It exits 0 only when every step passes. Its summary names each step and prints the APK path, size and SHA-256.

Test counts and artifact sizes: see docs/compatibility.md

What has been run, and where the record is:

- Host integration tests use real TLS WebSocket connections on loopback for pairing, authentication, watch streams, usage refresh, macros, input, media and device revocation.
- The Linux media backend was run once against a fake MPRIS player on a private session bus in a Debian 12 container (`packaging/verify/run-mpris-check.sh`). Real players, browsers and volume tools were not tested.
- The Windows media backend and the Windows executable were type-checked for the Windows target. Nothing media-related has run on Windows.
- The Linux artifacts were started in unprivileged containers with Xvfb and software OpenGL. The results and the commands are in [docs/compatibility.md](docs/compatibility.md).
- The Windows executable was started and its installer was run silently under Wine 11.23 on Arch Linux. Wine is not Windows.
- The phone app was installed on the owner's OnePlus CPH2649. The build from Task 7c was looked at in portrait and landscape for Usage, Macros, Media, System and Keyboard. Nothing else was looked at on the phone. The record, including what was not seen on the device, is in [docs/ui-review.md](docs/ui-review.md).
- The desktop window was captured under Xvfb in a container, including the two-column layout, the Macros, Pages and Settings sections, and the colour themes. Nothing was clicked on a real desktop.

See [docs/ui-review.md](docs/ui-review.md) and [docs/smoke-test.md](docs/smoke-test.md) for the design record and the manual checklist that remains.

## Known limitations

- **Prototype, not a release.** There is no auto-update and no code signing. The Windows installer does not check whether a copy of the app is already running.
- **Windows is unverified on Windows.** Neither the executable nor the installer has run on a real Windows machine. Firewall prompts, the Run value, media sessions, media keys and `SendInput` are unverified there.
- **Linux desktops.** Only the author's own machine was used, and only for container runs. The Fix button's polkit prompt has not been run on a desktop session.
- **The plain binary panics when a desktop library is missing.** The AppImage launcher checks for the libraries first and explains what is missing. The `.deb` declares its dependencies, so apt installs them. The plain binary and the tarball installer do not check, and a missing library makes the program panic instead of showing a message.
- **Linux input access needs a one-time permission.** The **Fix** button writes a udev rule and a module file, and it grants the active local user access to `/dev/uinput` through `pkexec`. Without the fix, the phone can still pair and read data, but it cannot move the mouse or press keys.
- **Media depends on what the desktop publishes.** Title, artwork and controls come from each player or browser tab. Netflix may refuse seeking. Volume and mute use `wpctl` or `pactl` on Linux and Core Audio on Windows. Without them, the host presses the volume keys, and it assumes each press changes the level by 5 percent. The real step depends on the desktop.
- **Discovery is best effort.** Client isolation on the router, blocked UDP 5353 or filtered multicast stop it from working silently. The saved addresses still work. See [Discovery and its limits](docs/setup.md#discovery-and-its-limits).
- **Touchpad drag lock.** If the connection drops or the app is killed mid-drag, the left button release cannot be sent. After reconnecting, tap **Left** once to clear a held button.
- **Linux keyboard text.** Typed text sent to Linux is limited to US-layout printable ASCII plus newline and tab, because uinput has no Unicode event. Special keys, shortcuts, media keys and the touchpad work through the same path.
- **Usage sources can change.** Claude's usage endpoint is an OAuth interface found by the community. OpenCode and Antigravity output can change too. An adapter that fails shows `STALE`, `ERROR`, `AUTH_REQUIRED` or `UNAVAILABLE`. It never shows invented numbers. Antigravity CLI 1.5.22 or newer is needed for usage.
- **Macros need only the macro run scope.** A paired phone with the macro run scope can run any macro defined on the PC, including hotkey macros, without the mouse and keyboard scope. Script macros run the code the PC owner wrote. The PC owner makes those macros. See [docs/security.md](docs/security.md).
- **Saving macros rewrites the file.** Saving from the Macros section writes `macros.toml` again, so comments written by hand are lost on the first save. The previous file is kept as `macros.toml.bak`.
- **Macro editor and Pages on Windows.** The macro editor, the Pages section, the PC name and the script interpreters have not been run on Windows. Windows and Super keys cannot be recorded in the key combination field.
- **Hardware sensors need setup.** Linux temperatures come from hwmon, and NVIDIA data needs `nvidia-smi`. Windows temperatures and fans need LibreHardwareMonitor with its web server enabled.
- **Most phone screens are not checked on a device.** The Task 7c build was looked at for Usage, Macros, Media, System and Keyboard only. Later changes, the Settings sheet, the pairing screens, the empty and error states, Touchpad, the Keyboard page with the keyboard open in landscape, rotation with drag lock held, font scale 1.3, and phones narrower than 360 dp are not checked on a device. The list is in [docs/smoke-test.md](docs/smoke-test.md).
- **The desktop window with the new brand is not checked on a real desktop.** The brand assets are generated and the window draws them in the container runs. The final rebuild is recorded in [docs/compatibility.md](docs/compatibility.md).

## Repository layout

```text
protocol/deck/v1/deck.proto        Shared protobuf wire contract
crates/protocol/                   deck-protocol Rust crate (prost types)
crates/host/                       deck-host library and terminal host: pairing, TLS server, usage,
                                   system, media, macros, input, health checks, discovery, tests
crates/desktop/                    deck-desktop (Open Deck) eframe/egui window: Connect, Macros, Pages and
                                   Settings sections, the macro editor, themes, Checks card, paired phones
android/                           Kotlin + Jetpack Compose app (Open Deck)
docs/                              Protocol, setup, security, development, UI review, smoke test,
                                   compatibility, brand
docs/brand/                        Brand image for this README
docs/screenshots/                  First-prototype screenshots (teal design)
examples/                          Example config.toml and macros.toml
packaging/brand/                   Processed Open Deck mark and lockup, size ladder, icon files, Android assets
packaging/linux/                   AppRun launcher, .deb build, tarball installer, udev rule, desktop entry, Dockerfile
packaging/windows/                 Resource file, manifest and NSIS installer script
packaging/verify/                  Container runners for the distro matrix, the Wine checks and the media check
packaging/fonts/                   Bundled fonts, OFL texts, and static font instances for the desktop
scripts/check.sh                   Full Rust and Android verification
scripts/build-desktop.sh           All desktop artifacts (Linux, Windows exe, Windows installer)
scripts/build-linux-portable.sh    Debian 11 Linux binary, AppImage, .deb and tarball
scripts/verify-linux-matrix.sh     Starts the Linux artifacts on distribution images
scripts/verify-windows-wine.sh     Runs the Windows exe and installer under Wine
scripts/process-brand.py           Builds the brand assets from the owner's logo files
scripts/gen-static-fonts.py        Static font weights for the desktop window
scripts/gen-gear-icon.py           Android settings gear icon
scripts/gen-refresh-icon.py        Android refresh icon
scripts/gen-media-icons.py         Android Media page icons
```

## Documentation

- [docs/setup.md](docs/setup.md): desktop app, first run, Checks card and the Linux input fix, provider setup, media, themes, firewall, discovery, Android install, pairing, troubleshooting.
- [docs/security.md](docs/security.md): threat model, pairing and authentication, scopes, credentials, media scopes and artwork rules, the Linux input helper, removing phones, limitations.
- [docs/protocol.md](docs/protocol.md): wire envelope, handshake, transcripts, streams (including media), errors, key names.
- [docs/development.md](docs/development.md): toolchains, commands, build pipeline, dependencies, architecture, follow-ups.
- [docs/compatibility.md](docs/compatibility.md): distribution matrix, Wine results, what was not tested.
- [docs/ui-review.md](docs/ui-review.md): the current design, and the earlier passes under "Previous passes".
- [docs/smoke-test.md](docs/smoke-test.md): manual checks that have not been run yet.
- [docs/brand.md](docs/brand.md): where the Open Deck brand files came from and how they are processed.
