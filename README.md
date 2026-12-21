# Open Deck

<p align="center">
  <img src="docs/brand/open-deck-lockup-on-ink.png" alt="Open Deck" width="600">
</p>

<p align="center">
  <a href="https://github.com/Caneroma/deck/actions/workflows/ci.yml"><img src="https://github.com/Caneroma/deck/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status: build and checks on main"></a>
  <a href="https://github.com/Caneroma/deck/releases"><img src="https://img.shields.io/github/v/release/Caneroma/deck?include_prereleases&label=release" alt="Latest release on GitHub"></a>
  <a href="#licence"><img src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue" alt="Licence: MIT OR Apache-2.0"></a>
  <a href="#status"><img src="https://img.shields.io/badge/status-first%20release%200.1.1-4d7c0f" alt="Status: first release 0.1.1"></a>
</p>

<p align="center">
  <a href="#quick-start"><img src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20any%20phone%20browser-informational" alt="Platforms: Linux, Windows and any phone browser"></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/built%20with-Rust-B7410E?logo=rust&logoColor=white" alt="Built with Rust"></a>
  <a href="https://ko-fi.com/rijhanbhatia"><img src="https://img.shields.io/badge/Ko--fi-support%20the%20project-FF5E5B?logo=kofi&logoColor=white" alt="Support on Ko-fi"></a>
</p>

<p align="center"><b>Your PC, on your phone. Local, free, no account.</b></p>

Version **0.1.1**, first public release.

Open Deck is a free, local-first alternative to Stream Deck and touchpad apps. It turns a phone or
tablet into a control panel for your PC: buttons, media keys, a touchpad, a keyboard and live readings.

## What it is

- **A PC app** for Linux (AppImage, Debian package, tarball) and Windows (installer or portable exe). You make
  buttons, choose pages and watch the readings there.
- **A browser client** that the PC app serves to any modern browser on the same network. Open the page on a
  phone or tablet. There is no app to install on the phone.
- **Local only.** No cloud, no account, no relay. Traffic stays on your Wi-Fi, over TLS with a certificate the
  PC makes for itself and the phone pins from the QR code.
- **A weaker trust model in browsers.** Browsers do not pin that certificate, so they show a warning once per
  browser. That is weaker than a pinned native app, and the warning is there for a reason: approve only the link you
  have just opened from your own PC window.

## Features

<table>
<tr>
<td align="center"><img src="docs/screenshots/web-usage.png" alt="Usage page in the browser client with simulated data" width="200"><br><sub><b>Usage meters.</b> Claude and OpenCode Go limits, with reset times.</sub></td>
<td align="center"><img src="docs/screenshots/web-system.png" alt="System page in the browser client with simulated readings" width="200"><br><sub><b>System monitor.</b> CPU, GPU, memory and disk.</sub></td>
<td align="center"><img src="docs/screenshots/web-macros.png" alt="Macros page in the browser client" width="200"><br><sub><b>Macros.</b> Buttons made on the PC.</sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/web-media.png" alt="Media page with the volume wheel" width="200"><br><sub><b>Media control.</b> Title, artwork, transport and a volume wheel.</sub></td>
<td align="center"><img src="docs/screenshots/web-keyboard.png" alt="Keyboard page in the browser client" width="200"><br><sub><b>Keyboard.</b> Text, special keys and shortcuts.</sub></td>
<td align="center"><img src="docs/screenshots/web-settings.png" alt="Settings sheet in the browser client" width="200"><br><sub><b>Settings.</b> Colour theme, connection and touchpad speed.</sub></td>
</tr>
</table>

- **Usage meters.** Claude, OpenCode Go and Antigravity show how much of each limit is used and when it resets.
  The PC asks the providers only while a phone is on the Usage page.
- **System monitor.** CPU load and temperature, GPU where the PC reports one, memory, disk space and network speed.
- **Macros.** Four kinds: a program, a web link, a key combination and a script. A web link macro shows the site's
  icon, which the PC converts to PNG when you save it. A phone sees only a macro's name, icon and colour.
  Commands and script text stay on the PC.
- **Media control.** Title, artist, artwork and position of what the PC is playing, with play, pause, next,
  previous, seek, shuffle, repeat, volume and mute.
- **Touchpad, keyboard and volume wheel.** Pointer movement, clicks, two-finger scrolling, drag lock, text entry,
  special keys, shortcuts, media keys and a volume wheel on the media page.
- **PC-owned page layout.** The Pages section on the PC turns pages on or off and sets their order. The phone
  follows that layout.
- **PC power controls.** Power off, suspend and restart exist as a separate grant. The grant is off by default,
  and you switch it on per paired phone in the PC window. Pairing never grants it.
- **In-app updates.** A sidebar section checks for a new version and installs it with one click. See
  [Updates](#updates).

<table>
<tr>
<td align="center"><img src="docs/screenshots/desktop-connect.png" alt="The Connect section of the Open Deck PC window with the pairing QR code" width="440"><br><sub><b>PC window: Connect.</b> Scan the code with the phone camera, then approve the pairing here.</sub></td>
<td align="center"><img src="docs/screenshots/desktop-macros.png" alt="The Macros section of the PC window with three example macros" width="440"><br><sub><b>PC window: Macros.</b> Edit the buttons that every paired phone shows.</sub></td>
</tr>
</table>

The browser screenshots use simulated readings and example names. They are not a real PC.

## Status

**Project state.** Version 0.1.1 is the first public release. The repository is public, and the apps are published on the
Releases page from the tagged build once its checks pass. There is no store listing.

**Working and tested here**

- The Linux desktop app, run in unprivileged containers on a virtual display.
- The browser client in headless Chromium, and by hand on one Android phone browser (pairing, pages and macros; not every page was exercised).

**Not verified**

- The Windows app on a real Windows computer (it was run under Wine only, which is not Windows).
- Windows media, keyboard input and firewall prompts.
- Windows power actions and the Linux power path on real hardware.
- Real iPhone Safari.
- A real GitHub update download and install.
- Home screen app mode on a phone.

**Not possible**

- Waking a sleeping PC from a browser. Wake-on-LAN needs a packet that a browser cannot send.

The dated record is in [docs/compatibility.md](docs/compatibility.md), and the hands-on checklist is in
[docs/smoke-test.md](docs/smoke-test.md).

## Quick start

1. **Download** the files for your system from the Releases page of this repository, once a release is published.
2. **Open the PC app** and keep its window open. It shows a QR code.
3. **Scan the code** with the phone or tablet camera. The browser opens the pairing page. Then click **Approve**
   on the request in the PC window. Nothing is paired until you approve it.

**The certificate warning.** The first visit shows a browser warning about the PC's certificate. It appears because
the PC made the certificate itself. Continue only from the link you have just opened from the Open Deck window.
Full steps are in [docs/setup.md](docs/setup.md#use-open-deck-in-a-browser).

### Install notes

- **Linux AppImage.** Make the file executable and run it:
  `chmod +x DeckHost-x86_64.AppImage && ./DeckHost-x86_64.AppImage`.
- **Windows.** Run `DeckHost-Setup.exe`. It installs for your user only and needs no administrator rights.
  A portable `DeckHost.exe` is also built.
- **Debian and Ubuntu family.** `sudo apt install ./deck-host_0.1.1_amd64.deb`. It also installs the input access
  rule for the touchpad and keyboard.
- **Any Linux distribution.** Unpack the tarball and run `./install.sh`. It installs without root into `~/.local`.

Details and the checksum files are in [docs/setup.md](docs/setup.md#0-desktop-app).

### Where data lives

- **Windows:** `%LOCALAPPDATA%\deck\`
- **Linux:** `~/.local/share/deck/`

The data folder holds the config, the buttons file, the PC's certificate and the paired devices list. Provider
logins stay on the PC, and they are never sent to a phone.

## Updates

Updates are in the sidebar. Open **Updates** (or press Ctrl+5) to see the version you have, check for a new
one and install it.

- The app checks at most once a day while it is open, and shows a banner when a newer version exists.
- Every release has a signed list of file checksums. The app installs an update only after the signature and the
  file's checksum both check out.
- Nothing installs without a click. On a Linux AppImage the new file replaces the old one and the old file is kept
  as a backup. On Windows the installer opens only after a second click.
- A build without the signing key set up says so and downloads nothing.

The rules are in [docs/setup.md](docs/setup.md#updates) and [docs/security.md](docs/security.md#update-checks-and-trust).

## Security

Open Deck is built for your own network. Provider tokens, keys and anything you type stay on the PC. Each pairing
needs a single-use code and your approval, and each phone or browser has its own key with its own permissions.
Macros run with a fixed list of arguments and never through a shell.

The plain-words summary is in [docs/security.md](docs/security.md). The full threat model, the pairing gates,
the scopes and the limits are there too.

## Documentation

- [Setup guide](docs/setup.md): install, pairing, the browser client, providers and troubleshooting.
- [Security](docs/security.md): threat model, pairing, scopes, credentials and limits.
- [Protocol](docs/protocol.md): the wire format and the messages.
- [Compatibility](docs/compatibility.md): which systems were run, and what happened.
- [Smoke test](docs/smoke-test.md): the checklist for real hardware.
- [Releasing](docs/releasing.md): versions, signing and the release workflow.
- [Development](docs/development.md): toolchains, tests and architecture.
- [Brand](docs/brand.md): the mark, the lockup and the palette (ink `#0b0c0a`, cream, lime `#dafa9c`).
- [Changelog](CHANGELOG.md).

## Build from source

Requirements: Rust stable (1.100.1 is pinned) and Node 22 for the web client tests. Docker is used for the Linux
packages and the browser checks.

```bash
export PATH="$HOME/.cargo/bin:$PATH"

# Rust format, lint and tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Web client tests
node --test 'web/test/**/*.test.js'

# Everything in one go
./scripts/check.sh

# Desktop artifacts: Linux AppImage, .deb, tarball, Windows exe and installer (outputs go to dist/)
./scripts/build-desktop.sh --no-smoke

# A development host with simulated readings
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

The full command list is in [AGENTS.md](AGENTS.md#commands).

## Contributing

This project is run by its owner. Read [AGENTS.md](AGENTS.md) before you change anything. It sets out
the layout, the toolchains, the security rules and the test gates. [docs/development.md](docs/development.md)
explains the workflow.

## Support the project

Open Deck is free and made in spare time. If it is useful to you, you can support the work on
[Ko-fi](https://ko-fi.com/rijhanbhatia). No pressure, and the project works the same either way.

## Licence

The code is dual licensed under the MIT License ([LICENSE-MIT](LICENSE-MIT)) or the Apache License,
Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), at your option. Fonts, brand artwork and third-party crates
keep their own terms, listed in [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). The Open Deck name and
logo are not covered by these licences.

Built with Rust. Rust and the Rust logo are trademarks of the Rust Foundation.
