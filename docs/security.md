# Deck security model

This document describes what the prototype protects against, what it deliberately does not,
and the exact operator procedures for the current code. It complements the contract in
`docs/superpowers/specs/2026-12-19-deck-prototype.md` sections 5–8.

## Threat model

**In scope:**

- Malicious devices or apps on the same LAN trying to connect without pairing, replay a
  pairing token, impersonate the host, or authenticate as another phone.
- Passive or active network attackers on Wi-Fi (certificate pinning, TLS 1.3, signed nonce
  challenges, no user data sent in clear).
- A lost or stolen paired phone being used by someone else to reach the PC.
- A malicious client that ignores the Android UI limits (the host enforces scopes,
  confirmation, busy checks, and input validation).
- Accidental secret leakage into protocol errors, logs, or macro metadata.

**Out of scope:**

- A compromised PC (including malicious host config/macros or a PC already under attacker
  control).
- A compromised phone OS or rooted device with extracted Keystore access.
- Physical coercion or shoulder-surfing the QR code or terminal approval.
- Protecting the PC from the operator's own approved macros.
- Remote access over the internet: there is no cloud relay, port forwarding, or VPN built in.

## Transport and host authentication

- The host generates and persists a self-signed ECDSA P-256 certificate (valid ten years) and
  private key under `<data-dir>/identity/host.json`. `host_id` is a UUID v4 assigned once;
  regenerating the identity requires re-pairing all phones.
- `deck-host` serves **TLS 1.3 only** (rustls, ring provider, no client certificates). The
  WebSocket endpoint is on the same port (default `47653`).
- The pairing QR/URI contains `fp`, the lower-case SHA-256 of the host certificate DER. The
  Android `PinnedTrustManager` trusts **only** the leaf certificate whose SHA-256 equals that
  pin; hostname verification is bypassed solely because the self-signed certificate is
  authenticated by exact fingerprint. Later connections use the stored pin. A changed host
  certificate fails to connect and requires re-pairing.
- No system CA store is used. No plaintext WebSocket or fallback transport exists.

## Device authentication

- The phone generates a non-exportable ECDSA P-256 key in Android Keystore (alias
  `deck_device_key`, `SHA256withECDSA`). Its X.509 SubjectPublicKeyInfo DER is registered on
  the host at pairing. The private key never leaves Keystore.
- Pairing binds the new key to the host's fresh 32-byte `server_nonce` and the one-time QR
  token in the transcript
  `deck-pair-v1\n<token>\n<server_nonce_hex>\n<public_key_spki_base64url_nopad>`.
- Each later connection sends a `ClientAuth` signature over
  `deck-auth-v1\n<device_id>\n<server_nonce_hex>\n<client_nonce_hex>` with fresh server and
  client nonces. Signatures are ASN.1 DER ECDSA P-256 with SHA-256 (see
  [protocol.md](protocol.md#signatures)).
- The host stores only the device's public key and granted scope numbers. Unknown device
  IDs, bad nonce/signature lengths, and bad signatures all receive the same generic
  `AuthResult { ok: false, reason: "Authentication failed" }` and close.

## Pairing gates

A phone is paired only if **all** of these succeed:

1. It possesses a currently active QR token (32 random bytes, 64 lower-case hex chars).
2. The token is unexpired (`host.pairing_ttl_secs`, default 300 s) and not rotated away.
   The host reprints and rotates the token every `max(pairing_ttl_secs - 60, 30)` seconds
   (default 240 s), immediately invalidating the previous token.
3. It supplies a valid SPKI public key, valid non-empty requested scopes (no
   `SCOPE_UNSPECIFIED`), a valid trimmed device name (1..=64 chars), and a valid signature
   over the pairing transcript for this connection's server nonce.
4. A human at the PC explicitly approves the request: in the CLI, `y` or `yes` at the
   terminal prompt (anything else, or EOF, denies); in the desktop app, an explicit click on
   **Approve** in the Pairing request card (clicking **Deny**, closing the window, or quitting
   denies). Nothing is auto-approved.

Implementation details and prototype limits:

- Token comparison is constant-time; a single-use token is consumed only after the device
  is persisted, and pairing verification, approval, persistence, and consumption are
  serialized behind one server-wide gate so two concurrent requests cannot both use one
  token. A second concurrent request waits behind the gate and is rejected once the token
  is consumed.
- Invalid/expired token, bad signature, bad scopes, or bad key all return
  `PairDecision { accepted: false, reason: "Pairing code invalid or expired" }`; denial
  returns `PairDecision { accepted: false, reason: "Denied on host" }`. Neither reveals which
  verification factor failed.
- The **first envelope** after `ServerHello` must arrive within 10 seconds or the connection
  closes. TLS accept and the WebSocket HTTP upgrade each time out after 5 seconds, so a
  client that completes TCP/TLS but stalls the upgrade cannot hold a socket or task
  indefinitely. There is no separate timeout while the approval prompt is waiting for the
  operator: the pairing gate (and any other pairing request) stays held until the operator
  enters a line or stdin reaches EOF. Do not leave an approval prompt unattended; close the
  host terminal/process to cancel a stuck prompt.
- The Android client bounds each connect/handshake attempt to about 10 seconds, including
  TLS/WebSocket setup (before the socket opens), awaiting `ServerHello`, awaiting the pair
  response, and awaiting `AuthResult`. On expiry it closes/cancels the socket and fails the
  attempt (next candidate, pairing failure, or paired reconnect/backoff). After the host
  sends `PairPending`, the phone waits without an artificial timeout while the PC user
  decides the approval prompt.
- During pairing, the phone also requires `ServerHello.host_id` to match the QR payload
  `host` binding before sending `PairRequest`; paired authentication keeps its existing
  stored-pin/device-auth checks.
- The host terminal or desktop window displays the requesting device name, requested
  scopes in plain names, and remote address. Anyone with access to the host terminal/window
  can approve; protect the PC session.
- **Desktop window approval:** `crates/desktop` wraps the same server and pairing gates; it
  does not weaken or bypass them. `GuiApprover` implements the existing `PairingApprover`
  trait: it sends only sanitized display copies (device name ≤64 chars, address ≤96 chars
  with control/bidi characters removed; the full scope list) over a `std::sync::mpsc` channel
  to the GUI and blocks on a one-shot reply channel inside the server's `spawn_blocking`
  task, so the Tokio runtime and pairing gate are never blocked on a GUI thread. The window
  shows the card at the top of the content with amber emphasis, the trust cue "Only approve
  if you just scanned or pasted a pairing code from this PC.", and separate **Approve** /
  **Deny** buttons. Only an explicit click replies `true`; the server's pairing gate already
  serializes requests (additional queued approvals are shown one at a time, defensively
  behind a `VecDeque`). A dropped reply channel (for example closing the window while a card
  is pending) makes `recv()` fail and returns `false`, denying the phone, and the GUI sends
  `false` to any pending card during shutdown before joining the host thread. Closing the
  window stops the in-process host and releases its listening port; the same core server,
  identity, certificate, `devices.json`, scopes, and data directory are used as the CLI.

## Scopes

Scopes are granted per device from the phone's requested list during pairing (the Android app
requests all five). They are persisted in `devices.json` and checked on the host for every
request and input event; the phone UI is not a security boundary.

| Scope | Value | Allows |
|---|---|---|
| `SCOPE_USAGE_READ` | 1 | `Watch`/`Unwatch` `STREAM_USAGE`, `RefreshUsage` |
| `SCOPE_SYSTEM_READ` | 2 | `Watch`/`Unwatch` `STREAM_SYSTEM` |
| `SCOPE_MACROS_READ` | 3 | `Watch`/`Unwatch` `STREAM_MACROS` |
| `SCOPE_MACROS_RUN` | 4 | `RunMacro` |
| `SCOPE_INPUT_CONTROL` | 5 | `InputEvent` (touchpad, keyboard, text) |

`Ping` requires any authenticated non-unspecified scope. `Watch`/`Unwatch` require the scope
matching the requested stream; `Unwatch` with a valid stream but missing scope returns
`PERMISSION_DENIED`. There is currently no host CLI to edit scopes after pairing; change
`scope_numbers` in `devices.json` with the host stopped, or re-pair.

## Credentials and privacy

Host-side provider credentials stay on the PC. They are never included in wire messages,
protocol errors, or logs, and the phone only receives normalized usage windows and generic
state messages.

- **Claude:** the host reads `claudeAiOauth.accessToken` (and optional
  `subscriptionType`) from the Claude Code credentials file on every fetch:
  `usage.claude.credentials_path` if configured, else
  `$CLAUDE_CONFIG_DIR/.credentials.json`, else `~/.claude/.credentials.json`
  (`%USERPROFILE%\.claude\.credentials.json` on Windows). It calls
  `GET https://api.anthropic.com/api/oauth/usage` with `Authorization: Bearer <token>` and
  `anthropic-beta: oauth-2025-04-20`. The endpoint is undocumented by Anthropic and may
  change; error messages include only generic guidance (for example "Claude login expired.
  Open Claude Code to refresh.") and never response bodies or tokens. Missing/unreadable
  credentials or 401/403 produce `AUTH_REQUIRED`; cached windows remain as `STALE`.
- **OpenCode Go:** on every fetch the host first checks the environment variable named by
  `usage.opencode.api_key_env` (default `OPENCODE_API_KEY`); a non-empty trimmed value is an
  explicit override. Otherwise it reads the active `opencode-go` row (newest `time_updated`)
  from OpenCode's local SQLite store read-only: `usage.opencode.credentials_db` if set, else
  `OPENCODE_DB` if non-empty, else `$XDG_DATA_HOME/opencode/opencode.db` if set, else
  `~/.local/share/opencode/opencode.db`
  (`%USERPROFILE%\.local\share\opencode\opencode.db` on Windows). The database is opened
  read-only/no-mutex and is never created, written, or migrated; only the JSON `key` field
  is extracted. The host calls `GET https://opencode.ai/inference/go/v1/usage` with
  `Authorization: Bearer <key>`; the key is never sent to the phone, logged, or echoed in
  errors. Missing/unusable key or 401/403 produce `AUTH_REQUIRED` with static guidance
  naming only the configured env variable (store rejections say to sign in again or update
  it; env rejections say to update it), while fixed/test keys use generic configured-key
  wording.
- **Antigravity:** the host executes the configured `agy` (default `agy` from PATH) with
  arguments `usage --json`, stdin null, stderr discarded, 15 s timeout, and 1 MiB output cap.
  Output is parsed for quota windows only; raw output is never returned or logged. Parse or
  exit failures produce generic transient messages.
- **HTTP clients:** provider requests and the optional LibreHardwareMonitor fetch use
  `reqwest` with redirects disabled (so a bearer token cannot follow a redirect to another
  host) and timeouts (15 s provider requests, 2 s LHM fetch). Tokens are sent only to the
  configured provider URL. The default URLs are HTTPS, but overridden `usage.claude.api_url`
  and `usage.opencode.usage_url` values are **not scheme-validated**: a custom `http://` URL
  would send the bearer token over plaintext HTTP. Only override them with `https://` URLs
  you trust.
- **Linux native sensors are local and read-only:** on Linux the host reads world-readable
  `/sys/class/hwmon` sysfs files without root and, when installed, runs the local
  `nvidia-smi` CLI once per sample with a ~700 ms timeout. No secrets are read; `nvidia-smi`
  stdout is parsed for the first GPU's temp/utilization/memory and raw output is never
  logged. Missing binary, non-zero exit, timeout, invalid UTF-8, or malformed CSV silently
  omits the NVIDIA fields. LHM and Linux sensors are supplementary; base metrics still work
  without them.
- **Dev mode:** `--dev` uses simulated usage/system/input. Real mode never mixes mock data
  into real providers. Mock labels/readings explicitly say simulated; real-mode sensors on
  Linux come only from `/sys/class/hwmon` and optional local `nvidia-smi`.
- **System/input privacy:** system snapshots include hostname, OS, CPU/memory/network/disk
  metrics, and optional hardware sensor readings from LHM and (on Linux) `/sys/class/hwmon`
  plus first-GPU temp/utilization/memory from local `nvidia-smi`. Input events (pointer, key
  chords, typed text) are processed in memory, are not logged, and invalid events are
  dropped without echoing contents. Macro run state, IDs, exit codes, and stale/timed-out
  errors are logged; macro stdout/stderr is **not** logged (though up to the last 8 KiB is
  sent to phones in `MacroRun.output_tail` by design).
- **Macro metadata:** `Macro` sent to phones contains only id, label, description, group,
  icon, color, and confirm flag. Command, args, cwd, and env stay on the host.
- **Audit logs:** the host logs pairing accept/deny/reject (with device name/id and
  non-secret reject reason categories), auth failures (device id and reason category),
  permission denials (scope), usage refresh rate limiting, and macro starts/finishes/timeouts.
  It does not log tokens, keys, nonces, typed text, provider response bodies, or full macro
  output. `tracing` verbosity is controlled by `RUST_LOG` (default `info`); avoid `trace`
  level when sharing logs.

## Files and permissions

The data directory defaults to `%LOCALAPPDATA%\deck` on Windows and
`~/.local/share/deck` on Linux (or `--data-dir`). Contents:

```text
config.toml          host/usage/system config (created with mode 0600 on Unix)
macros.toml          host-owned macro definitions (created 0600 on Unix)
identity/host.json   host id, name, self-signed cert PEM, private key PEM (0600; dir 0700)
devices.json         paired device records: device_id, name, public_key_der (base64),
                     scope_numbers, paired_at_ms (0600 on Unix; atomic temp+rename)
cache/usage.bin      protobuf usage snapshot cache (normalized data, no secrets)
deck-desktop.log     desktop-app diagnostics only (append-only; no tokens, keys, or text)
```

The desktop app uses the same data directory layout and permissions as the CLI (it creates
`config.toml`/`macros.toml` with mode 0600 and `identity/` with mode 0700 on Unix). Its log
file records startup/connection diagnostics and never contains pairing tokens, pairing URIs,
credentials, or typed text.

- On Unix, the identity directory is `0700`, and identity/config/macros/devices files are
  created/rewritten with owner-only `0600` permissions (atomic writes via temp + rename for
  identity and devices). Protect the account and filesystem; the identity file contains the
  TLS private key in plaintext PEM.
- On Windows the prototype relies on the user-profile ACL inherited by
  `%LOCALAPPDATA%\deck`; there is no explicit per-file ACL hardening. Moving the host private
  key into DPAPI/CNG and code-signing the binary are future hardening tasks, **not** claims
  of this prototype.
- The phone stores the paired host record in DataStore Preferences (`deck_pairing`), page
  layout in `deck_pages`, and the device private key in Android Keystore. Android backup is
  disabled (`android:allowBackup="false"`).
- On the host, `devices.json` is the device allowlist. Back it up only if you accept the
  public-key/scope data in it; it contains no private keys.

## Lost or stolen phone

There is **no host device-revoke CLI or UI** in the prototype, and the phone's Forget action
does not remove the host record. Do this:

1. Stop `deck-host` on the PC (Ctrl+C) so no connection can be accepted while editing.
2. Edit `<data-dir>/devices.json` (a JSON array of objects with `device_id`, `name`,
   `public_key_der`, `scope_numbers`, `paired_at_ms`). Remove the lost phone's object (or
   delete the file to remove all devices).
3. Restart `deck-host`. The host loads `devices.json` at startup only. All further login
   attempts from the removed device receive the generic `Authentication failed` result.
4. Optional: restart the host also generates and prints a fresh pairing QR/token, so any old
   pairing link is no longer valid.
5. On any remaining phone you want to keep, the removed record does not affect it; it
   continues authenticating with its own device_id/key. If the host identity file was
   deleted/regenerated, all phones must re-pair.

What **Forget this PC** on the phone does (actual current behavior):

- Stops the transport/connection, clears the stored paired-host record from DataStore, and
  stops the foreground service; the onboarding screen returns. Android Keystore key alias
  `deck_device_key` is not deleted by Forget (`AndroidDeviceSigner.reset()` exists but is not
  wired into Forget), so a later pairing reuses that key under a new host-side device record.
- The host keeps the old device entry in `devices.json` until you remove it as above. If the
  phone is lost, always remove the entry on the host.

If you suspect the host identity file leaked, stop the host, delete
`<data-dir>/identity/host.json`, restart (new host_id/certificate/fingerprint), and re-pair
every phone. Old QR links and old pins stop working. On a phone that was already paired, a
changed host certificate fails the TLS pin before the socket opens, so the phone keeps
reconnecting/failing until the user taps **Pages → Forget this PC** and pairs with a fresh
QR; there is no re-pair flow without Forget.

## Known limitations

- **No remote access or VPN built in.** Phone↔PC control traffic is LAN-only with no Deck
  relay or account service; do not port-forward TCP 47653 to the internet. The PC host still
  makes outbound requests to the configured Claude/OpenCode APIs (and optional local `agy`
  CLI / optional local LibreHardwareMonitor server); see the credential section above. Use a
  VPN such as WireGuard or Tailscale later if remote access is needed. Bind `0.0.0.0:47653`
  only on networks you trust (Windows Firewall should allow only the Private profile).
- **No host device-revoke CLI/UI.** Removal requires stopping the host, editing
  `devices.json`, and restarting (above). Phone Forget leaves the host record intact.
- **No per-device scope editing UI** after pairing; scopes are granted at pairing time and
  stored in `devices.json`.
- **No separate approval timeout.** The pairing gate is held while the CLI waits for `y`/`yes`
  on stdin or the desktop window waits for Approve/Deny, so a stalled operator blocks other
  pairing attempts until answered, the window is closed, or the host exits. The host closes
  connections whose first envelope does not arrive within 10 s, and the Android client bounds
  each connect/handshake attempt to about 10 s (including TLS/WebSocket setup, `ServerHello`,
  pair response, and auth result), but it waits without an artificial timeout after
  `PairPending` while the PC user decides. The desktop window queues concurrent requests and
  shows one card at a time; closing it denies the pending card.
- **Windows protection relies on user-profile ACLs.** DPAPI/CNG protection for the host key
  and Authenticode code signing are future hardening, not present; the desktop prototype
  executable (`dist/windows/Deck Host.exe`, cross-built) is unsigned and has not been run on
  Windows in this environment.
- **Input backend limits.** On Windows, `SendInput` cannot inject into the secure desktop
  (UAC/lock screen), elevated windows (UIPI), or some games/protected apps. On Linux real
  mode creates `/dev/uinput` virtual mouse and keyboard devices; this requires write access
  to `/dev/uinput` (for example a udev ACL or the `input` group) and otherwise falls back to
  an unsupported sink. No root is required with that access. Virtual uinput devices work
  system-wide under KDE Wayland and X11 at the compositor level (locked sessions or
  exclusive grabs may still block). `--dev` records mock input and never opens uinput.
  Linux text input supports printable ASCII plus newline/tab only (uinput has no Unicode
  codepoint event); non-ASCII text is rejected. There are no anti-cheat or game input
  guarantees.
- **Touchpad drag-lock release is not guaranteed on disconnect.** Leaving the Touchpad page
  or switching tabs while still connected sends a left-button-up, but if the connection drops
  or the app is killed mid-drag, inputs are no longer accepted by the controller/transport and
  that release cannot be delivered; the host has no release-on-disconnect state. A held left
  button can remain stuck on the PC. After reconnecting, tap **Left** once (sends left
  down+up) to clear it. Fixing this (host-side release on disconnect or similar) is a known
  prototype follow-up.
- **LibreHardwareMonitor is an optional user-run local web server.** The host fetches
  `lhm_url` (for example `http://127.0.0.1:8085/data.json`) without authentication; keep it
  bound to localhost. If LHM is not running or fails, LHM sensors are simply absent.
- **Linux sensor coverage depends on sysfs and `nvidia-smi`.** The host reads only what
  `/sys/class/hwmon` and the local `nvidia-smi` expose; missing chips, unreadable files, or
  an absent/failing `nvidia-smi` simply omit those sensors (no root needed). Only the first
  NVIDIA GPU is queried. AMD/Intel GPU temps appear from hwmon when the driver exposes them;
  NVIDIA utilization/memory come from `nvidia-smi`. Mock `--dev` values are simulated, and a
  machine with no readable sensors honestly shows the no-sensor state.
- **Antigravity quotas require a supported CLI login.** Antigravity API-key login does not
  expose quota usage through `agy usage --json`; the provider will show an error/unavailable
  state instead of data. CLI 1.5.22+ is required for the `usage --json` form.
- **Third-party usage endpoints are undocumented and may change.** Claude's OAuth usage
  endpoint is a community contract, not an official Anthropic API guarantee; OpenCode Go's
  usage endpoint is likewise subject to change. Failures are shown visibly as
  `STALE`/`ERROR`/`AUTH_REQUIRED`/`UNAVAILABLE`; the host never fabricates data.
- **Generic errors.** Protocol and auth errors are intentionally non-enumerating and short;
  detailed failure reasons stay in host logs (without secrets). Some diagnostics are
  therefore coarse.
- **UI polish is complete; hardware visual QA is pending.** Task 16's presentation-only
  Apple-design pass is complete (`docs/ui-review.md`), including wrapping and sanitizing
  untrusted terminal prompt fields and advertising only reachable addresses on loopback
  binds. No real Android device or Windows terminal visual/runtime verification has been
  done here.
- **Hardware verification pending.** The host's Windows GNU target type-check passes with
  mingw (`x86_64-w64-mingw32-gcc`) and runs in `scripts/check.sh`, but native Windows
  MSVC compilation/runtime, Windows Firewall, `SendInput`, Windows hardware behavior, real
  Android device behavior (camera/ML Kit, Keystore, foreground service, DataStore), real
  provider endpoints, and Windows LHM have not been smoke-tested in this environment. Linux
  native `/sys/class/hwmon` and `nvidia-smi` parsing are covered by fake-sysfs/fixture tests
  only; live laptop sensor display is not verified by the automated suite. Linux
  `/dev/uinput` input is covered by pure mapping/ASCII-encoder unit tests only; live
  virtual-device injection is not verified by the automated suite. See
  [smoke-test.md](smoke-test.md).
