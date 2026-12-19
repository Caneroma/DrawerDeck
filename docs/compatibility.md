# Compatibility

Date of the run: 2026-12-19. Build: version 0.1.0 artifacts in `dist/linux` produced by
`scripts/build-linux-portable.sh` (portable binary built in Debian 11, glibc 2.31 ceiling).
Windows: `dist/windows/DeckHost.exe` (stripped, with icon, version info and manifest) and
`dist/windows/DeckHost-Setup.exe` (per-user NSIS installer), both cross-built and packaged by
`scripts/build-desktop.sh`, with `.sha256` sidecars.

These results come from containers on one development machine (CachyOS, KDE Wayland host).
Each app run used `--dev --data-dir <temp> --bind 127.0.0.1:<port>`, Xvfb or a headless
Wayland compositor, and software OpenGL (`LIBGL_ALWAYS_SOFTWARE=1`). A headless Xvfb display
with software GL is not a real desktop: it has no window manager, no compositor, no GPU
driver, and no session services. A PASS below means the binary started, listened, and drew
its window in that environment. It does not mean the app works on that distribution's
desktop.

## Not yet re-run after the final build

The Linux and Windows artifacts recorded below come from earlier builds, the Task 16 recheck included.
The final rebuild with the Open Deck name, the brand assets, the media backends and the themes, and the
matrix re-run on the rebuilt artifacts, are not recorded in this file yet. The next step fills them in from a
real run. The Wine results below were also taken on an earlier build. Until that step is done, treat each
result here as a result for the build named in its section.

## Current artifacts: recheck (Task 16)

Date of the run: 2026-12-19. The Linux artifacts were rebuilt with `./scripts/build-desktop.sh --no-smoke`
after the polish pass (the final code, including the em dash sweep in the host and desktop text). Then the
matrix was run for three images only:

```sh
scripts/verify-linux-matrix.sh --distro ubuntu:22.04 --distro debian:12 --distro fedora:latest
```

Result: 12 PASS, 0 FAIL, 1 SKIPPED (required rows; the Wayland row is best effort and not counted).

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED (Debian-family only) | PASS | PASS (headless weston) |

The image digests were the same as in the Task 7 run below (the tags resolved to the same images):
`ubuntu@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f`,
`debian@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6`,
`fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c`.

Each PASS row has the same checks as the full matrix: the process stayed alive for 8 s, it listened on
`127.0.0.1` and accepted a connection, a window titled "Deck Host" existed, and a screenshot was written.
The AppImage rows show that AppRun passed its library check. The `.deb` rows show that apt resolved the
Depends line and that the udev rule and modules-load file were present. The tarball rows show that
`install.sh` and `uninstall.sh` ran as a non-root user. The Wayland row is headless weston, not a desktop.

What this recheck does not cover: the other five images in the matrix, the Wine checks, and any real
desktop session. Rows for those images in the Task 7 section below come from an earlier build, before
the Task 8 to Task 15b changes, and they are not valid for the current artifacts.

## Method

- `scripts/verify-linux-matrix.sh` runs one container per distro, without `--privileged`.
  `dist/linux` is mounted read-only. Each container installs the desktop runtime libraries
  (the same set a desktop normally has), then Xvfb and the test tools.
- Per artifact:
  - portable: `deck-host` started as an unprivileged user.
  - appimage: `DeckHost-x86_64.AppImage` with `APPIMAGE_EXTRACT_AND_RUN=1`, so the AppRun
    library check runs as it does at launch.
  - deb (Debian-family only): `apt-get install` of the `.deb` first, so apt resolves its
    Depends line from the distro repositories; then the installed `/usr/bin/deck-host`, and
    the udev rule and modules-load file are checked for presence.
  - tarball: extracted, `install.sh --prefix <tmp>` run as a non-root user, the installed
    binary started, then `uninstall.sh --prefix <tmp>`, and removal confirmed.
- PASS for a launch means: the process is still alive after 8 s; `127.0.0.1:<port>` is in
  LISTEN state and accepts a TCP connection; a window titled "Deck Host" exists on the
  display; and a non-empty screenshot was written.
- Wayland (best effort, reported as `portable-wayland`): headless `weston` with the pixman
  renderer, `WAYLAND_DISPLAY` set and `DISPLAY` unset. PASS means the app stayed alive,
  listened, and sent `xdg_toplevel.set_title("Deck Host")` (checked with `WAYLAND_DEBUG`).
  No screenshot was taken on Wayland.
- Before any desktop library was installed, the AppImage was started once to check that
  AppRun reports the missing libraries. On all eight images AppRun exited 1 and printed the
  missing-library message. This is recorded in the logs, not as a row.
- Wine (`scripts/verify-windows-wine.sh`, default `archlinux:latest`, current Wine from the Arch
  repositories): two checks in one throwaway prefix on Xvfb. (1) `DeckHost.exe --dev` runs and
  listens. (2) `DeckHost-Setup.exe /S` installs, the uninstaller `/S` removes it. Wine is not
  Windows; this does not verify Windows behaviour.

## Results: Linux artifacts (earlier builds)

These are the results from the Task 7 run (2026-12-19), on the build of that time. The Task 8 run
rebuilt the artifacts with the release profile and ran `ubuntu:20.04` and `archlinux:latest` again (7 PASS,
0 FAIL, 1 SKIPPED for the deb on Arch). The Task 16 section above is the current record for
`ubuntu:22.04`, `debian:12` and `fedora:latest`. The other rows below are not valid for the current
artifacts.

Summary of the Task 7 run: 31 PASS, 0 FAIL, 3 SKIPPED (required rows). Full output:
`.superpowers/matrix/matrix-summary.txt` (untracked). The matrix file is overwritten by each run.

| Distro (image tag) | portable | appimage | deb | tarball | portable-wayland |
|---|---|---|---|---|---|
| Ubuntu 20.04 (`ubuntu:20.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 22.04 (`ubuntu:22.04`) | PASS | PASS | PASS | PASS | not run |
| Ubuntu 24.04 (`ubuntu:24.04`) | PASS | PASS | PASS | PASS | PASS (headless weston) |
| Debian 11 (`debian:11`) | PASS | PASS | PASS | PASS | not run |
| Debian 12 (`debian:12`) | PASS | PASS | PASS | PASS | not run |
| Fedora latest (`fedora:latest`) | PASS | PASS | SKIPPED | PASS | PASS (headless weston) |
| openSUSE Leap 15.6 (`opensuse/leap:15.6`) | PASS | PASS | SKIPPED | PASS | not run |
| Arch Linux latest (`archlinux:latest`) | PASS | PASS | SKIPPED | PASS | not run |

Reasons, one line per row (the reason text is what the harness printed):

- Every PASS: alive 8 s, listening on 127.0.0.1, window "Deck Host", screenshot written
  (`.superpowers/matrix/<distro>-<artifact>.png`, untracked). The deb row adds "apt-get
  resolved Depends; udev rule and modules-load file present". The appimage row adds "AppRun
  library check passed". The tarball row adds "install.sh and uninstall.sh ran as a
  non-root user; uninstall removed the binary and menu entry".
- SKIPPED deb on Fedora, openSUSE and Arch: the `.deb` is for Debian-family images only.
- portable-wayland PASS on Ubuntu 24.04 and Fedora latest: headless weston, not a desktop.
  Ubuntu 20.04, 22.04, Debian 11 and 12, Leap 15.6 and Arch were not run for Wayland (the
  harness runs it only on the two images named in the brief).

Image digests used (from `docker image inspect` on the run date):

- `ubuntu:20.04` ubuntu@sha256:8feb4d8ca5354def3d8fce243717141ce31e2c428701f6682bd2fafe15388214
- `ubuntu:22.04` ubuntu@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f
- `ubuntu:24.04` ubuntu@sha256:b70dd3c4c01054b2d52f59986b17a9b070612a0a8eee1bc8a8dde885bd120e18
- `debian:11` debian@sha256:6f519a81440354a85eb592c5f32109ab80605f6b892455983a6f618bf87fabe9
- `debian:12` debian@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6
- `fedora:latest` fedora@sha256:a7d72ba2745b100a3351087472e5ee7b2450af7cf331e7673007e3817612839c
- `opensuse/leap:15.6` opensuse/leap@sha256:79be7751205ea84559990fb76b1bec71e38d6fad41c70a4f6c921b803b58f421
- `archlinux:latest` archlinux@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c

## Results: Windows exe and installer under Wine

Date of the run: 2026-12-19, `scripts/verify-windows-wine.sh` with the default image. These checks ran on the Task 8
build. They were not run again on the final polish build.
Image: `archlinux:latest` (archlinux@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c),
Wine 11.23 from the Arch `wine` package, Xvfb inside the container, a throwaway `WINEPREFIX`,
`WINEDLLOVERRIDES=mscoree,mshtml=` (no Mono or Gecko download). Software GL.

| Check | Result | Reason |
|---|---|---|
| `DeckHost.exe --dev --data-dir <tmp> --bind 127.0.0.1:47781` | PASS | Listening on 127.0.0.1:47781, alive at 10 s, window titled "Deck Host" found, screenshot written (`.superpowers/matrix/windows-wine-archlinux-latest.png`, untracked; it shows the dev pairing screen from a throwaway data dir). |
| `DeckHost-Setup.exe /S`, then `Uninstall.exe /S` | PASS | Silent install exit 0. Installed `Programs\Deck Host\DeckHost.exe`, `Uninstall.exe` and the Start Menu shortcut present. HKCU uninstall key present, no HKCU Run value (the autostart box is unchecked by default). Uninstall exit 0, removed the exe, uninstaller, shortcut and both registry entries; the marker file in `%LOCALAPPDATA%\deck` was kept. |

What this does not show: that the exe or installer behaves on Windows. Wine is not Windows.
The installer's Run value with `--minimized` was not exercised (the autostart checkbox was not
selected), and `--minimized` is not implemented in the app yet (a later task adds it).

Debian 12 fallback (`--image debian:12`, Wine 8.0): FAIL in the Task 7 run. The process exited
with status 53 before listening: `Library bcryptprimitives.dll (needed by Deck Host.exe) not
found`. Wine 8.0 does not provide this Windows 10+ DLL. Not re-run after the Task 8 changes.
Debian trixie (Wine 10.0, Task 7): `wineboot --init` aborted with status 134
(`free(): invalid pointer`), so the exe never ran. Not re-run.

## Findings from this run

- Product defect, fixed in packaging: AppRun and the `.deb` Depends line named `libX11.so.6`
  as the display requirement, but on the X11 path winit and xkbcommon load `libX11-xcb.so.1`,
  `libXcursor.so.1`, `libXi.so.6` and `libxkbcommon-x11.so.0` at runtime. On a bare X11 install
  the app panicked (`Library libxkbcommon-x11.so could not be loaded`) instead of printing the
  missing-library message. Fixed in `packaging/linux/AppRun` and `packaging/linux/build-deb.sh`
  (added `libxkbcommon-x11-0`, `libx11-xcb1`, `libxcursor1`, `libxi6` to Depends and the per-family
  package hints), and the artifacts were rebuilt before the final matrix run.
- Rust GUI finding, not changed here: when a library is missing, the binary panics from inside
  the xkbcommon-dl and winit dependencies (`expect` on the library load) instead of showing an
  error. AppRun is the only guard on the AppImage. The `.deb` and the tarball's installed binary
  start the same binary directly, so on a bare X11 install they show the panic text.
- The Wine exe imports standard Windows DLLs. `bcryptprimitives.dll` is the one that blocked the
  Debian 12 run. Windows 10 and later provide it.

## Not tested

- Real hardware of any kind. Every run was a container on a software-rendered virtual display.
- Real Windows (no Windows version was run). Wine results above do not count as Windows results.
- Windows installer behaviour on a real Windows account: UAC and SmartScreen prompts, Start Menu and Explorer icon rendering, the autostart Run value with `--minimized`, per-monitor DPI scaling, and Windows Defender. The Wine round trip covers only the files, shortcut and registry keys listed above.
- KDE Plasma, GNOME, XFCE, Cinnamon, or any other desktop session. No window manager, panel,
  tray, notifications, or desktop-entry integration was exercised.
- A real Wayland compositor (only headless weston with the pixman renderer). XWayland
  behaviour under a real session was not tested.
- Real GPU drivers and hardware OpenGL. Software llvmpipe only.
- The AppImage mounted through FUSE on a real desktop. All AppImage runs used
  `APPIMAGE_EXTRACT_AND_RUN=1`.
- The AppRun dialog path (zenity or kdialog) when a library is missing with a display set.
- Non-`--dev` operation: simulated usage, sensors and input were not replaced by real ones.
- The pairing flow with a phone, mDNS, LAN reachability, the firewall, and the TLS pin.
- Input injection through uinput: the udev rule and modules-load file were checked for presence,
  but not for effect. In containers the `udevadm` steps in postinst are no-ops.
- Installing and removing the `.deb` (purge, upgrade, downgrade).
- Distributions beyond the eight images above, including Fedora releases other than latest, RHEL,
  Rocky, Alma, Linux Mint, Pop!_OS, openSUSE Tumbleweed, Alpine (musl), and aarch64.
- Ubuntu 26.04 and Debian 13 for the Linux artifacts. Debian 13 was only used for the Wine check.

## Harness fixes made while running the matrix

These changed the verification scripts only, not the product:

- Debian 11 is past regular security support. Its mirror's security index listed package
  versions that the pool no longer served (HTTP 404). The harness points the bullseye security
  suite at archive.debian.org and disables `Check-Valid-Until` for that image only.
- The Leap 15.6 base image has no `tar`. `tar` and `gzip` are now in the display package list
  for every family, since a desktop has them.
- Package installs retry once after a fresh index, to tolerate transient mirror errors.
- Debian 12's `wine64` ships under `/usr/lib/wine` with no PATH entry. The Wine runner uses that path.
- The AppImage pre-install probe runs with its own TMPDIR. Earlier, a root probe left an
  extraction directory that the test user could not write.

## How to reproduce

```sh
./scripts/build-linux-portable.sh --no-smoke          # builds dist/linux (needs Docker)
scripts/verify-linux-matrix.sh                         # all distros and artifacts
scripts/verify-linux-matrix.sh --distro ubuntu:24.04 --artifact tarball
scripts/verify-windows-wine.sh                         # Arch Wine: exe smoke and installer /S round trip
scripts/verify-windows-wine.sh --image debian:12       # Debian 12 fallback (Wine 8.0, known FAIL)
```

Logs and screenshots are written to `.superpowers/matrix/` (untracked). The screenshots show the
development pairing screen from throwaway data directories.
