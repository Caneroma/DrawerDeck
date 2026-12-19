# Deck prototype specification

**Date:** 2026-12-19
**Status:** Approved for prototype execution. Local-only repository; no remote.
**Working name:** Deck. Rename freely later.

## 1. Intent

Deck turns an Android phone into a command center for a Windows PC over the local network.
It replaces two recurring chores:

1. Opening Claude, OpenCode, and Antigravity usage screens again and again. The phone should always show the latest normalized limits and reset times, with freshness visible.
2. Reaching for an expensive Stream Deck. An old phone can stay docked as a macro deck, while the daily phone connects when needed. The same app also covers live PC health, a touchpad, and a phone-keyboard bridge.

Success for the prototype:

- Pair an Android phone with a host over TLS using a QR code and an explicit approval on the PC.
- Reconnect with a device key stored in Android Keystore; enforce per-device scopes on every request.
- Show live Claude, OpenCode, and Antigravity usage on the phone, refreshed automatically by the host.
- Run host-defined macros from the phone, with confirmation, busy protection, timeout, and result output.
- Show live CPU, memory, GPU, network, storage, temperature, and fan readings when available.
- Provide usable touchpad and phone-keyboard/special-key input pages.
- Let each phone show, hide, reorder, and add macro pages; keep those layout choices on that phone.
- Keep the host runnable on Linux in `--dev` mode for development and testable on Windows with real adapters and `SendInput`.

## 2. Non-goals and anti-goals

- No cloud service, relay, account system, or port forwarding. LAN only. Remote access later should ride a VPN such as WireGuard or Tailscale.
- No iOS app. Android only.
- No arbitrary script authoring from the phone. The host owns macro definitions; the phone can read metadata and run approved macros. Submitting scripts from the phone would turn a compromised phone into unrestricted code execution by design.
- No credential collection from the phone. Provider tokens and API keys stay on the PC.
- No admin helper service in the prototype. Temperature and fan data come from the optional, user-run LibreHardwareMonitor web server. Input injection does not work on Windows secure desktop, UAC prompts, or elevated windows (UIPI); this is documented, not bypassed.
- No anti-cheat or game input guarantees.
- No background connection the user did not ask for. Persistent connection uses an Android foreground service with a visible notification.
- No generated UI slop: no glassmorphism, gradient mesh, decorative pills, or fake telemetry. Dark instrument-panel styling, tabular numbers, clear states, large touch targets.

## 3. Decisions

These are the controller's calls for the prototype. They are cheap to revisit before later releases.

| Area | Decision | Why |
|---|---|---|
| Host | Rust 2024, single `deck-host` binary with library modules | Cross-platform dev on Linux, Windows `SendInput`/`cfg(windows)` modules, low memory, one language for TLS, protocol, and services. |
| Phone | Native Kotlin, Jetpack Compose, single `app` module | Lowest-friction path to Keystore, CameraX, foreground service, 60 Hz pointer events, and small APK. Reuses the user's Android toolchain. |
| Shared contract | Protobuf `protocol/deck/v1/deck.proto`; Rust `prost`; Android `protobuf-javalite` | One versioned schema, compact binary frames, generated types on both ends. |
| Transport | WebSocket over TLS 1.3, binary frames; one port, default `0.0.0.0:47653` | Small overhead, multiplexes RPC + server-pushed streams, works with a pinned self-signed host certificate. |
| Host identity | Self-signed ECDSA P-256 certificate persisted under the data directory; SHA-256 fingerprint pinned by the phone | No public CA or DNS needed on a LAN. Certificate change requires re-pairing. |
| Phone identity | Non-exportable ECDSA P-256 key in Android Keystore; X.509 SPKI public key registered at pairing | Mutual authentication without mTLS client-cert plumbing. Each connection signs fresh server and client nonces. |
| Pairing | QR contains host addresses, fingerprint, and a single-use 256-bit token; phone proves key possession; PC shows an approval prompt | Scanning the PC screen proves physical presence; host approval is the final gate. |
| Permission model | Scopes checked per request, per device: `USAGE_READ`, `SYSTEM_READ`, `MACROS_READ`, `MACROS_RUN`, `INPUT_CONTROL` | A lost or limited device cannot exceed what it was granted. |
| Streams | Watch/unwatch per stream; server forwards only while watched; phone watches only the visible page's streams | Minimal traffic and battery use. Three concrete streams only. |
| Layout | Page configuration stored on each phone; host owns macro definitions and metadata | Old phone can stay a macro deck while daily phone stays compact; no host-side layout sync complexity. |
| Credentials | Host reads Claude Code's existing login file, OpenCode's env API key, and shells out to `agy usage --json`; phone sees normalized usage only | Credentials never cross the wire. Users can rotate them with each tool's own login/key flow. |
| Usage polling | Host per-provider scheduler with cache, backoff, and host-side manual refresh cooldown | Phone gets fresh data without waking providers or hammering flaky private endpoints. |
| Macro confirmation | Explicit `confirm_acknowledged` flag enforced on the host for macros marked `confirm = true` | Confirmation cannot be skipped by a custom client. |
| Remote access | Out of scope; all hosts bind to LAN and rely on Windows Firewall private-network rule | Avoids exposing powerful control to the internet. |

## 4. Repository and build baseline

Repository: `/home/cane/Projects/deck`, branch `main`, no git remote.

```text
deck/
  protocol/deck/v1/deck.proto      Shared protobuf contract
  crates/protocol/                 deck-protocol (prost generated types)
  crates/host/                     deck-host binary + library + integration tests
  android/                         Gradle 9.3.1 project
    app/src/main/java/com/rijhan/deck/
    app/src/test/java/com/rijhan/deck/
  docs/                            Spec, plan, protocol, setup, security, development
  examples/                        Example host config and macros
  scripts/check.sh                 Full local verification
```

Toolchain baseline (frozen; do not change without asking the user): Rust stable 1.100.1, edition 2024; JDK 17.0.20.1 (Temurin at `/home/cane/.jdks/temurin-17`); Android SDK at `/home/cane/Android/Sdk` with platform 36 and build-tools 36.0.0; Gradle 9.3.1, matching the user's live projects and the cached wrapper distribution. Do not install, upgrade, downgrade, or modify the Android SDK, JDK, or global Gradle distribution/caches. Project-local Android versions: AGP 8.12.0 and Kotlin 2.1.20 (matching the live Expo/React Native projects), Compose compiler/serialization plugins 2.1.20, Compose BOM 2025.06.01, protobuf plugin 0.10.1, `protobuf-javalite` 4.37.1, OkHttp 5.1.0, DataStore Preferences 1.1.7, lifecycle-runtime-compose 2.9.1, activity-compose 1.10.1, CameraX 1.4.2, ML Kit barcode-scanning 17.3.0, kotlinx-serialization-json 1.8.1, coroutines 1.10.2. If a pinned version cannot resolve or work together, stop and ask the user before changing it.

Android: `applicationId` and namespace `com.rijhan.deck`, `minSdk 26`, `compileSdk 36`, `targetSdk 36`, Java 17. Generated protobuf Java package is `com.rijhan.deck.proto` with multiple files.

## 5. Wire contract

The proto file is the source of truth. This section records semantics the schema cannot express.

### 5.1 Envelope and handshake

Every WebSocket binary frame is one serialized `Envelope` with `protocol_version = 1`. TLS 1.3 is terminated before WebSocket upgrade. The URL path is `/`; clients connect to `https://<addr>/` upgraded as a WebSocket.

1. On connect the host sends `ServerHello { protocol_version, host_id, host_name, server_nonce (32 random bytes), server_time_ms }`.
2. The client has 10 seconds to send either `PairRequest` or `ClientAuth` as its next envelope.
3. Pairing:
   - `PairRequest { token, device_name, device_public_key, signature, requested_scopes }`.
   - Host verifies token, expiry, public key, signature, and scopes. On failure it sends `PairDecision { accepted: false, reason }` and closes.
   - On valid request the host sends `PairPending`, asks the PC user to approve, then either denies (`PairDecision` accepted false, reason `Denied on host`) or stores the device, consumes that token, and sends `PairDecision { accepted: true, device_id, granted_scopes }`. It then closes. The phone reconnects using `ClientAuth`.
   - `device_id` is a UUID v4 string assigned by the host.
4. Authenticated connection:
   - `ClientAuth { device_id, client_nonce (32 random bytes), signature }`.
   - Host loads the device public key, verifies the signature, and replies `AuthResult { ok, granted_scopes, reason, server_time_ms }`. On failure `ok = false` with a non-enumerating reason and close.
5. Handshake-only connections reject any other first envelope.

### 5.2 Signatures

Device keys are ECDSA P-256. Signatures use SHA-256 over the exact UTF-8 message bytes and are ASN.1 DER encoded (Android `SHA256withECDSA`; Rust `p256::ecdsa` default SHA-256 signing/verifying). Nonces are lower-case hex. Device public keys are X.509 SubjectPublicKeyInfo DER, encoded base64url without padding where embedded in text. Tokens are 32 random bytes as 64 lower-case hex characters.

Pairing transcript:

```text
deck-pair-v1\n<token>\n<server_nonce_hex>\n<public_key_spki_base64url_nopad>
```

Authentication transcript:

```text
deck-auth-v1\n<device_id>\n<server_nonce_hex>\n<client_nonce_hex>
```

These strings contain literal `\n` newline characters (0x0A) between fields.

### 5.3 Pairing URI

```text
deck://pair?v=1&host=<id>&name=<urlencoded host name>&addr=<urlencoded ip:port>&addr=...&fp=<sha256 hex>&token=<token hex>
```

- `addr` repeats. Order is preferred connection order. `fp` is lower-case SHA-256 of the host certificate DER.
- Query values are percent-encoded UTF-8. Rust encodes; Android parses and validates. Unknown schemes/versions/missing/duplicate single-value fields are rejected.
- The host prints this URI as a terminal QR plus the raw URI. The QR token rotates on a timer; token TTL and reprint interval are configurable (`pairing_ttl_secs` default 300, reprint roughly every 4 minutes).

### 5.4 Post-auth messages

- `Request { id, oneof body }` and `Response { id, ok, error, oneof result }` correlate by `id`. IDs are chosen by the client.
- `Watch { stream }` succeeds with `Ack`, registers the connection for that stream, and immediately sends the current state as an `Event`. Watching an already watched stream replaces the existing forwarder rather than duplicating it. `Unwatch { stream }` stops that stream with `Ack`.
- `Event` carries exactly one of `UsageSnapshot`, `SystemSnapshot`, or `MacroList`. Services use ordered latest-value channels; once watched, a client receives the current value followed by each new value. A stale value must never replace a newer one.
- `RefreshUsage { provider_id }` with an empty id refreshes all providers. Unknown id is `NOT_FOUND`. Host cooldown rejects with `RATE_LIMITED` when called too soon. The response is `Ack` after the refresh attempt; updated provider state (including failure/stale state) arrives on the watched usage stream. If no usage stream is watched, the snapshot still updates.
- `RunMacro { macro_id, confirm_acknowledged }` returns `MacroRunAck { run_id }` once accepted. State transitions arrive through the watched `MacroList` stream (RUNNING, then SUCCEEDED/FAILED/TIMED_OUT). Errors: `NOT_FOUND`, `CONFIRM_REQUIRED`, `BUSY`.
- `Ping { client_time_ms }` returns `Pong { client_time_ms, server_time_ms }`.
- `InputEvent` is fire-and-forget, has no response, and is only honored after authentication and an `INPUT_CONTROL` scope check. An invalid input event is dropped or returns an error only when it arrived as a request context; input messages never generate chatty responses. Input is not logged.

Stream/scope mapping: `USAGE` -> `USAGE_READ`; `SYSTEM` -> `SYSTEM_READ`; `MACROS` -> `MACROS_READ`; `RefreshUsage` -> `USAGE_READ`; `RunMacro` -> `MACROS_RUN`; `InputEvent` -> `INPUT_CONTROL`; `Watch/Unwatch/Ping` require the scope of their operand or any authenticated scope for Ping.

Error codes are stable uppercase strings: `PERMISSION_DENIED`, `INVALID_ARGUMENT`, `NOT_FOUND`, `CONFIRM_REQUIRED`, `BUSY`, `RATE_LIMITED`, `INTERNAL`.

### 5.5 Usage normalization

`ProviderUsage.state` is one of `OK`, `STALE`, `AUTH_REQUIRED`, `UNAVAILABLE`, `ERROR`. `UsageWindow.used_percent` is always normalized used percentage 0..100; clients derive remaining text if they want it. `resets_at_ms = 0` means unknown. `WindowStatus` is `OK`, `LIMIT_REACHED`, or `UNKNOWN`. Each provider stays in the snapshot even when unhealthy and carries a short, user-actionable `message`; cached windows remain visible with `STALE` rather than disappearing.

Provider parsers:

- **Claude** (`claude`): read bearer token from Claude Code credentials (`claudeAiOauth.accessToken`), path override or `$CLAUDE_CONFIG_DIR/.credentials.json` or `~/.claude/.credentials.json`. `GET /api/oauth/usage` with `Authorization: Bearer`, `anthropic-beta: oauth-2025-04-20`, no redirects, 15 s timeout. Parse `five_hour` (label `5-hour`, FIVE_HOUR), `seven_day` (label `Weekly`, WEEKLY), and any additional object-valued `seven_day_*` key with numeric `utilization` as a weekly window labeled from its suffix. `resets_at` is RFC 3339. Use `utilization` directly as percent, clamped 0..100. Missing file -> `AUTH_REQUIRED`; 401/403 -> `AUTH_REQUIRED` with "Open Claude Code to refresh"; 429 -> rate-limited/transient using `Retry-After` when present. This endpoint is undocumented by Anthropic and can change; isolate it in one adapter. This is a verified community contract as of December 2026, not an official guarantee.
- **OpenCode Go** (`opencode`): `GET https://opencode.ai/inference/go/v1/usage` with `Authorization: Bearer <OPENCODE_API_KEY>` (configurable env name), no redirects, 15 s timeout. Parse `usage.{rolling,weekly,monthly}` with labels `5-hour`, `Weekly`, `Monthly`; `percent` is used percent; status `rate-limited` maps to `LIMIT_REACHED`. Missing/empty env key -> `AUTH_REQUIRED` with instruction to set `OPENCODE_API_KEY` on the host. 401/403 -> `AUTH_REQUIRED`; 429 -> rate-limited.
- **Antigravity** (`antigravity`): execute `<agy> usage --json` (configurable binary, default `agy`), 15 s timeout, bounded output. Require top-level `status == "SUCCESS"`, `command.name == "usage"`, and `command.data.groups[]` buckets. For each bucket with numeric `remaining_fraction` and not `disabled`, `used = (1 - remaining_fraction) * 100`; window `"5h"` -> FIVE_HOUR label `5-hour`, `"weekly"` -> WEEKLY label `Weekly`, else OTHER with raw window label; `reset_time` RFC 3339. Bucket id is window id; group name is label. Remaining fraction 0 -> `LIMIT_REACHED`. Missing binary -> `UNAVAILABLE`; non-zero exit/timeout/bad JSON -> transient error. The official form is `agy usage --json` on CLI 1.5.22+; the structured payload shape is verified against community fixtures and must stay tolerant of optional fields.
- **Dev mocks** (`--dev`): deterministic sample readings for all three providers, clearly labeled as simulated in their display names or messages. Real mode never mixes mock data into real providers.

Scheduler defaults: Claude 60 s, OpenCode 30 s, Antigravity 60 s. On failure keep previous windows as `STALE`; no previous data yields `AUTH_REQUIRED`, `UNAVAILABLE`, or `ERROR`. Backoff starts at `max(poll_interval, Retry-After)` or twice the interval and caps at 300 s. Manual refresh cooldown defaults to 5 s per provider. Cache normalized snapshots (no secrets) as protobuf under the data directory and reload them as `STALE` at startup. When `--dev` is active, simulated providers are used; real mode uses configured real adapters.

### 5.6 System telemetry

`SystemSnapshot` is sampled at 1 Hz by default. Fields: timestamp, hostname, OS, uptime, CPU percent, used/total memory bytes, optional GPU usage/memory, aggregate network bytes/sec, sensors, disks.

- Base metrics come from `sysinfo` (native provider). Network rates use deltas over monotonic elapsed time.
- Optional hardware sensors come from a user-run LibreHardwareMonitor web server (`http://127.0.0.1:8085/data.json` by default when `lhm_url` is set). Parse the recursive `{Text, Value, Children}` tree, keep numeric temperature (`°C`), fan (`RPM`), power (`W`), load (`%`), voltage (`V`), and clock (`MHz`) readings, and skip `N/A` and `disabled` entries. LHM failures never fail the base snapshot; sensors are simply absent. Tests use a saved fixture.
- `--dev` uses a deterministic mock source. The phone shows unavailable sensor state honestly ("No temperature or fan sensors reported.").

### 5.7 Macros

`macros.toml` is host-owned:

```toml
[[macros]]
id = "open_terminal"
label = "Open Terminal"
description = "Open Windows Terminal"
group = "Daily"
icon = ">_"
color = "#5EEAD4"
confirm = false
command = "wt.exe"
args = []
cwd = "C:\\Users\\me"
timeout_secs = 30
```

- IDs match `[a-z0-9_-]{1,64}` and are unique. Labels are 1..48 characters. Colors match `#RRGGBB`. `timeout_secs` is 1..3600, default 30. `command` is required. Commands run directly with arg arrays, never through an implicit shell; scripts are invoked through their interpreter explicitly (for example `powershell -File ...`). Optional `env` map is allowed. Reject invalid files with a clear error.
- `Macro` metadata sent to phones excludes command, args, cwd, and env.
- `MacroService` runs at most 4 macros concurrently (configurable), rejects a second run of the same macro with `BUSY`, and returns `CONFIRM_REQUIRED` when `confirm = true` and `confirm_acknowledged` is false.
- Captured stdout and stderr are combined, truncated to the last 8 KiB, and included in the run result. A macro marked `confirm` in the UI is only a UX convenience; the host enforces the flag.
- Timeout kills the process tree (Unix process group; Windows `taskkill /T /F`), emits `TIMED_OUT`, and never leaves an unbounded wait. Spawn errors emit `FAILED`. Exit code 0 -> `SUCCEEDED`; non-zero -> `FAILED`.
- `MacroList` carries metadata plus recent runs (newest first, up to 20, active runs included). Every run state change replaces the latest `MacroList` on the macros stream. Each connection that watches sees ordered updates only.

### 5.8 Input events

- `PointerMove { dx, dy }`: relative pointer pixels.
- `PointerButton { button, pressed }`: LEFT, RIGHT, MIDDLE.
- `PointerScroll { dx, dy }`: wheel notches; positive `dy` scrolls down, positive `dx` scrolls right. Windows sends `-120 * dy` for vertical wheel and `+120 * dx` for horizontal wheel.
- `KeyChord { modifiers, key }`: modifiers CTRL/ALT/SHIFT/META; key is a lowercase logical key name: single letter `a`..`z`, digit `0`..`9`, or one of `enter`, `escape`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`, `page_up`, `page_down`, `up`, `down`, `left`, `right`, `space`, `f1`..`f12`. Unknown names fail validation.
- `TextInput { text }`: UTF-8, 1..=4096 bytes; Windows types it as Unicode via `SendInput` UTF-16 units. Empty or oversized text is rejected.
- `InputController::handle(InputEvent)` validates and calls an `InputSink`. `MockInputSink` records calls for dev/tests. `WindowsInputSink` uses `SendInput` for all five messages and is `cfg(windows)`. Non-Windows production builds use an unsupported sink. Windows code must pass `cargo check --target x86_64-pc-windows-gnu`.

## 6. Host architecture

`crates/host/src/`:

- `identity.rs`: `HostIdentity::load_or_create`, certificate PEM/fingerprint, rustls server config. Persist with owner-only permissions where supported.
- `qr.rs`: pairing URI encoder and terminal QR renderer.
- `devices.rs`: `DeviceStore`, persisted device records (id, name, SPKI public key, granted scopes, paired timestamp).
- `pairing.rs`: `PairingManager` (token rotation/expiry, request verification, transcript builders, signature verification), `PairingApprover` trait and `ApprovalRequest`.
- `usage/`: `UsageAdapter` trait, Claude/OpenCode/Antigravity adapters, mock adapter, `UsageService` scheduler/cache/snapshot/watch channel. `UsageConfig` lives here and derives serde.
- `system/`: `SystemSource` trait, `NativeSystemSource` (sysinfo + optional LHM), `MockSystemSource`, LHM parser, `SystemService` with watch channel/latest. `SystemConfig` lives here.
- `macros/`: registry/validation and `MacroService` with watch channel of `MacroList`, process runner, output capture, tree kill.
- `input/`: message types, `InputSink`, `InputController`, `MockInputSink`, `UnsupportedInputSink`, key validation, `windows.rs`.
- `server.rs` + `router.rs`: TLS accept loop, per-connection handshake, pairing/auth, watch forwarders, request dispatch, scope checks, error mapping, input hot path.
- `config.rs`: top-level `HostConfig { host, usage, system }`, defaults, load/create.
- `main.rs`: clap CLI, data dir, config/macros template creation, dev wiring, terminal QR rotation, terminal approver, logs.

Terminal approver prints device name and requested scopes and accepts `y`/`yes` on stdin; anything else denies. The host prints a fresh QR at startup and periodically as the token approaches expiry. Audit logs record pairing decisions, auth failures, permission denials, macro starts/finishes, and macro timeouts, but never tokens, keys, typed text, or full macro output.

## 7. Android architecture

Package root `com.rijhan.deck`.

- `DeckApplication`: owns the singleton `DeckController`, page store, and notification channel; calls `controller.start()`.
- `core/net/`: `PairingPayload` parser; `Signing` transcript helpers; `DeviceSigner` interface with `AndroidDeviceSigner` (Android Keystore alias, non-exportable EC P-256, SHA256withECDSA); `PinnedTrustManager`/OkHttp factory; `ReconnectBackoff`; `DeckConnection` (OkHttp WebSocket lifecycle, handshake, reconnect with backoff, emits events/state). `ConnectionState`: Disconnected, Connecting, Pairing, AwaitingApproval, Authenticating, Ready, Reconnecting, Failed. `PairedHost` holds host id/name/fingerprint/addresses/device id/name/granted scope numbers.
- `core/control/`: `DeckController` owns app state. It implements `DeckTransport` usage, saves paired host, starts pairing/connecting, tracks desired streams, resubscribes on Ready, sends requests/input, and publishes `SharedFlow` notices for snackbars.
- `core/storage/`: `PairedHostStore` backed by DataStore Preferences (JSON via kotlinx.serialization).
- `DeckForegroundService`: persistent notification while paired/Desk Mode active; type `connectedDevice`. App requests POST_NOTIFICATIONS on Android 13+.
- `ui/theme/`: dark instrument panel. Colors: background `#0A0F14`, surface `#121A22`, raised `#1B2630`, primary teal `#5EEAD4`, text `#E6EDF3`, muted `#8B9AA8`, success `#4ADE80`, warning `#FBBF24`, danger `#F87171`, info `#60A5FA`. Sans default typography, monospace for live numbers and output. Rounded rectangles, no pill-heavy chrome.
- `ui/DeckHome.kt`: top status bar (host name, connection state, RTT if known, "Pages" button), horizontally scrollable page tabs, active page content, snackbar host. When the active page changes, call `controller.watch(streamsForPage)`; pages requiring no stream send an empty set. Pages are plain, stateless composables fed from controller state so UI stays testable and simple.
- Pages:
  - **Usage**: provider cards with state badge, freshness, refresh action, grouped meters (used percent, bar, reset countdown), stale/error banners. Ticking local clock updates freshness/countdowns without server traffic. Manual refresh disabled briefly after tapping.
  - **System**: headline tiles (CPU %, memory, GPU if present, CPU temperature if a sensor matches), CPU sparkline from recent snapshots, hardware sensor list, network rate, disks, host uptime. Empty sensors show an honest explanation.
  - **Macros**: adaptive grid of large macro buttons with host-provided colors/labels; confirm dialog for `confirm = true`; running spinner/disabled state; latest-run card with status, duration, exit code, and scrollable output tail. Extra macro pages filter by macro group.
  - **Touchpad**: large gesture surface, drag with one finger for relative move, tap for left click, two-finger tap for right click, two-finger drag for scroll, buttons for Left, Right, and Drag lock. Releasing the page while drag lock is active releases the left button. A pure accumulator converts pixel deltas/scroll into integer messages.
  - **Keyboard**: local text field using the phone IME; Send commits the whole buffer as `TextInput` and clears; Backspace edits the buffer or sends a host backspace when empty; special-key grid (Esc, Tab, Enter, Backspace, Delete, arrows, Home, End, PgUp, PgDn); shortcut row (Copy, Paste, Cut, Undo, Redo, Select All, Save, Find, Alt+Tab). Disabled with a clear message when not connected.
- **Page configuration**: `PageType` = USAGE, MACROS, SYSTEM, TOUCHPAD, KEYBOARD, MACRO_GROUP. Defaults: Usage, Macros, System, Touchpad, Keyboard, all visible. `MACRO_GROUP` has a title and optional group filter. A "Pages" sheet lets the user move pages up/down, toggle visibility (at least one visible page required), add/remove macro pages, and reset defaults. Persist as JSON list in DataStore. Local per device.
- **Pairing UI**: onboarding screen with "Scan QR on PC" (CameraX + ML Kit barcode scanner, runtime camera permission) and "Paste pairing link" fallback. States show connecting, waiting for approval on PC, and failures with retry. After pairing, home screen appears. "Forget host" clears storage/key and stops the service.

## 8. Security model and known limitations

- Threat model: malicious apps/devices on the same LAN, passive or active network attackers on Wi-Fi, a lost paired phone, and a malicious client that ignores UI limits. Out of scope: compromised PC, compromised phone OS, physical coercion, malicious host config authors.
- Server-auth TLS 1.3 with a self-signed cert; the phone trusts only the certificate matching the QR fingerprint, and later only the stored host fingerprint. No system CA dependency. Host pins the device public key and verifies fresh signatures each connection.
- Pairing requires the QR token, proof of possession of the new private key, and explicit host approval. Tokens are single-use and expire. Pending pair steps time out. Session handshakes time out after 10 s.
- Every RPC and input path enforces scopes. Unknown devices, bad signatures, wrong tokens, and expired tokens produce generic failures. Secrets are never sent to phones or logged. Provider HTTP calls use no redirects so bearer tokens cannot leak to a redirect target.
- Host private key and config live under the user's data directory with owner-only permissions on Unix. Windows relies on user-profile ACLs in the prototype; moving the key to DPAPI/CNG and signing the binary are release hardening tasks, not prototype claims.
- Input injection is limited by Windows UIPI and secure desktop. Touchpad/keyboard are for ordinary desktop apps.
- The prototype has no Windows real-device smoke test yet unless a Windows machine is available. `cfg(windows)` code is type-checked with a Windows Cargo target; setup and smoke-test docs must say exactly what has and has not been verified.
- Third-party usage endpoints can change. Adapters fail visibly (`STALE`/`ERROR` with message) and never fabricate data.

## 9. Development and verification loop

- Work is split into the tasks in `docs/superpowers/plans/2026-12-19-deck-prototype.md`. A controller session owns architecture, task briefs, review packages, the ledger, and final verification. Fresh implementation subagents edit files; fresh reviewers inspect each diff for spec compliance and quality before the next task starts.
- Every task ends with runnable checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` for Rust; `./gradlew :app:testDebugUnitTest :app:assembleDebug` for Android; plus `cargo check -p deck-host --target x86_64-pc-windows-gnu` once Windows-specific code exists.
- Fakes and fixtures make logic testable on Linux: mock usage adapters and HTTP fixtures, mock system source, recorded input sink, temporary directories, real TLS WebSocket integration tests on loopback. Android helper logic is covered by JVM unit tests; Compose UI is compiled and reviewed here, with on-device smoke tests listed in docs for real hardware.
- Final verification must report honestly: tests run, APK path, dev host command, unverified hardware items, and rulings made.

## 10. Definition of done for the prototype

- All planned tasks complete and reviewed.
- `cargo test` passes for the workspace; Rust fmt/clippy clean; Windows target check passes for host.
- Android unit tests and debug APK build pass locally.
- `deck-host --dev` starts, prints a QR pairing URI, and completes the automated host integration tests covering pair, auth, scopes, watches, refresh, macros, ping, and input recording.
- Docs explain dev mode, Windows setup (including Claude/OpenCode/Antigravity and optional LHM), Android build/install, pairing, security model, protocol, limitations, and a manual device smoke checklist.
