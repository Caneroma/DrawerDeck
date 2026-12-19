# Deck setup guide

This guide covers installing and running the prototype on a Windows PC host, configuring
optional providers, building/installing the Android app, pairing, and troubleshooting. For
the security model and limitations see [security.md](security.md).

> **Verification note:** The host's Windows GNU target type-check
> (`cargo check -p deck-host --target x86_64-pc-windows-gnu`) passes in the development
> environment with mingw (`x86_64-w64-mingw32-gcc` 16.2.0) and runs as part of
> `scripts/check.sh`. The native Windows MSVC release build and runtime, real provider
> endpoints, LibreHardwareMonitor, Windows Firewall/SendInput, and real Android device
> behavior have **not** been verified on Windows/Android hardware there. The Linux dev host,
> Linux native hwmon/nvidia-smi collection (via fake sysfs/fixture tests) and Linux
> `/dev/uinput` input mapping/encoder unit tests, Rust tests, Android JVM tests, and debug
> APK build are verified. Live Linux `/dev/uinput` virtual-device input still needs manual
> smoke verification. Treat the steps below as the intended procedure and record results in
> [smoke-test.md](smoke-test.md).
>
> Phone↔PC traffic stays on the LAN with no Deck relay or account service; the PC host makes
> outbound HTTPS requests to the configured Claude/OpenCode provider APIs (plus optional
> local `agy` CLI and optional local LibreHardwareMonitor HTTP server), so the PC needs
> outbound network access for those providers.

## 0. Desktop app (one click)

The desktop app is the primary way to run the host on Linux and Windows: it opens a native
**Deck Host** window, starts the host in the background, shows the pairing QR code, and asks
for **Approve**/**Deny** in the window. No terminal, flags, or separate `deck-host` process is
needed.

Build the release artifacts from the repository root on Linux (needs Docker for the portable
Linux build; for the Windows executable, `x86_64-w64-mingw32-gcc`; use `--linux-only` to skip
Windows):

```bash
./scripts/build-desktop.sh
# Portable Linux binary + AppImage only:
./scripts/build-linux-portable.sh
```

Artifacts (written to `dist/`, which is gitignored and not committed; the build script
maintains them locally):

| Platform | Path | How to launch |
|---|---|---|
| Linux | `dist/linux/Deck Host-x86_64.AppImage` | One-file AppImage wrapping the portable binary (+ `.sha256` checksum). Run it directly; on systems without FUSE use `APPIMAGE_EXTRACT_AND_RUN=1 "./dist/linux/Deck Host-x86_64.AppImage"`. |
| Linux | `dist/linux/Deck Host.desktop` | Double-click the launcher (KDE may ask once to trust/allow launching). It runs `dist/linux/deck-host` with `Terminal=false` and uses `dist/linux/deck-host.svg`. |
| Linux | `dist/linux/deck-host` | Portable stripped GUI binary built in Debian 11 (glibc 2.31). Run it directly (file manager or app launcher); no terminal window is needed. |
| Windows | `dist/windows/DeckHost-Setup.exe` (+ `.sha256`) | Per-user installer. Double-click it; no administrator rights are needed. It installs to `%LOCALAPPDATA%\Programs\Deck Host`, adds a Start Menu shortcut, and offers "Start Deck Host when I sign in" (unchecked by default). Uninstall from Windows Settings, Apps. The uninstaller keeps your data in `%LOCALAPPDATA%\deck`. Silent install: `DeckHost-Setup.exe /S`. |
| Windows | `dist/windows/DeckHost.exe` (+ `.sha256`) | Portable copy with no installer. It is a GUI-subsystem executable, so no console window opens, and it carries the app icon, version info and a per-monitor DPI manifest. |

**Portable Linux build:** the Linux binary is compiled inside Docker from
`packaging/linux/Dockerfile.build` (Debian 11 bullseye, glibc 2.31, Rust 1.100.1) so it links
only `GLIBC_` symbols up to `GLIBC_2.31`; the build script fails if a newer symbol appears.
The Docker image (`deck-linux-portable-builder`), Cargo target/registry volumes
(`deck-portable-target`, `deck-portable-registry`), and the `appimagetool` download/extract
and AppImage runtime cache (`${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/`) are reused across
rebuilds. If Docker
is unavailable, or when `--host-linux-build` is passed, `build-desktop.sh` falls back to a
host cargo build with a warning: that binary links this machine's glibc, is not portable to
older distros, and no AppImage is produced. `--no-appimage` skips the AppImage;
`--rebuild-image` rebuilds the Docker image without cache. `build-linux-portable.sh` also
runs a short launch smoke test (`--dev`, temp data dir, free loopback port) when a graphical
display is present (`--no-smoke` disables it).

**Linux compatibility (x86_64, X11/Wayland + OpenGL):**

- Intended targets: Ubuntu 20.04+, Debian 11+, Linux Mint 21+, RHEL/Rocky/Alma 9+, Fedora,
  Arch/Manjaro, openSUSE Leap 15.5+, with a working X11 or Wayland session and OpenGL/EGL.
- Not covered: glibc older than 2.31 (Debian 10, Ubuntu 18.04, RHEL 8), non-x86_64, headless
  or no-OpenGL systems, and musl-only distros such as Alpine. The AppImage does not bundle
  X11/Wayland/OpenGL system libraries.
- Verified only by build + smoke launch on the KDE Wayland development desktop here; the
  binary was not executed on every listed distribution.

On Windows with Rust installed you can also build it natively (PowerShell):

```powershell
cargo build -p deck-desktop --release
# target\release\deck-desktop.exe
```

**First launch (no arguments):**

- Opens the dark "Deck Host" window (`560x840`, resizable, minimum `460x660`) and starts the
  host immediately in **live mode**: real usage adapters (Claude Code credentials, OpenCode Go
  env or read-only local store, Antigravity `agy`), native PC sensors (Linux hwmon plus
  best-effort `nvidia-smi`; optional LibreHardwareMonitor via `system.lhm_url`), real input
  backend, and your `macros.toml`. Like the CLI live mode, it creates a starter `macros.toml`
  with six media hotkeys (see [Macros file](#macros-file)).
- Uses the standard per-user data directory: `~/.local/share/deck` on Linux (or
  `$XDG_DATA_HOME/deck`) and `%LOCALAPPDATA%\deck` on Windows. Files are the same as the CLI
  (`config.toml`, `macros.toml`, `identity/host.json`, `devices.json`, `cache/usage.bin`),
  plus a small diagnostic log `deck-desktop.log`. It never uses `.deck-dev`.
- Binds `0.0.0.0:47653` by default (from `config.toml` on first run) and advertises the
  discovered LAN IPv4 address(es), exactly like the CLI live mode. Allow TCP `47653` on the
  Windows Firewall **Private** profile (section 4) the first time.

**Pairing from the window:** open Deck on the phone, tap **Scan QR on PC**, and scan the QR
shown in the window (or use **Copy link** / **Paste pairing link** with the `deck://pair?...`
text in the darker well). When the phone's request reaches the PC, a **Pairing request** card
appears at the top of the window listing the device name, remote address, and the requested
access in plain names (Usage limits, PC metrics, Macros (view), Macros (run), Mouse &
keyboard; Unspecified access), with the reminder "Only approve if you just scanned or pasted a
pairing code from this PC." Click **Approve** to admit the phone or **Deny** to reject it —
nothing is approved automatically. After approval the card disappears, a brief "Paired
<name>" note appears, and the **Paired devices** card lists the phone from `devices.json`.
The QR and link rotate automatically every `max(pairing_ttl_secs - 60, 30)` seconds (240 s
default); each code is single-use. Closing the window minimises it and keeps the host running
(turn this off in **Settings**, and closing then stops the host, releases TCP 47653, and denies
any pending request). **Quit Deck Host** always stops the host and releases TCP 47653.

**Loopback-only notice:** if the host is bound to loopback (for example when started with
`--dev`, whose default bind is `127.0.0.1:47653`), an amber banner in the window says real
phones cannot reach this PC and tells you to set `bind = "0.0.0.0:47653"` in `config.toml` (or
launch with `--bind 0.0.0.0:47653`) and restart. The GUI has no `--advertise` flag; add
`advertised_addrs` in `config.toml` if LAN discovery picks the wrong interface.

**If startup fails** (for example another process already uses TCP 47653, `config.toml` or
`macros.toml` is invalid, or the data directory is not writable), the window shows "Couldn't
start Deck Host" with the exact error text and **Retry** / **Quit** buttons. Fix the problem
and click Retry to try again without relaunching; Quit exits. A fatal
error after startup is shown in the same error card.

**Advanced/testing flags** (optional; end users do not need them):

```text
--data-dir <PATH>   Use another data directory (config, macros, identity, devices, cache)
--bind <ADDR>       Listen address override, e.g. 0.0.0.0:47653 or 127.0.0.1:47654
--dev               Development only: simulated usage, sensors, and input; loopback default bind
-h, --help          Show help
```

`--dev` is for development and testing only: it serves clearly labeled simulated usage,
sensors, and input, and (like the CLI) switches the stock bind to `127.0.0.1:47653` when no
`--bind` is given. The CLI (`deck-host`, section 5) remains available unchanged for terminal
workflows and keeps writing the same data files.

**Compatibility status:** the portable Linux binary is built in Debian 11 (glibc ≤ 2.31)
and was launched and run on this KDE Wayland desktop (window opened, host listening in dev
and live-loopback modes); the `.desktop` file passes `desktop-file-validate`. Its AppImage
was extracted, inspected, and smoke-launched with `APPIMAGE_EXTRACT_AND_RUN=1` here; it was
not tried on every distro in the matrix above, and a FUSE-mounted launch was not exercised.
The Windows `.exe` was cross-built with mingw and verified as a
PE32+ GUI-subsystem binary, but its runtime, rendering, and pairing behavior have **not** been
verified on Windows in this environment. Treat the Windows desktop flow as needing the
hardware checks in [smoke-test.md](smoke-test.md) section 17.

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

On first run the host creates missing files in the data directory:

```text
config.toml          host/usage/system config
macros.toml          host-owned macro definitions (six media hotkeys in real mode;
                     two sample dev macros with --dev)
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
Connect the Deck Android app to this PC over your local network.

Usage: deck-host [OPTIONS]

Options:
      --data-dir <DATA_DIR>    Directory for all Deck data files and cache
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
- `--config` / `host.name`: `host.name` is only used when the identity file is first
  created (`COMPUTERNAME`/`HOSTNAME` fallback, then `Deck Host`). Changing it later does not
  rename an existing identity; edit `identity/host.json` only if you accept re-pairing
  implications (certificate stays the same if you edit only `host_name`).

### Config fields

`config.toml` is TOML with defaults for omitted fields:

```toml
[host]
# name = "Deck Host"           # optional; used when creating a new identity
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

`macros.toml` defines the buttons the phone can run. Each `[[macros]]` table is one macro.
Phones only see `id`, `label`, `description`, `group`, `icon`, `color`, and `confirm`. Keys,
URLs, commands, arguments, working directories, and environment variables stay on the PC.

On the first live-mode run the host creates `macros.toml` with six media hotkeys in the
`Media` group: Play / Pause, Next, Previous, Volume up, Volume down, and Mute. Commented
examples for a command, a hotkey, and a url macro follow them. The host never overwrites an
existing file. Edit the file freely, then restart the host to load changes. Delete the file
and start the host again to get the starter file back. A file that fails validation stops
the host from starting. The error names the macro and the rule that failed.

Every macro has a `kind`. The default is `command`.

| Kind | Required field | What it does |
|---|---|---|
| `command` | `command`, optional `args`, `cwd`, `env` | Runs one program with an argument array. No shell is involved. |
| `hotkey` | `keys` | Presses a key combination on this PC. |
| `url` | `url` | Opens an `http://` or `https://` link in the default browser. |

Fields that belong to another kind are an error. For example, `command` on a hotkey macro
or `keys` on a command macro stops the host from starting.

Common fields for every kind:

- `id`: required. Lowercase letters, digits, `-` or `_`, up to 64 characters. Ids must be unique.
- `label`: required. 1 to 48 characters after trimming.
- `description`, `group`, `icon`: optional text. `icon` is a short glyph such as `>>` or `+`.
- `color`: optional `#RRGGBB`. Defaults to `#5EEAD4`.
- `confirm`: optional. When `true`, the phone asks before the macro runs. Defaults to `false`.
- `timeout_secs`: optional, 1 to 3600. Defaults to 30. Command and url macros stop after this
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
- Hotkeys need mouse-and-keyboard access on the PC. On Linux, the Checks card in the Deck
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
   the PC to refresh the login, then tap **Refresh** (or wait for the next poll).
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
  remaining wait instead. Refresh all skips providers that are backing off or not available.
- **Not available:** a provider that is not installed or not signed in, and has no cached
  windows, is checked again after `idle_retry_secs` (default 600), not after every poll
  interval. It is shown on the phone as a compact "Not available" row with the host's reason,
  and "Check again" works once per cooldown.
- **Phone buttons:** Refresh and Refresh all lock for 30 s after a tap. When the host
  rate-limits a refresh, the button stays locked for the wait the host gives.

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
New-NetFirewallRule -DisplayName "Deck Host (Private)" `
  -Direction Inbound -Protocol TCP -LocalPort 47653 `
  -Profile Private -Action Allow
```

Or use **Windows Defender Firewall with Advanced Security → Inbound Rules → New Rule →
Port → TCP → 47653 → Allow the connection → Private only**. Do **not** enable the rule for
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

- host name and `host_id`, `Mode` (`Development — simulated usage, sensors, and input`
  or `Live — real providers and PC sensors`), advertised addresses, data dir, config and
  macros paths, and the certificate `SHA-256 fingerprint`;
- a `PAIR A PHONE` block with three steps;
- a terminal QR code and the raw `Pairing link: deck://pair?...` URI;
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

1. Build and install the Android app (section 6), connect the phone to the **same LAN/Wi-Fi
   as the PC** (guest/AP isolation can block this), and open **Deck**.
2. Tap **Scan QR on PC**. The first time, grant camera permission. Point the camera at the
   terminal QR code. Alternatively tap **Paste pairing link**, paste the raw `deck://pair?...`
   line from the host terminal, and tap **Pair**.
3. The app shows "Connecting to host..." then "Waiting for approval on your PC...". Approve
   the prompt on the PC (above). If you deny, the app shows "Denied on host" (or a generic
   pairing-code error for invalid/expired links) and you can retry with a fresh QR.
4. After approval the phone saves the pairing, reconnects by signing the auth challenge, and
   opens the home screen. On Android 13+ it also requests notification permission; allow it
   so the foreground connection notification can be displayed. The app starts a foreground
   service (`connectedDevice`) with an ongoing notification while paired.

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

## 7. Troubleshooting

- **Desktop window says "Couldn't start Deck Host":** the card shows the exact error. For
  `Couldn't listen on 0.0.0.0:47653: Address already in use`, another host/process owns TCP
  47653 — close it (or set another `bind` in `config.toml`) and click **Retry**. For config or
  macros errors, fix the named file and click **Retry**; no relaunch is needed. Diagnostics
  are appended to `deck-desktop.log` in the data directory.
- **Desktop window shows the amber "Loopback only" banner:** the host is bound to
  `127.0.0.1`, so phones cannot connect. Edit `bind = "0.0.0.0:47653"` in `config.toml` (or
  launch with `--bind 0.0.0.0:47653`), then close and reopen the window (or use **Retry** only
  when the host is in the error state). `--dev` intentionally defaults to loopback.
- **Desktop pairing request never appears / phone waits:** keep the Deck Host window open
  and check its **Pairing request** card; the approval gate serializes requests, so answer
  Approve or Deny on the current card first. Closing the window denies a pending request.
- **Windows SmartScreen warns about `DeckHost-Setup.exe` or `DeckHost.exe`:** the prototype is not
  code signed or reputation-aged; choose "More info → Run anyway" if you trust the build source,
  or build it yourself. Windows runtime behavior is not verified by this repository's checks.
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
  Windows Firewall **Private** profile and confirm the network profile is Private.
- **"Denied on host":** the operator answered anything other than `y`/`yes` (or stdin
  closed) in the CLI, or clicked **Deny** in the desktop window (closing the window while a
  request is pending also denies). Start pairing again with a fresh QR and approve.
- **Approval prompt seems stuck / another pairing waits:** the operator hasn't answered; the
  pairing gate serializes approvals. Answer the prompt/card or restart the host.
- **"Authentication failed" / stale pairing after host changes:** if the device was removed
  from `devices.json` or the stored key no longer matches, the host returns authentication
  failure. If the host identity/certificate was deleted/regenerated, the phone fails the TLS
  pin before opening the socket and keeps reconnecting; there is no separate re-pair flow
  without Forget. In either case on the phone use **Pages → Forget this PC**, then pair again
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
  refresh fails; manual Refresh is rate-limited to once per 5 s per provider.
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
- **Input does nothing on Linux:** real mode (without `--dev`) needs write access to
  `/dev/uinput` for the user running `deck-host` (`[ -w /dev/uinput ]` should succeed; grant
  it with a udev ACL or `input` group membership, then restart the host). Without access the
  host falls back to an unsupported no-op sink. Check `/proc/bus/input/devices` for
  `Deck Virtual Mouse` and `Deck Virtual Keyboard` after startup, and confirm the paired
  device has `input control` scope. `--dev` always uses mock input. Linux text input is
  printable ASCII plus newline/tab only; non-ASCII characters are rejected (special keys
  and shortcuts still work). Virtual uinput devices work under KDE Wayland and X11 at the
  compositor level; secure/locked sessions or exclusive grabs may still block input.
- **Camera scanner unavailable:** grant camera permission in Android settings, or use **Paste
  pairing link** as a fallback.
- **Notification missing on Android 13+:** allow notifications for Deck; the foreground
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
