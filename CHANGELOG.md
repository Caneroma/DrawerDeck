# Changelog

All notable changes to Open Deck are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Version numbers follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section for
a tag into the GitHub release notes.

## [Unreleased]

### Removed

- The Android app is removed. The browser client served by the PC is the phone and tablet client, so
  nothing needs to be installed on the phone. The APK is no longer built, released or checked for
  updates, and the Gradle, Android SDK and JDK steps are gone from CI, the release workflow and the
  check script.
- The browser cannot send Wake-on-LAN packets, so the phone Wake button is gone. The PC power
  controls, the wake target records and the host wake code remain.
- The `deck://` app link is gone. The QR code and the pairing card carry only the browser pairing link,
  so Copy app link and the app handoff are removed.

### Added

- Site icons for every web link macro. When the owner saves a web macro, or changes its address, the PC
  fetches the site's icon once, converts it to PNG and keeps it on the PC. The PC window and the
  browser client show that icon on every surface. Sites that offer JPEG, GIF, WebP or ICO icons now
  show them too; a site that offers only an SVG icon, blocks the fetch or has no icon keeps the text symbol.
  Removing an icon in the editor keeps the text symbol for that editing session until the address changes.
- One pairing link for phones and tablets. Scanning the QR code with the phone camera opens the browser
  pairing page. The PC window has a Copy pairing link button, and the command line prints the same link.
  A phone that is already paired shows a plain note instead of starting a new pairing.
- The iPhone Add to Home Screen hint appears on the pairing page, where iPhone owners land first.
- The browser certificate warning is explained in plain words on the PC window's pairing steps, once on
  the browser pairing page, and in the setup guide.
- Grouped remote home in the browser client: four cards for Monitor, Buttons, Media and
  Input, with live readings, macro keys with their icons, media controls and input shortcuts, plus a
  Settings row. Two-page groups open with a back chevron and a segment switch. The bottom bar and the
  landscape rail are removed.

### Changed

- Sharper corner radii across the browser client, using the 8, 12, 16 and 20 family throughout.

### Fixed

- The touchpad works in phone browsers again. A palm filter dropped real finger touches; it has been
  removed, and the browser check covers a finger-sized touch, a drag that leaves the pad and mouse drags.
- Saving a web macro with a changed address clears the old site's icon when the new site has no usable
  icon, so a button never keeps the wrong site's icon. A failed icon fetch after a URL change is silent.

## [0.1.0] - 2026-12-20

First release. Open Deck is a PC app (Windows and Linux) and a phone app (Android) that
talk over the local network. A browser client is served by the PC app for phones and
tablets without the Android app.

### Added

- PC app (`deck-host`, window name Open Deck): pairing with a QR code and explicit approval
  on the PC, a list of paired devices with removal, and "keep running" and "start at login"
  settings.
- Usage pages for Claude Code, OpenCode and Antigravity. The PC reads each provider's
  limits and reset times and keeps the last good values, marked as stale when they are old.
- System page with CPU, memory, disk, network, temperatures and GPU where the hardware
  exposes them. Linux reads hwmon and NVIDIA data. Windows reads LibreHardwareMonitor data.
- Macros: command, hotkey and web address buttons, plus scripts, kept on the PC and shown
  live on every paired phone and in the browser client. Starter pack included.
- Macro editor on the PC with page layout (pages, order and button placement).
- Site icons for web address macros, on the PC, the phone and the browser client.
- Keyboard and touchpad pages on the phone, with a landscape layout and a compact layout.
- Media page: play, pause, next, previous and volume. Linux uses MPRIS players and system
  volume. Windows uses system media sessions and Core Audio volume.
- Automatic discovery of the PC on the local network.
- Phone settings: pointer sensitivity, natural scrolling, haptic feedback, keep the screen
  awake, and colour themes (ten themes, shared with the PC app).
- Browser client served by the PC app: the same pages as the phone app, with a full-screen
  button.
- Linux packages: an AppImage, a `.deb` package and a tarball with per-user install and
  uninstall scripts. The Linux build runs in a Debian 11 container so it runs on older
  distributions.
- Windows packages: `DeckHost.exe` and a per-user installer, `DeckHost-Setup.exe`, which
  needs no administrator rights.
- Release pipeline: version file and version check script, continuous integration for
  Rust, Android and the web client, and a release workflow that builds the artifacts and
  publishes `SHA256SUMS` with a signature.

### Changed

- The PC app is the place where buttons are made. Phones and browsers show what the PC
  has and run it on the PC.
- Duplicate devices are replaced when the same phone pairs again. Last seen time is kept.
- Idle media players are removed from the media list.
- Phone cards on the Usage and System pages have equal heights. The notice about the
  latest macro run goes away on its own.

### Known limits

- Windows builds are cross-compiled and checked. They have not been run on a real Windows
  computer yet. The manual checklist is in `docs/smoke-test.md`.
- The Android app has JVM unit tests and a review on one phone. Other phones are
  not verified.
- If the connection drops while a touchpad drag is held, the button may stay down on the PC
  until Left is tapped once after reconnecting.
- Pairing works on the local network only. There is no remote access.
- Updates are not installed automatically. Download a new release from the release page.
