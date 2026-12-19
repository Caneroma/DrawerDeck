# Deck development guide

This document is for contributors working on the prototype. For user setup see
[setup.md](setup.md); for the security contract see [security.md](security.md); for the wire
contract see [protocol.md](protocol.md).

## Repository and toolchains

Repository layout:

- `protocol/deck/v1/deck.proto` — shared protobuf schema; both Rust (`prost`) and Android
  (`protobuf-javalite` via the protobuf Gradle plugin, generating `com.rijhan.deck.proto`)
  compile from this single file.
- `crates/protocol` — Rust `deck-protocol` crate (`PROTOCOL_VERSION = 1`, generated `v1`
  module re-exported at crate root).
- `crates/host` — `deck-host` binary + library (`identity`, `qr`, `devices`, `pairing`,
  `usage`, `system`, `macros`, `input`, `server`, `router`, `config`, `main`) and tests under
  `crates/host/tests/`.
- `crates/desktop` — `deck-desktop` binary (`main.rs`, `host.rs`, `app.rs`, `helpers.rs`):
  eframe/egui 0.38.1 GUI host that runs the `deck-host` library in-process. Pure unit tests
  live in the same files (no window needed).
- `android/` — Gradle project, module `:app`, package/applicationId `com.rijhan.deck`,
  minSdk 26, compileSdk/targetSdk 36, Java 17. Main code under
  `android/app/src/main/java/com/rijhan/deck/`, JVM tests under
  `android/app/src/test/java/com/rijhan/deck/`.
- `docs/`, `examples/`, `scripts/check.sh`, `scripts/build-desktop.sh`,
  `scripts/build-linux-portable.sh`, `packaging/linux/deck-host.svg`,
  `packaging/linux/Dockerfile.build` (Debian 11 portable build image).
- `.superpowers/` holds task briefs/reports/ledger and is not part of the shipped app.

### Frozen toolchains

Never install, upgrade, downgrade, or modify toolchains/SDKs/global caches without explicit
user approval. Don't run `sdkmanager`. If a pinned version cannot resolve or work together,
stop and ask the user (status BLOCKED).

| Area | Pinned version |
|---|---|
| Rust | stable 1.100.1, edition 2024, Cargo workspace resolver 3 |
| JDK | 17 (17.0.20.1 Temurin) |
| Android SDK | platform 36, build-tools 36.0.0; minSdk 26, compile/target 36 |
| Gradle | wrapper 9.3.1 (`android/gradle/wrapper/gradle-wrapper.properties`) |
| AGP | 8.12.0 |
| Kotlin / Compose / serialization plugins | 2.1.20 |
| Compose BOM | 2025.06.01 |
| Protobuf | plugin 0.10.1, protoc 4.37.1, `protobuf-javalite` 4.37.1 |
| OkHttp | 5.1.0 |
| DataStore Preferences | 1.1.7 |
| lifecycle-runtime-compose / activity-compose | 2.9.1 / 1.10.1 |
| CameraX | 1.4.2 |
| ML Kit barcode-scanning | 17.3.0 |
| kotlinx-serialization-json | 1.8.1 |
| kotlinx-coroutines (android/test) | 1.10.2 |
| Rust crates | resolved in `Cargo.lock` (`tokio`, `tokio-rustls`, `tokio-tungstenite`, `prost` 0.14.6, `p256`, `rcgen`, `sysinfo` 0.33, `reqwest` 0.12, `clap` 4, `toml` 0.8, `windows` 0.57 for `cfg(windows)`, plus the desktop GUI stack `eframe`/`egui` 0.38.1 with `glow`, `default_fonts`, `x11`, `wayland`, `clipboard`, etc.) |

`android/local.properties` is machine-local and ignored. Do not commit build outputs,
`target/`, `.deck-dev/`, `android/.gradle/`, `android/**/build/`, or `.kotlin/`.

## Command matrix

Put Cargo on PATH first:

```bash
export PATH="$HOME/.cargo/bin:$PATH"
```

| Check | Command | Notes |
|---|---|---|
| Format | `cargo fmt --all -- --check` | Required |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` | Required, warnings are errors |
| Rust tests | `cargo test --workspace` | Unit + integration tests, includes `config_examples` |
| Example files | `cargo test -p deck-host --test config_examples` | Validates `examples/*.toml` parse/validate |
| Dev host smoke | `cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653` | Prints QR/link, waits for pairing; Ctrl+C exits |
| Android tests + APK | `cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon` | Use `ANDROID_HOME` or untracked `local.properties` |
| Desktop dev run | `cargo run -p deck-desktop -- --dev --data-dir /tmp/deck-desktop-dev --bind 127.0.0.1:47654` | Opens the GUI window with simulated providers; use a temp data dir and avoid `.deck-dev` |
| Desktop release artifacts | `./scripts/build-desktop.sh` (or `--linux-only`) | Portable Linux build in Docker (Debian 11 / glibc ≤ 2.31) + AppImage, `dist/linux/Deck Host.desktop` launcher/icon validation, and Windows GNU cross release; host Linux fallback with `--host-linux-build` (non-portable) |
| Portable Linux binary + AppImage | `./scripts/build-linux-portable.sh` (`--no-appimage`, `--appimage-only`, `--rebuild-image`, `--no-smoke`) | Builds/verifies `dist/linux/deck-host` (GLIBC ceiling 2.31), packages `dist/linux/Deck Host-x86_64.AppImage` (+ `.sha256`), smoke-launches when a display is present |
| Windows target checks | `cargo check -p deck-host --target x86_64-pc-windows-gnu` and `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` | Both run in `scripts/check.sh` when `x86_64-w64-mingw32-gcc` is installed (mingw 16.2.0 is present here and both pass) |
| Full local verification | `./scripts/check.sh` | Runs all of the above checks; prints APK path/size/SHA-256; skips Windows checks with a clear message only if the cross-compiler is absent |

### Windows target check

This environment now has mingw (`x86_64-w64-mingw32-gcc` 16.2.0), so
`cargo check -p deck-host --target x86_64-pc-windows-gnu` and
`cargo check -p deck-desktop --target x86_64-pc-windows-gnu` compile the Windows host and
desktop GUI targets (including the `SendInput` backend, `ring`, and eframe/glow/winit) as part
of `scripts/check.sh`. The release cross-build in `scripts/build-desktop.sh` also links
`target/x86_64-pc-windows-gnu/release/deck-desktop.exe` with mingw and verifies with
`x86_64-w64-mingw32-objdump -p` that the PE subsystem is `Windows GUI` (release builds use
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` so no console appears).
The resulting PE imports only standard Windows system DLLs.
`scripts/check.sh` still guards the step with `command -v x86_64-w64-mingw32-gcc` and prints
the skip line below only when the compiler is absent:

```text
SKIPPED: Windows host target check (needs x86_64-w64-mingw32-gcc; not installed; no toolchains changed)
```

The script never installs toolchains or modifies SDKs. Passing the GNU target **type-check**
is not a native Windows build or runtime test: the MSVC release build/run, Windows Firewall,
`SendInput` behavior, real provider endpoints, Windows LHM, and Android hardware remain
unverified here. Linux native hwmon/nvidia-smi collection is covered by fake-sysfs and
fixture tests, not by live laptop sensor display in the automated suite. The `evdev`
dependency is target-Linux only, so it is cfg-excluded from that Windows check; Linux
`/dev/uinput` input mapping/encoder is covered by pure unit tests, while live virtual-device
injection needs manual smoke verification. On Windows with MSVC, build natively with
`cargo build -p deck-host --release`.

### Portable Linux build

`scripts/build-desktop.sh` builds Linux through `scripts/build-linux-portable.sh` whenever
Docker is available; if Docker is unavailable it prints a warning and falls back to
`cargo build --release -p deck-desktop` on the host (also forced by `--host-linux-build`).
That host fallback links this machine's newer glibc (the earlier CachyOS build needed
`GLIBC_2.43`) and is not portable to older distros; it produces no AppImage. The portable
script also accepts `--no-appimage` (binary only), `--appimage-only` (repackages an existing
binary), `--rebuild-image` (Docker build without cache), and `--no-smoke`.

- `packaging/linux/Dockerfile.build`: `debian:bullseye-slim` (glibc 2.31; apt points at
  `archive.debian.org` because bullseye has moved to the Debian archive) with
  `build-essential`, `cmake`, `pkg-config`, `ca-certificates`, `curl`, and X11/Wayland/GL
  dev packages (`libx11-dev`, `libxcb1-dev`, `libxkbcommon-dev`, `libwayland-dev`,
  `libgl1-mesa-dev`, `libegl1-mesa-dev`), plus the pinned Rust 1.100.1 toolchain installed
  with rustup `--profile minimal` (no host toolchain changes). It runs
  `cargo build --release --locked -p deck-desktop` against the repo bind-mounted at `/work`,
  runs `strip --strip-unneeded`, and atomically replaces `/out/linux/deck-host` with a file
  `chown`ed to the host uid/gid. Image: `deck-linux-portable-builder`. Docker named volumes
  `deck-portable-target` (`/target`) and `deck-portable-registry` (`/usr/local/cargo/registry`)
  keep Cargo caches across rebuilds; the container does not write into the repo's `target/`.
- GLIBC check: `objdump -T dist/linux/deck-host` symbol versions must max out at
  `GLIBC_2.31` or lower; the script fails if anything newer appears.
- AppImage: `appimagetool-x86_64.AppImage` and the type-2 `runtime-x86_64` are downloaded
  once to `${XDG_CACHE_HOME:-$HOME/.cache}/deck-build/`; the tool is unpacked with
  `--appimage-extract` and its extracted `AppRun` is invoked with `ARCH=x86_64` and
  `--runtime-file`, so neither a system `appimagetool` nor FUSE is needed to build and
  rebuilds reuse the cached runtime. The AppDir lives at `target/appimage/DeckHost.AppDir` (ignored):
  `AppRun` resolves its own directory with `readlink -f` and execs `usr/bin/deck-host`;
  `deck-host.desktop` has `Exec=deck-host`, `Icon=deck-host`, `Terminal=false`,
  `Categories=Network;`; the icon is at the root, `.DirIcon`, and
  `usr/share/icons/hicolor/scalable/apps/deck-host.svg`. Output:
  `dist/linux/Deck Host-x86_64.AppImage` plus `.sha256`. Validation extracts the AppImage
  with `--appimage-extract`, checks the payload/files match, and runs the extracted
  `AppRun --help` from a directory whose path contains spaces.
- Launch smoke (when `DISPLAY` or `WAYLAND_DISPLAY` is set and not `--no-smoke`): runs both
  `dist/linux/deck-host` and the AppImage (`APPIMAGE_EXTRACT_AND_RUN=1`) with `--dev
  --data-dir <temporary dir> --bind 127.0.0.1:<free port>`, waits for the port to accept
  connections, confirms the process stays alive, then stops it. It never touches
  `~/.local/share/deck` or port 47653.

Compatibility: x86_64 only; intended for Ubuntu 20.04+, Debian 11+, Mint 21+,
RHEL/Rocky/Alma 9+, Fedora, Arch/Manjaro, and openSUSE Leap 15.5+ with X11 or Wayland and
OpenGL/EGL. Not covered: glibc older than 2.31, non-x86_64, headless/no-OpenGL systems, and
musl-only distros. The AppImage does not bundle X11/Wayland/GL system libraries and needs
FUSE unless run with `APPIMAGE_EXTRACT_AND_RUN=1`. The artifacts were smoke-tested only on
this KDE Wayland desktop, not on every listed distribution.

`scripts/check.sh`:

- uses `set -euo pipefail` and resolves the repo root from the script location;
- adds `$HOME/.cargo/bin` to `PATH`;
- runs fmt, clippy, and workspace tests (including `deck-desktop` unit tests);
- runs `cargo check -p deck-host --target x86_64-pc-windows-gnu` and
  `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` when
  `x86_64-w64-mingw32-gcc` exists (both pass here with mingw 16.2.0), otherwise prints the
  skip line and continues;
- defaults `ANDROID_HOME` to `$HOME/Android/Sdk` when unset and that directory exists;
- runs `./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon` in `android/`;
- verifies the debug APK exists and prints its path, byte size, and `sha256sum`;
- exits nonzero on any failure. It performs no git/GitHub/network operations beyond normal
  Cargo/Gradle dependency resolution.

## Test strategy

**Rust host:**

- Unit tests live in `src/` (config parsing/defaults, input key/text validation, etc.).
- Integration tests in `crates/host/tests/`:
  - `pairing_core.rs`: identity creation/reload/fingerprint, QR URI roundtrip, device store
    permissions/persistence, pairing/auth transcripts (exact literal bytes), token rotation/
    expiry/consume, signature and input validation negatives.
  - `pairing_flow.rs`: real TLS WebSocket server/client on loopback with a pinned server
    verifier: full pair + reconnect auth, wrong/reused/expired token rejection, denied
    approval, `PairPending` before approval, concurrent same-token pairing (only one wins),
    generic auth failures, wrong-version/non-handshake/malformed first envelopes, 10 s
    handshake timeout. `server.rs` also has a focused unit test for the 5 s WebSocket
    upgrade timeout using `tokio::io::duplex` and an injected short timeout.
  - `router_flow.rs`: Watch/Unwatch ordering and replacement, latest-value ordering, refresh
    behavior/cooldown/error mapping, scope enforcement, invalid requests, ping + input flow
    (mock sink), malformed/oversized frames, macro runs, multi-device fan-out.
  - `usage_adapters.rs`: local HTTP fixture server (redirect capture, request assertion) for
    Claude/OpenCode parsing, error classification/redaction, redirect refusal, and scripted
    `agy` fixtures for Antigravity parsing/error handling.
  - `usage_service.rs`: scheduler collection/cache/STALE behavior, cooldown, non-overlap,
    backoff and Retry-After, monotonic fresh snapshots.
  - `system_service.rs`: mock service watch channel, retained snapshot on errors, saved LHM
    fixture parsing, malformed LHM tolerance, native base metrics, LHM attach/unreachable,
    and Linux native hwmon sensor attach from a fake sysfs root (unit tests in
    `system/linux.rs` cover the full fake-laptop hwmon tree, plausibility/label/group rules,
    64-sensor cap, `nvidia-smi` CSV parsing plus command success/failure/timeout).
  - `macros_service.rs`: registry validation/defaults/error messages (no env leak), metadata
    redaction, success/failure/spawn-error runs, confirm/busy/concurrency caps, timeout
    process-tree kill, output tail bounds/UTF-8, recent-run truncation, ordered watch
    transitions.
  - `input_controller.rs`: dispatch of all input kinds/in order, boundary validation,
    non-echoing errors, unsupported sink, and platform-sink behavior on platforms with no
    native backend (Linux tests avoid opening `/dev/uinput`). Unit tests in `input/linux.rs`
    cover pure Linux uinput mappings: logical keys, modifiers, buttons, scroll direction,
    chord ordering, and US-layout ASCII text encoding/rejection; they never create virtual
    devices or emit events.
  - `config_examples.rs`: parses `examples/config.example.toml` through `HostConfig` and loads
    `examples/macros.example.toml` through `MacroRegistry`, asserting example values and
    defaults.

**Desktop crate (`crates/desktop`, 25 unit tests, no window):** `helpers.rs` covers scope
label mapping, access lists, approval display sanitization/truncation and fallbacks, mode
labels, refresh interval `max(ttl - 60, 30)`, QR matrix encoding for a long (~312-char) URI,
three intact finder patterns, run-length row reconstruction, integer-cell QR layout with a
4-module quiet zone fitting narrow widths, advertised-address selection with injected LAN
discovery (loopback skips discovery, explicit addresses kept, non-loopback includes
discovered plus dev loopback, fallback/dedupe/actual-port), paired-device loading/errors,
UTC paired-date formatting, and the default data dir name. `host.rs` covers `GuiApprover`
(forwarding sanitized data, Approve/Deny replies, dropped reply denies, closed channel
denies), the macro template creation/permissions/never-overwrite rule, and a full
`HostRuntime` test that occupies a port, expects a bind-failure `Fatal` event, frees the port,
respawns, receives `Ready` with the right addresses/URI/mode/files, connects via TCP, stops
the runtime, and rebinds the same port. `main.rs` covers argument parsing (`--data-dir`,
`--dev`, `--bind`, `--help`, errors). GUI painting code is compiled and clippy-checked, not
unit-tested.

**Android JVM tests** (`android/app/src/test`): `ProtocolSmokeTest`, `SigningTest`,
`PairingPayloadTest` (URI parsing/validation), `PinnedTlsTest` (pinned trust manager),
`BackoffTest`, `DeckConnectionTest` (candidate URL, ordered state events, early/pin/protocol
failures, stop behavior using a fake signer/client factory without real sockets),
`DeckConnectionWatchdogTest` (virtual-time 10 s handshake watchdog via a fake
`OkHttpClient`/`WebSocket`: pre-open and post-open timeouts, candidate rotation/backoff,
pair-response and auth-result timeouts, unbounded approval wait after `PairPending`,
Ready/stop cancellation, and pairing `ServerHello.host_id` QR binding; full TLS handshake
flows are tested host-side), `DeckControllerTest` (desired/subscribed stream sets, request
correlation, notices, unpair, pairing errors), `PageConfigOpsTest` (defaults, move, visibility
invariants, macro page add/remove, JSON roundtrip), `InputHelpersTest` (accumulators,
backspace/send, shortcuts), `UsageFormatTest`, `SystemFormatTest`, `MacrosFormatTest`.
Android tests are pure JVM where possible (no emulator). Compose UI is compiled and
type-checked by `assembleDebug` but not instrumented on-device here.

- **Linux native sensors: read-only local sysfs + optional local `nvidia-smi`.** On Linux
  the host reads `/sys/class/hwmon` (no root) and runs local `nvidia-smi` with a ~700 ms
  timeout if present. Missing files/binary/failure just omits those fields; macOS and
  sensor-less systems honestly show the no-sensor state; `--dev` values are simulated.

**Dev mode and fakes:** `--dev` wires `MockUsageAdapter` (deterministic, clearly labeled
simulated), `MockSystemSource` (simulated sensors), and `MockInputSink`, so the full host
works on Linux without Windows/UInput access or real credentials. Without `--dev` on Linux,
the host reads real `/sys/class/hwmon` sensors, runs best-effort local `nvidia-smi`, and
creates `/dev/uinput` virtual mouse/keyboard devices when `/dev/uinput` is writable
(otherwise it falls back to `UnsupportedInputSink`). System tests inject a fake hwmon root /
disable `nvidia-smi` so they never depend on host sensors; input tests are pure mappings
and never open uinput. Host integration tests use real TLS on loopback with generated
device keys and temp data directories.

**Unverified on hardware:** real device/emulator UI, camera/ML Kit scanning, Android
Keystore signing, DataStore, foreground service behavior, Windows MSVC build/run, firewall,
`SendInput`, real provider endpoints, Windows LHM, live Linux sensor display, and live Linux
`/dev/uinput` virtual-device input on real hardware (Linux mappings/encoder are covered by
pure unit tests only). See [smoke-test.md](smoke-test.md).

## Architecture summary and key decisions

- **Rust host, one binary** (`deck-host`) with library modules so integration tests can
  construct a `Server` with fakes. Rustls TLS 1.3 on one port; `tokio-tungstenite` binary
  WebSocket frames carrying protobuf `Envelope`s. Handshake and post-auth routing are split:
  `server.rs` handles TLS/WebSocket, `ServerHello`, pairing/auth, and per-connection writer;
  `router.rs` handles authenticated `Request`/`InputEvent`, scope checks, watched stream
  forwarders, and error mapping.
- **Desktop host (`crates/desktop`, `deck-desktop`):** a thin eframe/egui 0.38.1 window
  (glow renderer, x11 + wayland, clipboard, default fonts, no font/image assets) around the
  unchanged `deck-host` library. `DeckApp` (GUI thread) owns the screen state
  (`Starting`/`Running`/`Error`), pending approvals, cached QR matrix, and paired-device list.
  `HostRuntime` spawns one named OS thread per attempt; that thread builds a multi-thread Tokio
  runtime and mirrors the CLI live/dev initialization (`HostConfig::load_or_create`,
  comment-only `macros.toml` at mode 0600, `HostIdentity`, `DeviceStore`,
  `NativeSystemSource` or `MockSystemSource`, `config.usage.build_adapters()` or
  `UsageConfig::dev_adapters()`, `platform_sink()` or `MockInputSink`, `PairingManager`,
  `ServerDeps`, `Server::new`). It binds `TcpListener` before reporting ready, computes
  advertised addresses with the CLI's loopback-aware logic (`select_advertised_addresses`,
  injected for tests; `if-addrs` for discovery), rotates the initial token, sends
  `HostEvent::Ready(HostInfo { host_name, host_id, fingerprint, addresses, data_dir,
  mode_label, ttl_secs, refresh_secs, initial_uri, bind_is_loopback, port, dev })`, spawns a
  `tokio::time::interval` QR refresh task that rotates the token and sends
  `HostEvent::PairingCode { uri }`, then runs `server.serve(listener)` inside a
  `tokio::select!` with a oneshot shutdown. Bind/init errors and unexpected `serve` errors
  become `HostEvent::Fatal(String)` (shown in the error card with Retry/Quit); Retry stops and
  joins the old runtime, frees the port, and spawns a fresh attempt. `GuiApprover` implements
  `PairingApprover`: it sanitizes the device name (≤64 chars) and address (≤96 chars), sends
  `UiApproval { device_name, address, scopes, reply: SyncSender<bool> }` to the GUI, and
  blocks on `recv()` inside the server's `spawn_blocking` task; only a click on Approve/Deny
  replies, and dropped/closed channels deny. Channels are `std::sync::mpsc`; the GUI polls on
  every frame and calls `ctx.request_repaint_after(150 ms)`, so no busy loop is needed.
  Rendering is Deck-styled: `#0A0F14` background, `#121A22` cards, `#1B2630` raised controls,
  `#5EEAD4` teal accent, semantic green/amber/red, 18px card radii, scoped button visuals so
  egui hover/press feedback remains. The QR is drawn with row-run `Painter::rect_filled` calls
  from `qrcode` modules: white rounded tile, ≥4-module quiet zone, pure black modules on
  integer-pixel cell sizes (`plan_qr_layout`, target ≤340 px). The window is 560x840 (min
  460x660, resizable) inside a vertical scroll area; fingerprint/host id are available as a
  hover tooltip on the "DECK HOST" label. Diagnostics go to `deck-desktop.log` in the data
  dir; stdout/stderr stay quiet. `--data-dir`, `--bind`, and `--dev` are optional;
  `--dev` follows CLI semantics (mock usage/sensors/input and the `127.0.0.1:47653` dev
  default bind when config keeps the stock bind).
- **Latest-value streams via `tokio::sync::watch`:** usage/system/macros services publish
  snapshots; per-connection forwarders send the current value then changes; no stale overwrite;
  watch/unwatch lifecycle per connection. The Android controller tracks desired streams for
  the active page and resubscribes on reconnect.
- **Pairing/auth:** host identity persisted as self-signed ECDSA P-256 (`rcgen`, 10 y valid).
  Phones use Android Keystore EC P-256 (`SHA256withECDSA`). Pairing is a physical-presence QR
  single-use token + key-possession signature + terminal `y/yes` approval; server auth is a
  pinned certificate fingerprint (SHA-256 of DER). No client certs; each session signs fresh
  server/client nonces. Pairing gate serializes token use/approval.
- **Scopes enforced host-side** per device on every RPC and input event; protocol errors are
  generic.
- **Usage:** per-provider async scheduler tasks with cache, exponential backoff capped at
  300 s, manual refresh cooldown 5 s, and cache reload as `STALE`. Adapters isolate the
  undocumented Claude OAuth usage endpoint, OpenCode Go bearer endpoint, and `agy usage
  --json` CLI parsing. The OpenCode adapter prefers its configured env key and otherwise
  reads the active `opencode-go` credential read-only from OpenCode's local SQLite store
  (`~/.local/share/opencode/opencode.db`, override `usage.opencode.credentials_db`) using
  bundled SQLite via `rusqlite`; it never modifies the database. HTTP clients have 15 s
  timeout and redirects disabled.
- **System:** `sysinfo` native source + optional LibreHardwareMonitor recursive JSON parser
  (`{Text, Value, Children}`) on all platforms + native Linux `/sys/class/hwmon` temps/fans
  (and plausible power/voltage/clock) + best-effort first-NVIDIA-GPU temp/utilization/memory
  from local `nvidia-smi` (700 ms timeout, missing/failure silently omitted). 1 Hz default;
  sensor failures never fail the base snapshot. `--dev` uses simulated values.
- **Macros:** host-owned TOML registry validated strictly; phone receives metadata only.
  `MacroService` runs direct argv processes without a shell, limits concurrency (4), rejects
  same-macro overlap, enforces confirm, truncates combined stdout/stderr to last 8 KiB, kills
  process trees on timeout (Unix process group SIGKILL; Windows `taskkill /T /F`), and keeps
  20 recent runs ordered newest-first.
- **Input:** validated `InputEvent` messages; `InputSink` abstraction with `MockInputSink`
  (dev/tests), `UnsupportedInputSink` (fallback/other platforms), `WindowsInputSink`
  (`SendInput` for pointer buttons/move/scroll, key chords, and UTF-16 text), and Linux
  `LinuxUinputSink` (`/dev/uinput` virtual relative mouse + keyboard: pointer
  buttons/move/scroll, key chords, and US-layout printable ASCII/newline/tab text via a
  background worker; SYN_REPORT-terminated batches; non-ASCII text rejected). Fire-and-forget,
  unlogged (typed text and keys are never logged). The `evdev` crate is a target-Linux
  dependency only.
- **Android:** native Compose app. `DeckApplication` owns `DeckController`, page store, and
  notification channel. `DeckConnection` (OkHttp WebSocket, pinned TLS, reconnect with full
  jitter backoff 500 ms..10 s, address rotation) emits state/events; `DeckController` is a
  lock-guarded pure-JVM state machine with desired/subscribed streams and request correlation.
  `DeckForegroundService` keeps the process foreground while paired (`connectedDevice`).
  `PagesSheet` edits a per-phone DataStore JSON page list via pure `PageConfigOps`; at least
  one page stays visible, macro pages can be added/removed, active page falls back to the
  first visible. Pairing screen supports CameraX + ML Kit barcode scanning and a paste-link
  fallback; invalid QR/links are rejected.

## Subagent-driven review loop

Work followed the plan at `docs/superpowers/plans/2026-12-19-deck-prototype.md` using an
implementer/controller/reviewer loop:

1. A controller session owned architecture, task briefs, the ledger, and final verification.
2. Fresh implementation subagents implemented one task at a time, touching only that task's
   files, with tests and local commits.
3. Fresh reviewers inspected each task's diff for spec compliance and quality; findings were
   fixed in scoped follow-ups before the next task started (for example watch/stream ordering,
   pairing replay/redaction, macro process-tree tests, touchpad accumulator isolation, and
   persisted-page loading before the Pages sheet opens).
4. Task 15 added docs/examples/check script. Task 16 then ran only after the full check
   passed: a final presentation-only Apple-design polish of the Android UI and Rust PC
   terminal UI, reviewed with fresh subagents and recorded in
   [ui-review.md](ui-review.md). It did not change protocol, APIs, dependencies, or toolchain
   versions (besides the controller-approved loopback advertised-address truthfulness fix).

## Known follow-ups

- **On-device and real-terminal visual QA:** the Task 16 polish is compile/review-verified
  only. Use [smoke-test.md](smoke-test.md) section 16 to verify real Android rendering,
  large fonts, camera overlay contrast, motion feel, and terminal wrapping/QR rendering on
  hardware.
- **Real hardware smoke test:** run the checklist in [smoke-test.md](smoke-test.md) on a
  Windows PC (native MSVC release build/run, firewall, real providers, LHM, `SendInput`,
  macros), a Linux live-sensor run (hwmon temps/fans plus optional `nvidia-smi`), and an
  Android phone/emulator (camera/ML Kit, Keystore, foreground service, DataStore,
  touchpad/keyboard). The GNU target type-check passes here but does not replace this.
- **Drag-lock release limitation:** touchpad drag lock only delivers left-button-up when
  leaving/switching away from the page while still connected; on disconnect or app kill the
  release cannot be sent and the host has no release-on-disconnect state. Workaround: after
  reconnecting tap Left once to send left down+up and clear a stuck held button. Host-side
  release handling (or another safe fix) is a follow-up outside docs tasks.
- **Host device-revoke UI/CLI and per-device scope editing** (currently manual edit of
  `devices.json` with host stopped; see security.md). Phone Forget currently leaves the host
  record and Keystore key alias in place. The desktop window's Paired devices card is
  read-only by design.
- **Desktop app hardware verification:** the Windows `DeckHost.exe` release cross-build is
  verified as a GUI-subsystem PE only; run the smoke checklist (`docs/smoke-test.md` section
  17) on a real Windows PC (window opens without a console, live providers, firewall, GUI
  Approve/Deny, close frees the port, error/Retry). Real-phone pairing through the desktop
  window's Approve/Deny buttons and the Copy link button were not exercised end-to-end in
  this environment. The exe embeds its icon, version info and manifest (`crates/desktop/build.rs`,
  `packaging/windows/`); the installer is built in a Debian 12 container (`makensis`). Future polish:
  an in-app device-removal action, and a settings UI for `config.toml`.
- **Host key protection / packaging:** DPAPI or CNG for the host private key on Windows,
  explicit ACL hardening, and Authenticode code signing.
- **Remote access via VPN** (WireGuard/Tailscale) as an explicit later option; no relay/cloud
  or port-forwarding is built in, and none should be added implicitly.
- **Background/foreground service hardening** on newer Android versions if OEM restrictions
  affect long-lived connections.
- **Provider adapter maintenance** if undocumented endpoints (`api.anthropic.com/api/oauth/usage`,
  `opencode.ai/inference/go/v1/usage`, `agy usage --json`) change; adapters must continue to
  fail visibly and never fabricate data or leak secrets.
- **Optional improvements deferred:** macro service defaults (4 concurrent, 20 recent runs,
  8 KiB output tail) live in `MacroSettings::default()` in
  `crates/host/src/macros/service.rs` (`main.rs` only instantiates the defaults); per-macro
  field defaults (30 s timeout, `#5EEAD4` color, false confirm, empty args/env) live in
  `crates/host/src/macros/registry.rs`. Windows LHM/GPU coverage and live GPU telemetry
  depend on sysinfo/LHM/hwmon/`nvidia-smi` capabilities; Linux NVIDIA query covers only the
  first GPU.
