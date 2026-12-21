# Changelog

All notable changes to Open Deck are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Version numbers follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section for
a tag into the GitHub release notes, so each release heading must read `## [X.Y.Z] - YYYY-MM-DD`.

## [Unreleased]

No changes yet.

## [0.1.1] - 2026-12-21

0.1.1 is the first public release. v0.1.0 was prepared but never published.

First release. Open Deck is a PC app for Windows and Linux. It serves a browser client
that phones and tablets open over the local network, so nothing has to be installed on
the phone.

### Added

- PC app (`deck-host`, window name Open Deck): pairing with a QR code and explicit approval
  on the PC, a list of paired devices with removal, and "keep running" and "start at login"
  settings.
- One pairing link for phones and tablets. Scanning the QR code with the phone camera opens
  the browser pairing page. The PC window has a Copy pairing link button, and the command
  line prints the same link. A phone that is already paired shows a plain note.
- The iPhone Add to Home Screen hint on the pairing page, and a plain explanation of the
  browser certificate warning on the PC window, the pairing page and in the setup guide.
- Usage pages for Claude Code, OpenCode and Antigravity. The PC reads each provider's
  limits and reset times and keeps the last good values, marked as stale when they are old.
- System page with CPU, memory, disk, network, temperatures and GPU where the hardware
  exposes them. Linux reads hwmon and NVIDIA data. Windows reads LibreHardwareMonitor data.
- Macros: command, hotkey, web address and script buttons, kept on the PC and shown live on
  every paired device. A starter pack is included.
- Macro editor on the PC with page layout (pages, order and button placement).
- Site icons for every web address macro. The PC fetches the site's icon once, converts it
  to PNG and shows it on the PC window and in the browser client. Sites that offer only an
  SVG icon, or block the fetch, keep the text symbol.
- Grouped remote home in the browser client: cards for Monitor, Buttons, Media and Input,
  with live readings, macro keys, media controls, input shortcuts and a Settings row.
- Keyboard and touchpad pages in the browser client, with a landscape layout and a compact
  layout.
- Media page: play, pause, next, previous and volume. Linux uses MPRIS players and system
  volume. Windows uses system media sessions and Core Audio volume.
- PC power actions (shutdown and suspend) on the Linux and Windows backends.
- Automatic discovery of the PC on the local network.
- Browser settings: pointer sensitivity, natural scrolling, haptic feedback, keep the screen
  awake, and colour themes (ten themes, shared with the PC window).
- Full-screen button in the browser client.
- In-app updates. An **Updates** section in the PC window (sidebar, Ctrl+5) shows the running
  version, the last check, a manual check, an automatic check switch (at most once a day) and
  the first 20 lines of the release notes. A dot on the sidebar entry means a newer signed
  release is known. A banner appears above every section while an offer is pending, with
  Later and View update.
- One step to update, and nothing installs without a click. A Linux AppImage is verified, put
  beside the running file with the old one kept as `<name>.previous`, and **Restart now** starts
  the new one. A Windows download runs the installer after a second click. Other Linux installs
  get the verified tarball saved to the data folder, with its path shown.
- Downloads are used only when `SHA256SUMS` and `SHA256SUMS.sig` are in the release and the
  signature verifies with the key built into the app. Builds with the placeholder key say
  that updates are not set up yet.
- Linux packages: an AppImage, a `.deb` package and a tarball with per-user install and
  uninstall scripts. The Linux build runs in a Debian 11 container, so it runs on older
  distributions.
- Windows packages: `DeckHost.exe` and a per-user installer, `DeckHost-Setup.exe`, which
  needs no administrator rights.
- Release pipeline: one version file with a version check, continuous integration for Rust
  and the web client, and a release workflow that builds every asset, signs `SHA256SUMS`
  and publishes a draft release that is then published.

### Changed

- The PC app is the place where buttons are made. Phones and browsers show what the PC has
  and run it on the PC.
- A paired phone that pairs again replaces its old record. Last seen time is kept.
- Idle media players are removed from the media list.
- Cards on the Usage and System pages have equal heights. The notice about the latest macro
  run goes away on its own.
- Sharper corner radii across the browser client.

### Removed

- The `deck://` app link. The QR code and the pairing card carry only the browser pairing
  link, so Copy app link and the app handoff are gone.
- The Wake button in the browser client. The PC power controls and wake target records remain.

### Security

- Host credentials (the Claude Code OAuth token, the OpenCode API key and the output of the
  Antigravity CLI) are never sent to phones or browsers and are never logged.
- Pairing needs a single-use, unexpired QR token, a device signature and an explicit approval
  on the PC. Failures give a generic message that does not say which check failed.
- The browser trusts only the PC certificate whose SHA-256 fingerprint matches the one in the
  pairing link. The browser device key is a non-extractable ECDSA P-256 key.
- Every request and input event is checked against the scopes the device was granted.
- Macros run with explicit argument lists, never through an implicit shell. Phones see a
  macro's label and icon, not its command, arguments, working directory or environment.
- Provider requests do not follow redirects and time out after 15 seconds.
- Update downloads are checked against a `SHA256SUMS` file whose ECDSA P-256 signature must
  verify against the key the app embeds. The app fails closed when the key is missing.

### Known limits

- Windows builds are cross-compiled and type-checked. They have not been run on a real
  Windows computer yet. The manual checklist is in `docs/smoke-test.md`.
- Real iPhone Safari has not been tested on a device. The browser client has been checked
  in headless Chromium only.
- Browsers cannot send Wake-on-LAN packets, so a phone cannot wake the PC from sleep.
- Pairing works on the local network only. There is no remote access.
- Update checks read GitHub Releases. They need the repository to be public, and until then
  the check reports that it could not reach the release list.
- Updates are never installed without a click.
- If the connection drops while a touchpad drag is held, the button may stay down on the PC
  until Left is tapped once after reconnecting.
