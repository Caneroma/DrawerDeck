# Deck polish: design

**Date:** 2026-12-19. **Status:** approved by the user ("yup go ahead" on the reviewed plan). Builds on `2026-12-19-deck-prototype.md`; that spec stays authoritative for protocol and security.

## Intent

Deck is a free, local-first alternative to paid Stream Deck and touchpad apps: an Android phone controls a Linux or Windows PC over the LAN. The prototype's engine is sound. This pass makes the product layer worth using every day: a distinctive UI that works in landscape, a host that installs with one click on most Linux distros and on Windows, and the missing features a deck needs (media keys, real macro keys, sensitivity, discovery).

## Goals

- Distinctive visual identity shared by the phone app and the host window: ink ground, cream text, one lime accent meaning "act here / live", hairlines, Funnel Sans and Martian Mono, Apple-style press feedback and springs, reduced-motion respected.
- Every Android screen is usable in portrait and landscape.
- Linux: AppImage, `.deb` and a tarball installer; mainstream distros verified by running the real binary in containers; input access fixed from inside the app.
- Windows: stripped exe with icon, version info and manifest, plus a per-user installer; smoke-run under Wine.
- Host keeps running in the background and can start at login; phones can be removed from the PC.
- Media keys and host-defined hotkey and URL macros, with a starter pack so the Macros page is useful on first run.
- Phone finds the PC again after an IP change (mDNS), without weakening certificate pinning.

## Non-goals and anti-goals

- No cloud, relay, accounts, or analytics. No iOS app. No arbitrary scripts authored from the phone.
- Wire protocol version 1 stays frozen: no field or message changes. New accepted `KeyChord.key` names are the only extension, and they are documented.
- No store-publishing language in any repo document.
- Anti-goal: slop. No glassmorphism, gradient meshes, decorative loops, fake data, exclamation marks or em dashes in UI copy.
- Never claim verification that did not happen (real Windows, real phone, other desktops).

## Constraints

- AGENTS.md rules stand: frozen toolchains, no push, no remotes, local commits per task.
- New dependencies approved by the user's go-ahead, and only these: `mdns-sd` (host, Task 15) and `embed-resource` (desktop build-dependency, Windows only, Task 8). Anything else needs a new ruling.
- New assets approved: launcher icon vectors, generated PNG/ICO icons, Funnel Sans, Funnel Display and Martian Mono (OFL, licences shipped alongside).

## Approaches considered

1. Restyle in place, keep the layout. Cheap but leaves landscape broken and the Macros page weak. Rejected.
2. Adaptive shell plus a new key grid, pure layout functions covered by JVM tests (chosen). Landscape and grid sizing become testable logic because no emulator or phone is attached here.
3. Rewrite the phone app with a different UI toolkit. Rejected: no gain over Compose, large risk.

Tray icon: a StatusNotifier/tray dependency was considered and dropped. Closing the window minimizes to the taskbar instead (works on Wayland and Windows with no new crate); a real tray stays a later option.

## Left to the builders

Exact icon geometry within the brief's constraints, spacing values within the token scale, test fixtures, and file-level structure inside the files each task names.
