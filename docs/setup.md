# Open Deck setup guide

This guide covers building and running the desktop app, Open Deck, on Linux and Windows,
the Linux input fix, the Checks card, media control, colour themes, discovery, provider setup,
building and installing the Android app (Open Deck), pairing, and troubleshooting. For the
security model and limitations see [security.md](security.md). For what was run on which system
see [compatibility.md](compatibility.md).

> **Verification status:** the Linux artifacts were started in headless containers on eight
> distribution images (see [compatibility.md](compatibility.md)). The Windows executable and
> installer were run under Wine 11 only, which is not Windows. Nothing has run on a real
> Windows PC, and the Linux desktop sessions were not tested except for the author's own
> machine, where the container runs were made. The Linux media backend was run once against a
> fake MPRIS player in a container. Real players, browsers, volume tools, real provider
> endpoints, LibreHardwareMonitor, Windows Firewall, `SendInput`, Windows media sessions, and the
> phone's later screens have not been verified on hardware.
> Treat the steps below as the intended procedure and record results in
> [smoke-test.md](smoke-test.md).
>
> Phone and PC traffic stays on the LAN with no relay or account service. The PC host makes
> outbound HTTPS requests to the configured Claude and OpenCode provider APIs, and it runs the
> optional local `agy` CLI and the optional LibreHardwareMonitor web server. The PC needs outbound
> network access for those providers.

## 0. Desktop app

The desktop app is the way to run the host on Linux and Windows. It opens the **Open Deck**
window, starts the host, shows the pairing QR code, and handles approval requests. It does not
need a terminal, flags, or a separate `deck-host` process. Its file names keep the `DeckHost` and
`deck-host` names, and its Windows install folder is still `%LOCALAPPDATA%\Programs\Deck Host`.

### Build the artifacts

Run these from the repository root:

```bash
./scripts/build-desktop.sh --no-smoke
```

| Flag | Effect |
|---|---|
| `--no-smoke` | Skip the short launch test of the Linux artifacts on the current display. Use it on a machine where you do not want a window opened. |
| `--linux-only` | Skip the Windows executable and installer. |
| `--no-appimage` | Build the binary, `.deb` and tarball, but not the AppImage. |
| `--host-linux-build` | Build the Linux binary on the host instead of in Docker. The result is not portable (see below). |
| `--rebuild-image` | Rebuild the Docker builder image without its cache. |

What each part needs:

- **Linux binary, AppImage, `.deb` and tarball:** Docker. The binary is compiled inside
  `packaging/linux/Dockerfile.build` (Debian 11, glibc 2.31, Rust 1.100.1). The build fails if the
  binary needs a `GLIBC_` symbol newer than 2.31. The Docker image, the Cargo caches and the
  `appimagetool` download are reused across builds. The AppImage's tool cache is kept under
  `${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/`.
- **Windows executable:** `x86_64-w64-mingw32-gcc`. The build strips the executable and embeds the
  icon, version information and a manifest.
- **Windows installer:** Docker, using a Debian 12 container with the `nsis` package.

If Docker is not running, `build-desktop.sh` falls back to a host build of the Linux binary and
prints a warning. That binary links this machine's glibc, so it does not start on older
distributions, and no AppImage, `.deb` or tarball is produced. `./scripts/build-linux-portable.sh`
builds only the Linux artifacts. `--no-smoke` works there too.

### Artifacts

Artifacts are written to `dist/`, which is gitignored. The build prints each file's size and
SHA-256 at the end.

| Platform | File | How to use it |
|---|---|---|
| Linux | `dist/linux/DeckHost-x86_64.AppImage` (+ `.sha256`) | One file. Make it executable and run it. Without FUSE, use `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage`. Its launcher (`AppRun`) checks the desktop libraries before it starts the host. |
| Linux, Debian and Ubuntu family | `dist/linux/deck-host_0.1.0_amd64.deb` | `sudo apt install ./deck-host_0.1.0_amd64.deb`. Installs the binary, menu entry, icons, the udev rule and the modules-load file. The package declares its library dependencies, so apt installs them. Remove it with `sudo apt remove deck-host`. |
| Linux, any distribution | `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz` | Unpack it, then run `./install.sh`. It installs into `~/.local` (or `--prefix DIR`) without root. `./uninstall.sh` removes the same files. The installer does not check for desktop libraries. |
| Linux | `dist/linux/deck-host` | The plain stripped binary. It needs the desktop libraries already installed, and it does not check for them. Use it only when you know the libraries are present. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost-Setup.exe` (+ `.sha256`) | Per-user installer. No administrator rights are needed. It installs to `%LOCALAPPDATA%\Programs\Deck Host`, adds an Open Deck Start Menu shortcut, and has an unchecked option "Start Open Deck when I sign in". Uninstall from Windows Settings, Apps, or run `Uninstall.exe` in the install folder. The uninstaller keeps your data in `%LOCALAPPDATA%\deck`. Silent install: `DeckHost-Setup.exe /S`. The installer does not check whether the app is already running. |
| Windows 10 and 11 (x64) | `dist/windows/DeckHost.exe` (+ `.sha256`) | Portable copy with no installer. It is a GUI-subsystem executable, so no console window opens. It embeds the app icon, version information and a per-monitor DPI manifest. |

The Windows resource version is `0.1.0.0`. It is written by hand in
`packaging/windows/deck-host.rc` and `packaging/windows/deck-host.manifest`. A version change must
update those two files. The installer version comes from `crates/desktop/Cargo.toml`.

### Linux: what the packages check and install

The AppImage launcher checks for these libraries before it starts the host:

- `libxkbcommon.so.0` (keyboard support)
- `libGL.so.1` or `libEGL.so.1` (OpenGL)
- `libwayland-client.so.0`, or the X11 set: `libX11.so.6`, `libX11-xcb.so.1`, `libXcursor.so.1`,
  `libXi.so.6` and `libxkbcommon-x11.so.0`

If one is missing, it prints this message to stderr and, when a display is set, shows it in
`zenity` or `kdialog` if one is installed. The message lists the package names for the detected
distribution:

```text
Open Deck cannot start because a required system library is missing:
  keyboard support (libxkbcommon.so.0)

Install the packages for your distribution, then start Open Deck again.
Debian/Ubuntu: libxkbcommon0 libxkbcommon-x11-0 libgl1 libegl1 libwayland-client0 libx11-6 libx11-xcb1 libxcursor1 libxi6
Fedora: libxkbcommon libxkbcommon-x11 mesa-libGL mesa-libEGL libwayland-client libX11 libX11-xcb libXcursor libXi
Arch: libxkbcommon libxkbcommon-x11 mesa libglvnd wayland libx11 libxcursor libxi
openSUSE: libxkbcommon0 libxkbcommon-x11-0 Mesa-libGL1 Mesa-libEGL1 libwayland-client0 libX11-6 libX11-xcb1 libXcursor1 libXi6
```

Known gap: the plain binary, and the binary inside the tarball, do not check. When a library is
missing, the Rust program panics from inside its windowing dependency instead of showing this
message. The `.deb` declares the same libraries, so apt installs them. Running the AppImage is
the path that gives the explained message.

Package files: the `.deb` installs the menu entry with `Name=Open Deck`, the icon ladder
(16 to 512 px PNG files) under `/usr/share/icons/hicolor`, the udev rule and the modules-load
file. The AppImage uses the 256 px icon as its `.DirIcon`.

The `.deb` installs the udev rule (`/usr/lib/udev/rules.d/70-deck-uinput.rules`) and the
modules-load file (`/usr/lib/modules-load.d/deck-uinput.conf`). The tarball contains the same two
files, but `install.sh` does not copy them. Tarball users get input access from the Fix button or
from the manual steps in the next section.

### Linux: the Fix button (input access)

Linux needs write access to `/dev/uinput` to create the virtual mouse and keyboard. The Checks card
shows a row named **Mouse and keyboard control** when that access is missing. Click **Fix**, then
approve the system prompt. The window runs this fixed script through `/usr/bin/pkexec`:

```sh
set -eu
mkdir -p /etc/udev/rules.d /etc/modules-load.d
printf '%s\n' 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' > /etc/udev/rules.d/70-deck-uinput.rules
printf '%s\n' 'uinput' > /etc/modules-load.d/deck-uinput.conf
modprobe uinput
udevadm control --reload-rules
udevadm trigger --subsystem-match=misc --sysname-match=uinput
```

What it changes:

- `/etc/udev/rules.d/70-deck-uinput.rules` tags `/dev/uinput` with `uaccess`. systemd-logind then
  gives an ACL on that device to the user who is logged in on the active local seat. No other user
  gains access.
- `/etc/modules-load.d/deck-uinput.conf` loads the `uinput` module at boot.
- `modprobe uinput` loads the module now, and the two `udevadm` commands apply the rule to the
  existing device node.

Nothing else is changed, and nothing runs as a background service. The Fix button waits up to 90 s
for the prompt. After the script succeeds, the window restarts the host and checks again.

The exact outcomes shown in the window:

- The prompt is cancelled: the window shows "Cancelled. Nothing was changed."
- Exit 127: "Couldn't get permission, or a tool this step needs is missing. Use the manual steps."
- `pkexec` is not installed at `/usr/bin/pkexec`: "This PC has no permission prompt installed
  (polkit). Use the manual steps."
- Timeout: "The permission prompt timed out. Try again or use the manual steps."
- Any other failure: "The change didn't finish. Try again or use the manual steps."

**Manual equivalent.** If you prefer to run the steps yourself, run these as an administrator
(the `sudo` prefix needs a password):

```sh
sudo mkdir -p /etc/udev/rules.d /etc/modules-load.d
printf '%s\n' 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' | sudo tee /etc/udev/rules.d/70-deck-uinput.rules > /dev/null
printf '%s\n' 'uinput' | sudo tee /etc/modules-load.d/deck-uinput.conf > /dev/null
sudo modprobe uinput
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=misc --sysname-match=uinput
```

Then start Open Deck again and check that the row is gone.

### Linux: media control

The Media page reads what the desktop session plays. Start Open Deck from your desktop (the app
menu or the autostart entry), not from an SSH session or a root shell. The host connects to the
session bus named by `DBUS_SESSION_BUS_ADDRESS`, or to `$XDG_RUNTIME_DIR/bus` when that is unset.
Without a session bus the phone shows "Media control needs a desktop session. Start Open Deck
from your desktop."

- **Players.** Any player that publishes MPRIS (the standard media interface on Linux) can show up:
  Spotify, Firefox and Chromium or Chrome (YouTube and Netflix tabs), VLC, mpv with its MPRIS script,
  and most other media apps. The title and artwork shown for a browser tab are the ones the browser
  publishes. Players that do not publish a field leave that field empty on the phone.
- **Active player.** The player chosen on the phone is used while it still exists. Otherwise the
  host uses a player that is playing, then the most recently active one, then the first by name.
- **Volume and mute.** Volume needs PipeWire (`wpctl`) or PulseAudio (`pactl`). The host calls them
  with fixed arguments and no shell. Without either, the phone shows no volume level. The volume
  and mute controls then press the media keys. The host assumes each press changes the level by
  5 percent, and the real step depends on the desktop.
- **Verification.** The backend was run once against a fake MPRIS player in a Debian 12 container
  with a private session bus (`packaging/verify/run-mpris-check.sh`). Real desktop players, browsers
  and volume tools have not been tested on hardware.

Dependency: the Linux backend uses the `zbus` crate (pure Rust D-Bus, tokio runtime, default
features off). No system D-Bus library is linked.

### Windows: media control

The Media page shows whatever appears in the Windows media overlay (the volume flyout's
"now playing" card): Spotify, Media Player, VLC, and browser tabs such as YouTube in Chrome or
Netflix in Edge. The host reads the title, artist, artwork and timeline, and sends play, pause,
seek, next, previous, shuffle and repeat to the active session. The player names come from the
app id, and known apps such as `Spotify.exe`, `chrome.exe` and `msedge.exe` get their display names.
Volume and mute use the default output device through Core Audio. If that fails, the volume and
mute controls press the media keys, and the host assumes each press changes the level by 5 percent.
A PC where the media manager is missing or blocked by policy shows "Windows media sessions are not
available on this PC."

This code has been type-checked for the Windows target and its pure logic is unit tested on Linux.
It has not been run on a Windows PC. See `smoke-test.md`, section 19, for the checks to run there.

### Background running, start at login and settings

- **Closing the window** minimises it. The host keeps running, so a paired phone can still
  connect. This is the default. Turn it off in **Settings** and closing the window stops the host
  and releases TCP 47653 instead.
- **Quit Open Deck** in the window footer, the Quit button on an error card, and Ctrl+Q always
  stop the host.
- **Start at login** is off by default. Turn it on in **Settings** and the window applies it
  immediately. On Linux it writes `~/.config/autostart/deck-host.desktop`, with an `Exec` line that
  points at the AppImage when `$APPIMAGE` is set. On Windows it writes a value named `Deck Host`
  under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The value keeps its old name so that
  existing installs are not orphaned. Both start the program with `--minimized`.
- Settings are stored in `desktop.json` in the data directory. The keys are `keep_running_on_close`
  (default `true`), `start_at_login` (default `false`), `theme_id` (default `deck`) and `last_section`, the
  section that opens at start (default `connect`). An unknown
  theme id loads as the Deck theme. Each key falls back on its own, and an unreadable file gives the
  defaults. The file is written owner-only on Unix.
- `--minimized` is applied by sending a minimise command on the first frame. The window may flash
  for a moment before it minimises. Not tested on Windows.

### Macros, pages and the PC name

The window has four sections: **Connect**, **Macros**, **Pages** and **Settings**. Ctrl+1 to Ctrl+4 switch
between them, and the section you were in is remembered as `last_section`.

- **Macros** makes and edits the buttons the phones show. See [Macros file](#macros-file).
- **Pages** turns the phone's pages on and off and sets their order. The layout is saved to `layout.toml`, and the
  phones follow it live. At least one page must stay on. Unsaved changes stop you from leaving the section until
  you save or revert them.
- **Settings** holds keep running, start at login, the theme, and the **PC name**. The PC name defaults to the
  computer's own name. Phones see it in the pairing QR code, in the local network advertisement, and in the
  About section of the phone. Saving a new name applies it the next time Open Deck starts. A phone refreshes the
  name it shows every time it connects.

### Site icons for web macros

When you save a web macro, the PC contacts that site once to fetch its icon (the touch icon, then the
largest page icon, then `/favicon.ico`). The PC converts the image to PNG and keeps it on the PC, then
sends it to the phone app and the browser client. No third-party icon service is used, and phones never
contact the site. Saving a macro that has no icon yet tries again, and changing the macro's address
fetches the new site's icon. If the new site gives no usable image, the old icon is cleared. If you
remove an icon in the editor, the button keeps its text symbol for that editing session until the
address changes. If the site cannot be reached, blocks the fetch, or gives no usable image (including
an SVG-only icon), the button shows its text symbol. See
[security.md](security.md#site-icons-for-web-macros) for the limits.

### Colour themes

Open Deck has ten dark themes. There is no light mode. Each theme is a full palette: background,
surfaces, text, and an accent colour that marks the controls you act on and the live state.

| Id | Name |
|---|---|
| `deck` | Deck (default) |
| `github-dark` | GitHub Dark |
| `github-dimmed` | GitHub Dark Dimmed |
| `catppuccin-mocha` | Catppuccin Mocha |
| `dracula` | Dracula |
| `nord` | Nord |
| `tokyo-night` | Tokyo Night |
| `gruvbox-dark` | Gruvbox Dark |
| `rose-pine` | Rosé Pine |
| `one-dark` | One Dark |

- **On the phone:** open **Settings** from the Settings row at the bottom of the home screen, then pick a theme from the **Colour theme**
  list under **Appearance**. The theme applies at once and is saved on the phone.
- **On the PC:** open the **Settings** section, then pick a name from the **Theme** dropdown. The choice
  is saved as `theme_id` in `desktop.json`.

The phone and the PC use the same ids, names and colour values. Each theme passes the same contrast
rules in the tests, which are described in [ui-review.md](ui-review.md#colour-themes).

### Checks card

The Checks card runs the host health checks in a background thread when the window starts, after
Retry, after a fix, and every 30 seconds. When every check passes, the card collapses to a single
"Ready to pair" line. Otherwise each row shows its status:

- **Phone connection.** Warns when the host listens only on loopback, and shows the `--bind
  0.0.0.0:<port>` change to make. Shows the LAN addresses when the host has them.
- **Mouse and keyboard control.** On Linux, shows the Fix button described above when `/dev/uinput`
  is missing or not writable. On Windows, it notes that elevated windows and the lock screen cannot
  be controlled. In development mode it reports that input is simulated.
- **Firewall.** Warns when `firewalld` is running (with a command that opens TCP `<port>`) or when
  `ufw` is enabled (with `sudo ufw allow <port>/tcp`). On Windows, the row is OK and reminds you to
  allow Open Deck on Private networks.

The network check does not read `advertised_addrs` from `config.toml`. It uses the detected LAN
addresses only.

### Phone pairing from the window

Open the phone's camera app and scan the QR code shown in the window. The QR encodes the `https://`
browser pairing link, so the camera opens the browser page first. On Android the page builds the
`deck://pair` link and tries the app once: with the Open Deck app installed, the app opens from that
handoff and pairs; without it, the browser page pairs. On iPhone and iPad the browser pairs directly.
Leave the app's first-run screen open if it asks, or scan from inside the app with **Scan QR on PC**.
The PC window also has **Copy pairing link** (the `https://` link) and **Copy app link** (the
`deck://pair?...` link); paste either one on the phone to pair that way. Both links carry
the same single-use token. When the phone's request reaches the PC, a **Pairing request** card appears at
the top of the window. It lists the device name, the remote address, and the access the phone asked
for, in plain words: Usage limits, PC metrics, Macros (view), Macros (run), and Mouse and keyboard.
Click **Approve** to admit the phone or **Deny** to reject it. Nothing is approved automatically. After
approval, a short "Paired <name>" note appears and the phone is listed in **Paired devices**.

If the phone already has the app paired to this PC, scanning the code opens the app with a plain note
that it is already paired with this PC. If it is paired to a different PC, the app says to remove the
current PC in Settings first. No new pairing starts in either case.

The QR code and links are replaced automatically every `max(pairing_ttl_secs - 60, 30)` seconds
(240 seconds by default). Each code is single-use.

If the same device pairs again under the same name, the approval card says that it replaces the older
entry. The older entry's key is revoked, so only the new pairing works. If older duplicates are already
in the list, the device list has one button that removes them.

### Removing a paired phone

In **Paired devices**, press **Remove** next to a phone, then **Remove** again to confirm. The
window removes the phone from `devices.json`, closes its live connection, and makes its next sign-in
fail with the same generic message as any other refused sign-in. The window confirms with "Removed
<name>" for four seconds. The phone's next sign-in fails. Its app shows **Forget this PC** when the
host refuses it, and tapping that deletes the pairing on the phone. When two or more phones are
paired, **Remove all** in the Paired devices card removes every phone after one confirmation.

### Power controls and Wake-on-LAN

Power off, sleep and restart from a phone need a grant that is off by default. In **Paired devices**,
turn on the power controls switch for that phone. Revoking it closes the phone's live connection, and
the phone's System page shows a disabled hint until the grant is back. Pairing never grants power.

Wake-on-LAN needs two things on the PC. Turn on Wake-on-LAN in the BIOS or UEFI setting, and enable
the wake option on the network adapter in its driver properties (Windows Device Manager or the
adapter's advanced settings). The phone sends the magic packet to the wake targets the PC reports,
so the PC must be on the same LAN segment, since the packet is a broadcast. Linux power actions go
through logind, and the Windows power actions need the shutdown privilege of the signed-in user.

### Discovery and its limits

The host advertises itself on the local network with mDNS. The phone looks for it when it cannot
reach the address it saved.

- **What is advertised:** the service `_deck._tcp.local.`, the host name (as the instance name),
  the bound port, the TXT records `v=1` and `id=<host id>`, and the PC's LAN IPv4 addresses. It
  does not advertise loopback, link-local or IPv6 addresses. Discovery is not started when the host
  listens only on loopback.
- **Address changes:** the host checks its LAN addresses every 30 seconds. When the set changes, it
  registers the service again with the same name, so a DHCP renewal or a switch to another network
  takes effect within about 30 seconds without a restart.
- **What the phone does:** it waits 5 seconds after the connection leaves the ready state. It then
  browses for the paired host id and tries the addresses it finds before the saved ones. It keeps at
  most eight addresses. The phone label reads "Looking for this PC on your network" while this runs.
- **Certificate pinning is unchanged.** A discovered address still has to present the certificate
  whose fingerprint was saved at pairing. A host that presents a different certificate is rejected by the pin check.
- **When it fails silently:** discovery does nothing useful when the router or access point isolates
  Wi-Fi clients, when UDP port 5353 is blocked by the PC's firewall, when multicast is filtered, when
  the PC has only a VPN or a container network, or when the phone's NSD service fails on that
  Android build. In each case the host logs a warning or nothing, and the phone keeps trying the saved
  addresses. Check the Phone connection row and the saved address first.
- **Limit of the refresh:** the host re-reads its addresses only from its own network interfaces. Explicit
  entries in `advertised_addrs` that are not on any interface are dropped from mDNS at the first
  refresh after a network change. They stay in the QR code and in the phone's saved list.

### Compatibility status

The current build was started in headless containers on eight distribution images. The results and
the exact commands are in [compatibility.md](compatibility.md). A PASS there means the artifact
started, listened and drew its window on a virtual display. It does not mean the app works on that
distribution's desktop session.

The Windows executable and installer were run under Wine 11 on Arch Linux. Wine 8.0 and Wine 10.0 in
Debian containers could not run the executable. Nothing has run on Windows.

**Advanced flags** (optional; end users do not need them):

```text
--data-dir <PATH>   Use another data directory (config, macros, identity, devices, cache)
--bind <ADDR>       Listen address override, e.g. 0.0.0.0:47653 or 127.0.0.1:47654
--dev               Development only: simulated usage, sensors, and input; loopback default bind
--minimized         Start with the window minimised (used by start at login)
-h, --help          Show help
```

`--dev` is for development and testing only. It serves clearly labelled simulated usage, sensors and
input, and switches the default bind to `127.0.0.1:47653` when no `--bind` is given. The terminal host
(`deck-host`, section 5) remains available for scripted workflows and keeps writing the same data files.

**Loopback-only notice:** when the host is bound to loopback (for example with `--dev`), an amber
banner in the window says that real phones cannot reach this PC. It tells you to set
`bind = "0.0.0.0:47653"` in `config.toml` and restart. Add `advertised_addrs` in `config.toml` if
discovery picks the wrong network interface.

**If startup fails** (for example another process already uses TCP 47653, `config.toml` or
`macros.toml` is invalid, or the data directory is not writable), the window shows "Couldn't start
Open Deck" with the error text and **Retry** and **Quit** buttons. Fix the problem and click Retry.

## 1. Windows host prerequisites

- **Rust toolchain** installed via [rustup](https://rustup.rs/) (the project baseline is
  stable Rust 1.100.1, edition 2024). Verify with `rustc --version` and `cargo --version` in
  a new terminal after installation.
- **Visual Studio Build Tools** with the "Desktop development with C++" workload (MSVC
  linker and Windows SDK). rustup's default `stable-x86_64-pc-windows-msvc` toolchain needs
  these to link the host executable. No WebView2 or Node.js is required; `deck-host` is a
  terminal program.
- No Java/Android tooling is needed on the PC unless you also want to build the Android APK
  on it (see section 6).
- Git is optional unless you want to inspect/update a checkout.

Build the release binary from the repository root (PowerShell or cmd):

```powershell
cargo build -p deck-host --release
```

The binary is:

```text
target\release\deck-host.exe
```

## 2. Configuration and data directory

By default the host stores everything under the user's local app data directory:

- **Windows:** `%LOCALAPPDATA%\deck\`
- **Linux:** `~/.local/share/deck/` (or `$XDG_DATA_HOME/deck` when set)
- Override with `--data-dir <path>` (for example `.deck-dev` during development).
- The desktop app also writes `desktop.json` (window settings: keep running on close, start at
  login, theme, and the section that opens) and appends host diagnostics to `deck-desktop.log`.

On first run the host creates missing files in the data directory:

```text
config.toml          host/usage/system config
macros.toml          host-owned macro definitions (empty in real mode, with a comment header;
                     two sample macros with --dev)
layout.toml          the PC's page order and enabled flags (written when the Pages section saves)
identity/host.json   generated host id, name, self-signed TLS certificate and private key
devices.json         paired devices (created after the first successful pairing)
cache/usage.bin      normalized usage snapshot cache
```

You can pass a different config file with `--config <path>` and macros file with
`--macros <path>`. The complete runnable examples are
[examples/config.example.toml](../examples/config.example.toml) and
[examples/macros.example.toml](../examples/macros.example.toml).

### CLI flags

```text
Connect the Open Deck Android app to this PC over your local network.

Usage: deck-host [OPTIONS]

Options:
      --data-dir <DATA_DIR>    Directory for all Open Deck data files and cache
      --config <CONFIG>        Host settings file (TOML); defaults in data dir
      --macros <MACROS>        Macros file (TOML); defaults in data dir
      --bind <BIND>            Address to listen on, e.g. 0.0.0.0:47653
      --dev                    Simulate usage, sensors, and input for testing
      --advertise <ADVERTISE>  Extra address:port for phones (may be repeated)
  -h, --help                   Print help
  -V, --version                Print version

Examples:
  # Local simulated host for development (loopback only):
  deck-host --dev --data-dir .deck-dev --bind 127.0.0.1:47653

  # Live host on the LAN, advertising this PC's address:
  deck-host --advertise 192.168.1.20:47653

  # Custom config, macros, and data directory:
  deck-host --data-dir ./deck-data --config deck.toml --macros macros.toml

Run `deck-host --dev` to try pairing without provider credentials or PC input.
```

On Windows the default data directory is `%LOCALAPPDATA%\deck`; on Linux it is
`~/.local/share/deck`.

Behavior notes:

- **Real mode (default):** binds `0.0.0.0:47653` unless configured otherwise; advertises
  `host.advertised_addrs`, `--advertise` values, and (for a non-loopback bind) discovered
  non-loopback IPv4 interface addresses on the bound port; uses real
  Claude/OpenCode/Antigravity adapters, native system telemetry (plus optional LHM on any
  platform, native Linux `/sys/class/hwmon` + best-effort `nvidia-smi` sensors on Linux), and
  the platform input sink: Windows `SendInput`; Linux `/dev/uinput` virtual mouse and
  keyboard devices when the user has write access to `/dev/uinput` (otherwise an unsupported
  no-op sink), working system-wide under KDE Wayland and X11; other platforms unsupported.
  Linux text input supports printable ASCII plus newline/tab only (uinput has no Unicode
  codepoint event), while special keys, shortcuts, and pointer input work.
- **`--dev` (or `host.dev = true` in config):** forces simulated usage, system telemetry
  (including mock sensor values), and `MockInputSink`; if no `--bind` is given and the config bind is still the default
  `0.0.0.0:47653`, it binds `127.0.0.1:47653`. A loopback bind advertises only the loopback
  address (`127.0.0.1:<port>`, plus any explicit `host.advertised_addrs`/`--advertise`) and
  skips LAN address discovery; a non-loopback dev bind also advertises `127.0.0.1:<port>`
  and discovered LAN addresses. With a loopback bind the panel warns that a real phone
  requires `--bind 0.0.0.0:47653`; `--advertise` only adds another advertised address and
  cannot make a loopback listener reachable. Use `--bind 0.0.0.0:47653` (and optionally
  `--advertise`) to reach a real phone on the LAN. Dev mode creates two harmless sample
  macros (`echo_hello`, `list_data_directory`) on first run.
- Command-line `--bind` overrides config. `--dev` cannot be disabled by config once passed.
- Logging uses `tracing` and writes to stderr (ANSI colors only when stderr is a
  terminal); set `RUST_LOG=debug` (or `info`, the default) for verbosity.
- `--config` / `host.name`: `host.name` is only used when the identity file is first created. When it
  is not set, the PC's own name is used: `COMPUTERNAME` on Windows, and on Linux the first usable of
  `/proc/sys/kernel/hostname`, `/etc/hostname`, `HOSTNAME` and `HOST`. `Open Deck` is used when none of
  these gives a name. Changing `host.name` later does not rename an existing identity. Use the PC name field
  in the desktop Settings section instead. Edit `identity/host.json` only if you accept re-pairing
  implications.

### Config fields

`config.toml` is TOML with defaults for omitted fields:

```toml
[host]
# name = "Open Deck"           # optional; used when creating a new identity (default: the PC's name)
bind = "0.0.0.0:47653"         # listen address
advertised_addrs = []          # extra addr:port entries shown in the QR
pairing_ttl_secs = 300         # QR token lifetime; reprint interval = max(ttl - 60, 30)
dev = false                    # same as --dev

[usage]
manual_cooldown_secs = 60      # min 30: seconds between manual refreshes of one provider
idle_retry_secs = 600          # min 120: retry delay for providers that are not installed or signed out
max_backoff_secs = 1800        # min 300: longest wait after rate limits or repeated errors

[usage.claude]
enabled = true
poll_secs = 300                # min 120
# credentials_path = "C:\\Users\\you\\.claude\\.credentials.json"
# api_url = "https://api.anthropic.com/api/oauth/usage"

[usage.opencode]
enabled = true
poll_secs = 120                # min 30
api_key_env = "OPENCODE_API_KEY"
# credentials_db = "C:\\Users\\you\\.local\\share\\opencode\\opencode.db"
# usage_url = "https://opencode.ai/inference/go/v1/usage"

[usage.antigravity]
enabled = true
poll_secs = 180                # min 60
command = "agy"

[system]
sample_interval_ms = 1000
# lhm_url = "http://127.0.0.1:8085/data.json"
```

### Macros file

Macros are made in Open Deck on the PC, in the **Macros** section. The list is saved to `macros.toml`
in the data directory, and every paired phone or tablet shows it live. A new install has no macros.
The phone shows an empty state that says to make them in Open Deck on this PC.

Phones only see `id`, `label`, `description`, `group`, `icon`, `color`, and `confirm`. Keys, URLs,
commands, arguments, working folders, environment variables and script text stay on the PC.

#### Making and editing macros

- **Add macro** makes a blank macro, or adds one of the presets: Play / Pause, Next track, Previous
  track, Volume up, Volume down, Mute and Open a website. A preset is saved at once and opened for
  editing. The Open a website preset opens its form first, because it needs an address. Lock screen is not
  offered.
- Each macro has a name, a group, an icon (a short symbol of up to four characters, picked from a grid
  or typed), a colour from eight swatches, an optional description and an **Ask before running** switch.
  Then the fields for its kind:
  - **Key combination** records the keys you press, or picks a media key. Record captures Ctrl, Alt and
    Shift. A Windows or Super key cannot be recorded on this PC.
  - **Web link** takes an `http://` or `https://` address.
  - **Program** takes the program name or full path, the arguments (one per line), an optional working
    folder and a time limit in seconds.
  - **Script** takes an interpreter and the script text (see below).
- The up and down buttons move a macro in the list. The more menu duplicates or deletes it. Delete asks
  a second time.
- **Save** writes the file, and the phones update. The line under the form reads "Saved. Phones updated."
  **Revert** drops unsaved changes. **Test on this PC** runs the saved macro on this PC, without the
  phone's confirmation step.
- **Reload from file** reads `macros.toml` again. A file that fails validation is refused, the error is
  shown, and the list stays as it was.

#### The file

- Saving writes `macros.toml` in one step, and the previous version is kept as `macros.toml.bak`.
- Hand edits still work. They take effect the next time Open Deck starts, or after **Reload from file**.
- Saving from the window writes the whole file again, so comments written by hand are lost on the first
  save.
- A file that fails validation stops Open Deck from starting. The start-up card names the macro and the
  rule that failed. Fix the file and click **Retry**.

The rules below describe the file format. Every macro has a `kind`. The default is `command`.

| Kind | Required field | What it does |
|---|---|---|
| `command` | `command`, optional `args`, `cwd`, `env` | Runs one program with an argument array. No shell is involved. |
| `hotkey` | `keys` | Presses a key combination on this PC. |
| `url` | `url` | Opens an `http://` or `https://` link in the default browser. |
| `script` | `interpreter`, `script` | Runs a script with the chosen interpreter. |

Fields that belong to another kind are an error. For example, `command` on a hotkey macro
or `keys` on a command macro stops the host from starting.

Common fields for every kind:

- `id`: required. Lowercase letters, digits, `-` or `_`, up to 64 characters. Ids must be unique.
- `label`: required. 1 to 48 characters after trimming.
- `description`, `group`: optional text.
- `icon`: optional. A short symbol of at most 4 characters, such as `>>` or `+`.
- `color`: optional `#RRGGBB`. Defaults to `#5EEAD4`.
- `confirm`: optional. When `true`, the phone asks before the macro runs. Defaults to `false`.
- `timeout_secs`: optional, 1 to 3600. Defaults to 30. Command, url and script macros stop after this
  time and their process tree is killed. Hotkey macros accept it but finish immediately.

Hotkey macros (`kind = "hotkey"`):

- `keys` is a list of 1 to 5 lowercase entries. The entries before the last are modifiers:
  `ctrl`, `alt`, `shift`, or `meta`, each at most once. The last entry is the key.
- The last entry must be a letter (`a` to `z`), a digit (`0` to `9`), `f1` to `f12`, or one
  of: `enter`, `escape`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`, `page_up`,
  `page_down`, `up`, `down`, `left`, `right`, `space`, `volume_up`, `volume_down`, `mute`,
  `play_pause`, `next_track`, `prev_track`, `stop_media`.
- `["volume_up"]` and `["ctrl", "shift", "escape"]` are valid. `["ctrl"]` alone is not, and
  neither is a modifier listed twice.
- Hotkeys need mouse-and-keyboard access on the PC. On Linux, the Checks card in the Open Deck
  window offers a fix for `/dev/uinput` access. On Windows, keys reach ordinary desktop
  windows only (see troubleshooting).
- A paired phone with the Macros (run) scope can run hotkey macros. The Mouse & keyboard
  scope is not needed for them.
- The run record reads `Pressed ctrl+alt+t` after a press. A failed press reads
  "Couldn't press the keys on this PC".

URL macros (`kind = "url"`):

- `url` must start with `http://` or `https://` (the scheme is case-insensitive). Other
  schemes such as `file:` or `javascript:` are rejected.
- The URL has no spaces or control characters, is at most 2048 bytes, and includes a host
  after `://`.
- The host opens the link with `xdg-open` on Linux, `open` on macOS, and
  `rundll32 url.dll,FileProtocolHandler` on Windows. No shell is used. A zero exit code counts
  as opened; the page itself is not checked.
- The run record shows only the host name, for example `Opened example.com`. Paths, queries,
  and user information in the URL are never written to the run record or the logs.

Command macros (`kind = "command"`) keep the rules they have always had: the `command`
must not be empty, `args` is an array of strings passed as argv, and `env` maps strings to
strings. Commands never run through an implicit shell.

Script macros (`kind = "script"`):

- `interpreter` is one of `sh`, `bash`, `python`, `powershell`, `cmd` or `autohotkey`. The editor
  offers only the interpreters found on this PC. The others are shown disabled, with the reason.
  `python` runs `python3` on Linux. `powershell` runs `pwsh` on Linux and Windows PowerShell on Windows.
  `cmd` and `autohotkey` are for Windows only.
- `script` is the script text, 1 to 16384 bytes of UTF-8. The text is saved in `macros.toml` on this PC
  and is never sent to a phone or written to the logs.
- A run writes the script to an owner-only temporary file, runs it with the interpreter, and deletes the
  file when the run ends. A missing interpreter fails the run with "Interpreter not found on this PC".
  The rules are in [security.md](security.md#script-macros).
- The editor offers an example script for each system. On Linux, `sh` runs `xdg-open "$HOME"`. On
  Windows, PowerShell runs `Start-Process $env:USERPROFILE`, and AutoHotkey v2 sends a key chord.
- Script macros have not been run on Windows. The checks are in [smoke-test.md](smoke-test.md), section 12.

The complete runnable examples are
[examples/macros.example.toml](../examples/macros.example.toml).

## 3. Provider setup

Set up only the providers you use; disabled providers can be turned off with `enabled =
false` (they then do not appear in usage snapshots). All provider state is read on the host;
no credentials are sent to the phone.

### Claude (Claude Code credentials)

1. Sign in with Claude Code on the PC so it creates its credentials file. The host reads
   `claudeAiOauth.accessToken` (and optional `subscriptionType`) from:
   - `usage.claude.credentials_path` if set, else
   - `%CLAUDE_CONFIG_DIR%\.credentials.json` if `CLAUDE_CONFIG_DIR` is set, else
   - `%USERPROFILE%\.claude\.credentials.json` (on Linux/macOS:
     `$HOME/.claude/.credentials.json`).
2. If the login is expired or missing, the Usage page shows `Sign in needed` with "Claude
   login expired. Open Claude Code to refresh." / credentials not found. Open Claude Code on
   the PC to refresh the login, then tap the refresh icon (or wait for the next poll).
3. The host calls `https://api.anthropic.com/api/oauth/usage` with the bearer token and
   `anthropic-beta: oauth-2025-04-20`. This endpoint is **undocumented by Anthropic** and is
   a community-verified contract as of December 2026, not an official API guarantee. It may
   change; if it breaks, the provider shows an error/stale state rather than fabricated data.

### OpenCode Go

1. Sign in to OpenCode Go with OpenCode on the PC. The host automatically reads the active
   `opencode-go` credential (read-only) from OpenCode's local store:
   - `~/.local/share/opencode/opencode.db` on Linux/macOS
     (`$XDG_DATA_HOME/opencode/opencode.db` if `XDG_DATA_HOME` is set;
     `%USERPROFILE%\.local\share\opencode\opencode.db` on Windows); `OPENCODE_DB`
     overrides the path if set.
   - `usage.opencode.credentials_db` overrides the path if configured (useful for custom or
     nonstandard OpenCode installs).
   The database is only opened read-only and is never created, modified, or migrated. The
   stored key is sent only as a bearer token to the usage endpoint and is never sent to the
   phone or logged.
2. Optional environment override: set the env var named by `usage.opencode.api_key_env`
   (default `OPENCODE_API_KEY`) if you prefer an explicit key. A non-empty env key takes
   precedence over the stored credential even when the store has a key.

   ```powershell
   setx OPENCODE_API_KEY "your-key-here"
   ```

   `setx` updates the persistent user environment, but **only new terminals/windows** see
   it. Open a new terminal before starting `deck-host`. To set it only for the current
   session, use `$env:OPENCODE_API_KEY = "your-key-here"` instead.
3. On each fetch the host uses the env key if set, otherwise the stored key, and calls
   `https://opencode.ai/inference/go/v1/usage` with a bearer token. If neither is available,
   the page shows `Sign in needed` with "OpenCode Go API key is unavailable. Set
   OPENCODE_API_KEY on the host or sign in to OpenCode Go." If a stored key is rejected
   (401/403), sign in to OpenCode Go again or update the key env var on the host; if an env
   key is rejected, update that env var. After changing an env var, open a new
   terminal/restart the host.

### Antigravity

1. Install Antigravity CLI **1.5.22 or newer** so `agy usage --json` exists, and sign in
   with a supported account. Quota usage is **not available with API-key login**; `agy
   usage --json` must be usable from the same environment that runs `deck-host`.
2. Verify on the PC:

   ```powershell
   agy usage --json
   ```

   The host requires top-level `status == "SUCCESS"`, `command.name == "usage"`, and
   `command.data.groups[]` buckets. It runs the command from `usage.antigravity.command`
   (default `agy`) with arguments `usage --json`, a 15 s timeout, and a 1 MiB output cap.
3. If `agy` is not on PATH for the host process, set `command` to its full path in
   `config.toml`, or ensure it is on PATH before launching `deck-host`. Missing binary shows
   `Unavailable` with "Antigravity CLI (agy) not found. Install Antigravity CLI 1.5.22+."
   Antigravity CLI versions before 1.5.22 cannot report usage, so the Usage page shows them as Not available with a hint to update.

### Usage polling, rate limits and missing providers

The host only asks providers for usage while a phone is on the Usage page. With no phone
watching, there are no provider requests and no `agy` runs.

- **Poll intervals:** Claude 300 s, OpenCode Go 120 s, Antigravity 180 s by default. A
  configured `poll_secs` below the minimum (Claude 120, OpenCode 30, Antigravity 60) is
  raised to that minimum, so a config file cannot make the host poll faster than this.
- **When a phone starts watching:** if the last successful reading is younger than the poll
  interval, the host sends the cached reading and makes no request. Otherwise it fetches once.
- **Restarts:** the cache (`cache/usage.bin`) keeps each provider's next allowed check. A
  restart does not clear an active rate-limit wait or fetch a fresh reading that is still
  within its poll interval.
- **Rate limits:** after a provider answers "too many requests", the next attempt waits the
  longer of the provider's `Retry-After` and twice the poll interval. Each further
  consecutive rate limit doubles that wait, adds up to 10 percent random jitter, and is
  capped by `max_backoff_secs` (default 1800). A successful fetch resets the wait. Other
  errors back off from the poll interval, doubling up to the same cap.
- **Manual refresh:** each provider can be refreshed once per `manual_cooldown_secs`
  (default 60). A refresh during a backoff does not call the provider; the phone shows the
  remaining wait instead. Pull to refresh on the phone asks for each provider that is not in the Not
  available state. A provider that is backing off is not called.
- **Not available:** a provider that is not installed or not signed in, and has no cached
  windows, is checked again after `idle_retry_secs` (default 600), not after every poll
  interval. It is shown on the phone as a compact "Not available" row with the host's reason,
  and "Check again" works once per cooldown.
- **Phone buttons:** the refresh icons lock for 30 s after a tap. When the host rate-limits a
  refresh, the icon stays locked for the wait the host gives, and its accessible name reads the
  remaining time. The rate-limit message is "Refresh rate limited; try again in Ns." and it carries
  the seconds in its text, so the phone reads the wait from there.
- **Cards:** the cards show a state badge (`Live`, `Stale`, `Sign in needed` and so on) and a warning
  banner when a provider has a problem. They do not show update times or a countdown to the next
  check.

Check the values in `config.toml` if a provider still returns rate limits. Raising
`poll_secs` and `max_backoff_secs` reduces requests further.

### Live-mode hardware sensors

Base CPU/memory/network/disk metrics come from `sysinfo` and need no extra software.
Hardware sensor collection depends on the platform; `--dev` values are simulated and do
not read real sensors.

**Linux (native, no extra setup):** the host reads `/sys/class/hwmon` directly, read-only
and without root. Temperature (`temp*_input`, millidegrees Celsius), fan (`fan*_input`,
RPM; 0 RPM is preserved), and plausible power (`power*_average`), voltage (`in*_input`),
and clock (`freq*_input`) readings are included with readable labels/groups, for example
`CPU Tctl` (group CPU), `GPU edge` (GPU), `NVMe Composite` (Storage), `CPU fan`/`GPU fan`
(Fans), and Wi-Fi/motherboard/other readings. Unreadable, negative, non-finite, or
implausible values are skipped, and output is capped at 64 sensors.

When `nvidia-smi` is installed locally, the host also runs it once per sample with a short
(~700 ms) timeout to read the first GPU's temperature, utilization, and memory
(`GPU Core`, usage %, used/total bytes). Missing `nvidia-smi`, failures, timeouts, or
`[N/A]` values silently omit the NVIDIA fields; no output is logged. AMD/Intel GPU hwmon
chips (for example `amdgpu`) still contribute `GPU ...` sensors. On Linux without any
readable sensors, the System page honestly shows "No temperature or fan sensors reported."

**Windows (optional LibreHardwareMonitor):** temperature, fan, power, load, voltage, and
clock sensors come from a **user-run** LibreHardwareMonitor (LHM) web server:

1. Download and run LibreHardwareMonitor on Windows (run as administrator if you need
   motherboard/CPU sensor access; some sensors require admin/kernel driver access).
2. In LHM: **Options → Remote Web Server → Run**, port `8085` (default), bound to localhost.
3. Verify `http://127.0.0.1:8085/data.json` returns JSON in a browser on the PC.
4. Set `lhm_url` in `config.toml`:

   ```toml
   [system]
   sample_interval_ms = 1000
   lhm_url = "http://127.0.0.1:8085/data.json"
   ```

5. Restart `deck-host`. The host fetches `lhm_url` each sample with a 2 s timeout and no
   redirects. If LHM is not running or returns invalid data, the System page still works and
   simply shows no LHM sensors ("No temperature or fan sensors reported." if no native Linux
   sensors exist either). Keep the LHM web server bound to localhost; it has no
   authentication. On Linux, LHM is only fetched if configured and native hwmon sensors are
   appended alongside it; macOS and systems with no sensors show the honest no-sensor state.

## 4. Windows Firewall (private network only)

The default host listens on TCP `47653` on all interfaces. To allow phones on your trusted
private LAN and block public networks, create an inbound rule for the Private profile. In an
**administrator** PowerShell:

```powershell
New-NetFirewallRule -DisplayName "Open Deck (Private)" `
  -Direction Inbound -Protocol TCP -LocalPort 47653 `
  -Profile Private -Action Allow
```

Or use **Windows Defender Firewall with Advanced Security → Inbound Rules → New Rule →
Port → TCP → 47653 → Allow the connection → Private only**.

Discovery also needs multicast DNS, which uses UDP port 5353. The host advertises itself on the
Private network and the phone browses for it. If phones never find the PC on their own, check
that inbound UDP 5353 is not blocked on the Private profile. Saved addresses still work without
discovery, so this is not needed for pairing that already succeeded. Do **not** enable the rule for
Public networks, and do not port-forward `47653` on your router. If you change `host.bind`
to another port, allow that port instead and make sure advertised addresses include it.

## 5. Run the host and pair (CLI alternative)

The desktop app in section 0 is the primary way to run the host. The CLI below remains fully
supported, uses the same data files/credentials, and prints the same pairing QR and link in a
terminal instead of a window.

From the repository root (or wherever `deck-host.exe`/your checkout is):

```powershell
# Dev/simulated mode on loopback (emulator or local testing):
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653

# Real mode, LAN:
.\target\release\deck-host.exe
# or explicitly advertise the PC's LAN address if auto-discovery picks the wrong NIC:
.\target\release\deck-host.exe --advertise 192.168.1.20:47653
```

On startup the host prints a pairing panel with:

- host name and `host_id`, `Mode` (`Development: simulated usage, sensors, and input`
  or `Live: real providers and PC sensors`), advertised addresses, data dir, config and
  macros paths, and the certificate `SHA-256 fingerprint`;
- a `PAIR A PHONE` block with the steps;
- a terminal QR code for the browser pairing link
  `https://<PC address>:<port>/#pair=<token>&fp=<fingerprint>&host=<id>&name=<name>&addr=<address>`, and two
  single-line links: `Pairing link: https://...` (the browser link, also what the QR encodes) and
  `App link: deck://pair?...` (the app link);
- the reprint cadence, a reminder that each code is single-use, and a note to approve only
  a phone you just tried to pair.

The QR/token is freshly generated at startup and rotated/reprinted every
`max(pairing_ttl_secs - 60, 30)` seconds (240 s at the default 300 s TTL). The previous
token becomes invalid immediately on rotation; the printed QR/link always corresponds to the
currently active token. Leave the terminal open; pairing notifications and audit logs also
appear there. Stop the host with Ctrl+C.

When a phone submits a valid pairing request, it receives `PairPending` and the terminal
prints:

```text
PAIRING REQUEST

Device            <device name>
Address           <ip:port>
Requested access  Usage limits
                  PC metrics
                  Macros (view)
                  Macros (run)
                  Mouse & keyboard

Only approve if you just scanned or pasted a pairing code from this PC.
Approve this phone? [y/N]
```

Type `y` or `yes` and press Enter to approve; anything else (or closing stdin) denies. The
approval prompt blocks other pairing requests until answered; there is no separate prompt
timeout.

### Pairing steps on the phone

1. Build and install the Android app (section 6), or leave it uninstalled to use the browser. Connect
   the phone to the **same LAN/Wi-Fi as the PC** (guest/AP isolation can block this).
2. Open the phone's camera app and scan the QR code shown on the PC window or terminal. The QR always
   encodes the `https://` browser pairing link with the app fields in the link, so the camera app opens
   that browser page first. On Android, the page builds the `deck://pair` link from those fields and
   tries the app once: with the Open Deck app installed, the app opens from that handoff and pairs, and
   the page stands down; without the app, the browser page pairs. On iPhone, iPad and desktop browsers
   the page pairs in the browser without trying the app. The first time, the browser shows a certificate
   warning; open the details and continue to the page. The web page shows the certificate note once per
   browser.
3. You can also pair from inside the app: tap **Scan QR on PC**, allow camera permission, and point
   the camera at the QR code. Or tap **Paste pairing link**, paste either link printed by the host or
   copied from the PC window, and tap **Pair**; the app reads both the `https://` browser link and the
   `deck://pair?...` app link.
4. The app shows "Connecting to host..." then "Waiting for approval on your PC...". Approve the request
   on the PC (above). If you deny, the app shows "Denied on host" (or a generic pairing-code error for
   invalid/expired links) and you can retry with a fresh QR. On a phone that is paired to the PC
   already, scanning opens the app with an "already paired" note instead of pairing again; if the app
   is paired to a different PC, it says to remove that PC in Settings first.
5. After approval the phone saves the pairing, reconnects by signing the auth challenge, and
   opens the home screen. On Android 13+ it also requests notification permission; allow it
   so the foreground connection notification can be displayed. The app starts a foreground
   service (`connectedDevice`) with an ongoing notification while paired.

## Use Open Deck in a browser

The PC also serves the phone pages as a web app on the same port. Any browser on the same network
can use it, with no app to install. Browser access is switched on by default. It can be turned off
in Settings on the PC window (the same setting as `web.enabled` in the config file). When it is off,
browsers get a short "off" page and cannot pair.

1. Start Open Deck on the PC and scan the QR code in the PC window with the phone's camera app. The
   camera opens the browser link, which has the form
   `https://<PC address>:<port>/#pair=<token>&fp=<fingerprint>&host=<id>&name=<name>&addr=<address>`.
   You can also press the **Copy pairing link** button in the PC window and paste that link into the
   phone's browser. The token is single-use and expires, so use the link that is showing now.
2. On Android, the page first tries the app once: if Open Deck is installed it opens and pairs there,
   and this browser page stands down with a note that the app is handling the pairing. If the app does
   not open within about a second and a half, or on iPhone and other devices, the browser page continues
   on its own. During the attempt an "Open the app" link is shown as a fallback.
3. The first visit shows a certificate warning (see below). Open the details and continue to the page.
   The pairing page explains this warning once per browser.
4. The PC asks "Approve this browser?". Approve only when you just opened the link from this PC.
   Say no to anything you did not expect.
5. The browser shows the same pages as the phone app: a home screen with Monitor, Buttons, Media and
   Input cards and a Settings row, and the Usage, System, Macros, Media, Keyboard and Touchpad pages
   behind those cards.

**The certificate warning.** Open Deck makes its own certificate on the PC, and no browser trusts
that certificate, so the browser warns once for this PC. The warning means the connection is
encrypted but the browser cannot check who the PC is. That check is why the PC asks you to approve
the browser, and why you should only continue when the link came from your own PC window. The same
note appears once on the pairing page and in the PC window's pairing steps.

**Full screen and the iPhone.** Browsers do not show a full screen mode on their own. On iPhone and
iPad, open the Share menu and choose Add to Home Screen, then open Open Deck from the home screen.
The pairing page shows this hint when full screen is not available, so it appears where iPhone owners
land first. On browsers that allow it, the full screen button in the home header hides the browser's
address bar. Headless tests cover the button, the hint and the page flow, but a real phone browser has
not been checked for this (see [smoke-test.md](smoke-test.md)).

**Browser limits.**

- The PC must be running and reachable. The pages do nothing offline, and a dropped connection
  shows a reconnecting state.
- Pairing is kept by this browser: a random device key stays in the browser's storage and cannot
  be exported, and the PC identity is remembered. Clearing site data forgets the pairing, and so
  does Forget this PC in the page's Settings. Forgetting only clears this browser. The PC still
  lists the browser until it is removed on the PC.
- Keyboard and touchpad input use the browser's own events, so some keys and gestures a phone's
  own keyboard or the Android app handles may behave differently. On the Touchpad page, use one
  finger to move the pointer and two fingers to scroll, and keep the finger on the pad; the browser
  check covers finger-sized touch contacts and drags that leave the pad.
- Only the pages the PC has switched on appear; a hidden page's group card is hidden too.

## 6. Build and install the Android app

The app is a native Kotlin/Compose project with pinned versions (Gradle wrapper 9.3.1, AGP
8.12.0, Kotlin 2.1.20, JDK 17, Android SDK platform 36, build-tools 36.0.0). Do not change
versions without user approval; see [development.md](development.md#frozen-toolchains).

Prerequisites on the build machine:

- JDK 17 on PATH / `JAVA_HOME` (Temurin 17.0.20.1 is the pinned baseline).
- Android SDK with platform `android-36` and build-tools `36.0.0`; set `ANDROID_HOME`
  (for example `C:\Users\you\AppData\Local\Android\Sdk` or `/home/cane/Android/Sdk`) or
  provide an untracked `android/local.properties` containing `sdk.dir=...`. Do not commit
  `local.properties`.
- `adb` from platform-tools for installing to a device.
- First Gradle resolution needs access to the normal dependency repositories (google(),
  mavenCentral(), gradlePluginPortal()); the wrapper distribution 9.3.1 must be resolvable or
  cached.

Build and run JVM unit tests from the repository root:

```bash
cd android
./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon
cd ..
```

The debug APK is `android/app/build/outputs/apk/debug/app-debug.apk`. Install it on a
connected phone/emulator:

```bash
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
```

`--dev` host with `--bind 127.0.0.1:47653` is only reachable from an emulator using host
loopback or adb reverse; for a physical phone use `--bind 0.0.0.0:47653` (and
`--advertise <pc-lan-ip>:47653` if needed) so the QR lists an address on the LAN.

### Phone pages and settings

The pages and their order come from the PC. In the **Pages** section of Open Deck on the PC, each
page can be turned on or off and moved up or down. The phone follows that layout live, and it keeps
the last layout it received for each paired PC, so its cards are right at launch and while the PC is
offline. At least one page must stay on. The six pages are Usage, Macros, Media, System, Touchpad and
Keyboard. A phone cannot add or remove a page.

The phone opens on a **grouped home screen** with four cards, in the order of their first enabled page
in the PC layout:

- **Monitor** shows live CPU and GPU readings and opens the Usage and System pages with a Usage /
  System segment switch.
- **Buttons** shows up to four macro keys with their icons and opens the Macros page.
- **Media** shows what is playing and play, pause, previous and next, and opens the Media page.
- **Input** shows Keyboard and Touchpad shortcuts and opens those pages with a Keyboard / Touchpad
  segment switch.

Disabled pages drop out of their card, a card with no enabled page is hidden, and a **Settings** row
sits at the bottom of the home screen. The home screen watches the System, Macros and Media streams
while it is open; opening a group watches that page's streams. The opened page has a back chevron to
return home, and the Android back button also returns home. Rotation keeps the open page and the
selected segment. When no page is enabled at all, an empty state with an open-settings action shows.
A phone that talks to an older PC, one without the page layout, waits 3 seconds for a layout and then
shows all six pages in the default order.

The **Settings sheet** opens from the Settings row at the bottom of the home screen. Its dot shows
the connection: green when connected, amber while reconnecting and red when offline. While the
phone is reconnecting or offline, a slim banner slides in over the top of the page with the PC name.
The banner does not move the page content, and tapping it opens Settings. The Settings sheet has
these sections, in this order:

- **Appearance.** **Colour theme** shows the current theme. Tapping it opens a list of the ten themes, each
  with its colours. The theme applies at once and is saved on the phone.
- **Controls.**
  - **Mouse pointer speed** from 0.5x to 2.5x. It scales touchpad movement on the phone before the
    pointer is sent to the PC.
  - **Natural scroll**, on by default. Two-finger scrolling moves the content with your fingers.
    Turn it off to reverse the direction.
  - **Haptic feedback**, on by default. Short ticks on keyboard keys, macro taps, drag-lock toggles and
    pull to refresh.
  - **Keep screen on while the app is open**, off by default. The screen stays awake while the home
    screen is open.
- **Pages.** The PC's pages in order, with the sentence "Pages are set in Open Deck on your PC." There
  are no switches or reorder controls on the phone.
- **About.** The Open Deck version, the name of the paired PC (the phone refreshes it on every connect),
  the connection state in words, and **Forget this PC**, which asks first.

The phone's own settings are stored in a separate DataStore file and are not sent to the PC. The page
layout is stored in the phone's `deck_pages` DataStore, under one key for each paired PC.

## 7. Troubleshooting

- **Desktop window says "Couldn't start Open Deck":** the card shows the exact error. For
  `Couldn't listen on 0.0.0.0:47653: Address already in use`, another host/process owns TCP
  47653. Close it (or set another `bind` in `config.toml`) and click **Retry**. For config or
  macros errors, fix the named file and click **Retry**; no relaunch is needed. Diagnostics
  are appended to `deck-desktop.log` in the data directory.
- **Desktop window shows the amber "Loopback only" banner:** the host is bound to
  `127.0.0.1`, so phones cannot connect. Edit `bind = "0.0.0.0:47653"` in `config.toml` (or
  launch with `--bind 0.0.0.0:47653`), then close and reopen the window (or use **Retry** only
  when the host is in the error state). `--dev` intentionally defaults to loopback.
- **Desktop pairing request never appears / phone waits:** keep the Open Deck window open
  and check its **Pairing request** card; the approval gate serializes requests, so answer
  Approve or Deny on the current card first. Closing the window denies a pending request.
- **Windows shows a warning before `DeckHost-Setup.exe` or `DeckHost.exe` runs:** the files are not
  code signed. Run only a build you made yourself or downloaded from a source you trust. This
  repository's checks did not run the executable on Windows.
- **Pairing link/QR expired or rejected:** the token rotates every
  `max(pairing_ttl_secs - 60, 30)` seconds (240 s default) and expires after
  `pairing_ttl_secs`. Wait for the next QR/reprint in the host terminal (or restart the host)
  and scan/paste the fresh link. Rotating immediately invalidates the old token, so an old
  link cannot be approved; "Pairing code invalid or expired" is deliberately generic. If
  scanning a stale terminal screenshot or copied link, it will fail.
- **Phone cannot reach the host / "Could not reach the host at any listed address.":**
  confirm phone and PC are on the same LAN and that client isolation is off. Ensure the host
  binds an address the phone can reach (`0.0.0.0:47653`, not `127.0.0.1:47653`; loopback is
  only for local/emulator testing). Check the `Addresses` lines in the pairing panel; if the
  discovered LAN IP is wrong (VPN/virtual adapters), pass `--advertise <pc-lan-ip>:47653` or
  set `host.advertised_addrs` and re-pair/scan a fresh QR. Allow inbound TCP 47653 on the
  Windows Firewall **Private** profile and confirm the network profile is Private. If the phone
  never finds the PC, see [Discovery and its limits](#discovery-and-its-limits).
- **The browser shows a privacy warning on the first visit:** this is expected. This PC issues its
  own certificate, so the browser warns you before it trusts the page. Open the details and
  continue to the page.
  The connection is still encrypted, and the PC still asks you to approve the browser. Only
  continue when the link came from your own PC window. The pairing page shows this note once per
  browser, and the PC window's pairing steps say the same.
- **The touchpad does not move the pointer in a phone browser:** use one finger on the pad and keep
  the finger on the pad while dragging. Two fingers scroll. The page uses the browser's own pointer
  and touch events. Record the browser, phone and what happened for [smoke-test.md](smoke-test.md).
- **Scanning the QR code on the phone does nothing with the camera app:** the camera app opens the
  `https://` browser link, and on Android that page tries the `deck://pair` app link once. If the
  camera app does not open the link, open the link in a browser instead, or open Open Deck and use
  **Scan QR on PC** or **Paste pairing link**. If the page opens but the app does not, the browser
  page continues on its own. On iPhone, scan with the camera app to open the browser, then choose
  Add to Home Screen from the Share menu if you want full screen.
- **"Denied on host":** the operator answered anything other than `y`/`yes` (or stdin
  closed) in the CLI, or clicked **Deny** in the desktop window (closing the window while a
  request is pending also denies). Start pairing again with a fresh QR and approve.
- **Approval prompt seems stuck / another pairing waits:** the operator hasn't answered; the
  pairing gate serializes approvals. Answer the prompt/card or restart the host.
- **"Authentication failed" / stale pairing after host changes:** if the device was removed
  from `devices.json` or the stored key no longer matches, the host returns authentication
  failure. If the host identity/certificate was deleted/regenerated, the phone fails the TLS
  pin before opening the socket and keeps reconnecting; there is no separate re-pair flow
  without Forget. In either case on the phone open **Settings** and use **Forget this PC** in About, then pair again
  with a fresh QR. On the host, verify `devices.json` and `identity/host.json` were not
  unintentionally deleted/regenerated.
- **Provider shows "Sign in needed" / stale:** for Claude, sign in/refresh in Claude Code and
  confirm the credentials path (or set `credentials_path` / `CLAUDE_CONFIG_DIR`); for
  OpenCode, sign in to OpenCode Go on the PC so OpenCode's local store has an active
  `opencode-go` credential (the host reads it read-only), or confirm `OPENCODE_API_KEY` /
  the configured `api_key_env` is set in the environment of the terminal/window that
  launched `deck-host` (after `setx`, open a new terminal) and the key is valid; for custom
  OpenCode installs set `usage.opencode.credentials_db`; for
  Antigravity, confirm CLI 1.5.22+, a non-API-key login with quota access, and that `agy
  usage --json` succeeds from the same environment. Check the host terminal logs and the
  provider's message on the Usage page. Cached windows remain visible marked `Stale` when
  refresh fails. A manual refresh is limited to once per `manual_cooldown_secs` (60 s by default)
  per provider, and a refresh during a provider's rate-limit wait is refused until the wait ends.
- **Live-mode sensors missing or show "No sensor":** `--dev` always shows simulated mock
  values; live mode reads real sensors. On **Linux**, confirm `/sys/class/hwmon/hwmon*`
  exists and is readable (no root is required; the host reads `name`, `temp*_input`/
  `*_label`, `fan*_input`/`*_label`, and optional power/voltage/clock files). For NVIDIA GPU
  temp/util/memory, confirm `nvidia-smi --query-gpu=temperature.gpu,utilization.gpu,memory.used,memory.total --format=csv,noheader,nounits`
  works in the same environment as the host; if it is missing/fails/times out, NVIDIA fields
  are simply omitted while AMD/Intel hwmon sensors and the rest of the snapshot still work.
  On **Windows**, confirm LibreHardwareMonitor is running with the Remote Web Server
  enabled, the URL matches `system.lhm_url` (default `http://127.0.0.1:8085/data.json`),
  `http://127.0.0.1:8085/data.json` loads in a PC browser, and run LHM as administrator if
  temperatures/fans require it. Base CPU/memory/network/disk still work without sensors, and
  platforms with no sensors (such as macOS) honestly show "No temperature or fan sensors
  reported."
- **Input does nothing on Windows:** clicks/keys only work on ordinary desktop windows; UIPI
  blocks elevated windows, and the secure desktop (UAC/lock screen) is not reachable. Confirm
  the device was granted `input control` at pairing.
- **Checks card shows Mouse and keyboard control on Linux:** click **Fix** and approve the prompt,
  or run the manual steps in section 0. The tarball installer does not install the udev rule, so
  this row is the usual way to set it up after a tarball install. Check that `/dev/uinput` is
  writable afterwards with `ls -l /dev/uinput`, and that the active user has an ACL on it with
  `getfacl /dev/uinput`.
- **Phone shows "Not available" for a provider:** the host could not find a usable login or CLI for
  that provider. The row shows the host's reason. The host checks the provider again after
  `idle_retry_secs` (600 s by default), and **Check again** works once per cooldown.
- **Phone label reads "Looking for this PC on your network":** the saved address failed and the
  phone is browsing with mDNS. It stops when the connection is ready again. If the label stays,
  check the Phone connection row on the PC's Checks card, then the discovery limits in section 0.
- **Desktop binary panics with a message about a missing library:** the plain `deck-host` binary and
  the tarball's installed binary do not check for desktop libraries. Install the packages listed in
  section 0 for your distribution, or run the AppImage, whose launcher prints them.
- **Input does nothing on Linux:** real mode (without `--dev`) needs write access to
  `/dev/uinput` for the user running `deck-host` (`[ -w /dev/uinput ]` should succeed; grant
  it with a udev ACL or `input` group membership, then restart the host). Without access the
  host falls back to an unsupported no-op sink. Check `/proc/bus/input/devices` for
  `Deck Virtual Mouse` and `Deck Virtual Keyboard` after startup (these are the device names the host creates), and confirm the paired
  device has `input control` scope. `--dev` always uses mock input. Linux text input is
  printable ASCII plus newline/tab only; non-ASCII characters are rejected (special keys
  and shortcuts still work). Virtual uinput devices work under KDE Wayland and X11 at the
  compositor level; secure/locked sessions or exclusive grabs may still block input.
- **Camera scanner unavailable:** grant camera permission in Android settings, or use **Paste
  pairing link** as a fallback.
- **Notification missing on Android 13+:** allow notifications for Open Deck; the foreground
  service notification may be hidden by system settings, but the service still keeps the
  process alive.
- **A pinned version/toolchain fails to resolve or build:** stop and ask the user before
  changing versions; the project versions (Gradle 9.3.1, AGP 8.12.0, Kotlin 2.1.20, JDK 17,
  SDK 36/build-tools 36.0.0, library pins) are frozen. `scripts/check.sh` runs the Windows
  GNU target check when `x86_64-w64-mingw32-gcc` is present (it passes here with mingw
  16.2.0) and prints a clear `SKIPPED` line otherwise; never install toolchains
  automatically.
- **Windows build fails during `ring` with a missing C compiler/headers:** ensure the MSVC
  Build Tools are installed for the default `x86_64-pc-windows-msvc` toolchain when building
  natively on Windows. On Linux, the Windows GNU target check requires
  `x86_64-w64-mingw32-gcc` (and the Windows headers it needs for `ring`); it is skipped when
  unavailable. Passing that type-check does not verify Windows runtime or hardware behavior.
