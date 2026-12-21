# Changelog

All notable changes to Open Deck are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Version numbers follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section for
a tag into the GitHub release notes, so each release heading must read `## [X.Y.Z] - YYYY-MM-DD`.

## [Unreleased]

No changes yet.

## [0.1.2] - 2026-12-21

### Fixed

- The Linux menu entry and package description now say that Open Deck serves a browser client to phones and tablets.
- The pairing steps printed on the command line now describe the browser flow.

## [0.1.1] - 2026-12-21

Open Deck is a PC app that serves a browser client to phones and tablets over the local network.

- Browser client with usage, system readings, macros with site icons, media, keyboard and touchpad.
- Macro and page editor on the PC.
- Pairing by QR code, with approval on the PC.
- PC power actions (shutdown and suspend), off by default for each device.
- Signed in-app updates, checked against a signed file list.
- Downloads for Linux (AppImage, Debian package, tarball) and Windows (portable program and installer).
- Licensed under MIT OR Apache-2.0.

Known limits: Windows is checked by compile only, and a browser cannot send Wake-on-LAN, so a phone cannot wake the PC.
