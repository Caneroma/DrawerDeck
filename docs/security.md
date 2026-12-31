# DrawerDeck security model

This document describes what DrawerDeck protects against, what it deliberately does not,
and the exact operator procedures for the current code.

## Threat model

**In scope:**

- Malicious devices or apps on the same LAN trying to connect without pairing, replay a
  pairing token, impersonate the host, or authenticate as another phone.
- Passive or active network attackers on Wi-Fi (certificate pinning, TLS 1.3, signed nonce
  challenges, no user data sent in clear).
- A lost or stolen paired phone being used by someone else to reach the PC.
- A malicious client that ignores the web client's UI limits (the host enforces scopes,
  confirmation, busy checks, and input validation).
- Accidental secret leakage into protocol errors, logs, or macro metadata.

**Out of scope:**

- A compromised PC (including malicious host config/macros or a PC already under attacker
  control).
- A compromised phone or browser profile that can use the stored device key.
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
  browser cannot pin a certificate, so it warns once on the first visit (see the browser pairing
  section). A changed host certificate requires re-pairing.
- No system CA store is used. No plaintext WebSocket or fallback transport exists.

## Device authentication

- The browser generates a non-extractable ECDSA P-256 key pair kept in IndexedDB
  (`web/public/js/core/keys.js`). Its X.509 SubjectPublicKeyInfo DER is registered on
  the host at pairing. The private key never leaves the browser's key store.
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
   (default 240 s), immediately invalidating the previous token. A new token also appears as soon as one has been used.
3. It supplies a valid SPKI public key, valid non-empty requested scopes (no
   `SCOPE_UNSPECIFIED`), a valid trimmed device name (1..=64 chars), and a valid signature
   over the pairing transcript for this connection's server nonce.
4. A human at the PC explicitly approves the request: in the CLI, `y` or `yes` at the
   terminal prompt (anything else, or EOF, denies); in the desktop app, an explicit click on
   **Allow** in the request card (clicking **Refuse**, closing the window, or quitting
   denies). No answer within two minutes denies too. Nothing is auto-approved.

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
  indefinitely.
- A request waits at most two minutes (`APPROVAL_TIMEOUT` in `crates/host/src/pairing.rs`) for
  an answer, counted from when it is shown, not while it waits behind another request. The
  server enforces this for every approver: from the deadline on the answer is ignored, nothing
  is stored, the token is not consumed, the gate is released, and the device receives
  `PairDecision { accepted: false, reason: "No answer on the PC. Try again." }`. The reason says
  nothing about the credentials, which had already passed.
- The approver cannot be cancelled, so each one also stops waiting at the deadline. The window
  drops the request card. The command-line host discards everything typed at the terminal before
  a prompt, half-typed lines included (answers piped in before the first request are not typed and
  still count). After a request has run out it also ignores the next line and asks again, so a
  late "y" cannot approve a later request.
- The web client bounds each connect/handshake attempt to about 10 seconds, including
  TLS/WebSocket setup (before the socket opens), awaiting `ServerHello`, awaiting the pair
  response, and awaiting `AuthResult`. On expiry it closes/cancels the socket and fails the
  attempt (next candidate, pairing failure, or paired reconnect/backoff). After the host
  sends `PairPending`, the phone runs no timer of its own: the host answers within two
  minutes.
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
  shows the card at the top of the content with amber emphasis, the trust cue "Only allow
  if you just scanned or pasted a pairing code from this PC.", and separate **Allow** /
  **Refuse** buttons. **Allow** stays off for one second after a request takes the card, and each
  request's buttons are separate controls, so a click aimed at an earlier card cannot approve the
  next one. Only an explicit click replies `true`; the server's pairing gate already
  serializes requests (additional queued approvals are shown one at a time, defensively
  behind a `VecDeque`). A dropped reply channel (for example closing the window while a card
  is pending) makes the receive fail and returns `false`, denying the phone, and the GUI sends
  `false` to any pending card during shutdown before joining the host thread. Closing the
  window stops the in-process host and releases its listening port; the same core server,
  identity, certificate, `devices.json`, scopes, and data directory are used as the CLI.

### One-scan pairing

The pairing QR encodes the browser pairing link and carries the pairing fields in its URL fragment:
`pair` (the token), `fp` (the certificate fingerprint), `host`, `name` and one `addr` per advertised
address. Browsers never send the fragment to the server. The browser opens that link and pairs directly,
with the same single-use token, device signature, explicit owner approval and certificate fingerprint rules.

### Duplicate devices

Approving a pairing whose device name matches a device already paired replaces that older entry, and
the old key is revoked. The approval card says so before the owner approves. The device list shows when
each device was last seen.

## Scopes

Scopes are granted per device from the phone's requested list during pairing (the web client
requests all five). They are persisted in `devices.json` and checked on the host for every
request and input event; the phone UI is not a security boundary.

| Scope | Value | Allows |
|---|---|---|
| `SCOPE_USAGE_READ` | 1 | `Watch`/`Unwatch` `STREAM_USAGE`, `RefreshUsage` |
| `SCOPE_SYSTEM_READ` | 2 | `Watch`/`Unwatch` `STREAM_SYSTEM`, `STREAM_MEDIA`, `STREAM_NETWORK`, `STREAM_SPEED_TEST`, `STREAM_ON_AIR` |
| `SCOPE_MACROS_READ` | 3 | `Watch`/`Unwatch` `STREAM_MACROS`, `STREAM_TIMERS`, `STREAM_MIC_LEVEL`, `STREAM_FRONT`, and `STREAM_VOICE` for a device in Discord's list; `GetMacroIcon` |
| `SCOPE_MACROS_RUN` | 4 | `RunMacro`, `StopMacro`, `RunRow`, `OpenInfo`, `Choose`, `SetLevel`, `TurnKeys`, `HoldKeys`, `ReleaseKeys`, `SetTimer`, `StopTimer`, `MuteMic`, `StartSpeedTest`, `StopSpeedTest`; `JoinVoice` and `SetVoice` for a device in Discord's list |
| `SCOPE_INPUT_CONTROL` | 5 | `InputEvent` (touchpad, keyboard, text), `MediaControl` |
| `SCOPE_SYSTEM_POWER` | 6 | `SystemPower` (power off, suspend, restart, lock) |
| `SCOPE_CHATS_READ` | 7 | `Watch`/`Unwatch` `STREAM_CHATS`, `ShowOnPc`. Off at first, granted per device in the window |
| `SCOPE_CHATS_ANSWER` | 8 | `Watch`/`Unwatch` `STREAM_CHAT_ASKS`, `AnswerChat`; needs `SCOPE_CHATS_READ` as well. Off at first, granted per device in the window |

`STREAM_ALERTS` needs no scope: the list a device gets holds only what its scopes and the lists of the connections allow.

`Ping` requires any authenticated non-unspecified scope. `Watch`/`Unwatch` require the scope
matching the requested stream; `Unwatch` with a valid stream but missing scope returns
`PERMISSION_DENIED`. There is currently no host CLI to edit scopes after pairing; change
`scope_numbers` in `devices.json` with the host stopped, or re-pair.

Hotkey macros run under `SCOPE_MACROS_RUN` and do not check `SCOPE_INPUT_CONTROL`. The PC owner
writes each chord in `macros.toml`, and a phone can only trigger the macros that are defined there.
A phone with the macro run scope can therefore press any chord that the owner has written, including
the media keys that the owner added as Keys buttons, but it cannot send a chord that is not in `macros.toml`.
See [Macro kinds and the scopes they need](#macro-kinds-and-the-scopes-they-need).

The page layout stream (`STREAM_CONFIG`) needs no scope. Its message holds only page ids and an enabled
flag, so there is no secret to protect, and every paired device may watch it. This lets a phone show the
PC's pages without a scope change for phones paired earlier. No wire message changes the layout. Only the
desktop window does, through `layout.toml`, so a phone cannot reorder or hide pages on the PC.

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
  arguments `usage --json`, stdin null, a 15 s timeout, and a 1 MiB output cap. On failure, only a
  4 KiB prefix of stderr and stdout is read, to recognise an unsupported CLI or a sign-in prompt. That
  text is never returned or logged.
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
  `nvidia-smi` CLI at most every 2 seconds, only while a device watches the readings, with a ~700 ms timeout. No secrets are read; `nvidia-smi`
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
  errors are logged; macro stdout/stderr is **not** logged (the last 8 KiB of it is kept for
  the PC window only; `MacroRun.output_tail` is always empty on what phones receive).
- **Macro metadata:** `Macro` sent to phones contains only id, label, description, group,
  icon, color, confirm flag, and the icon hash. Command, args, cwd, and env stay on the host.
  The label is what stands on the button: the PC window fills it in with a program's, folder's
  or file's name (never its path) until the owner writes another one.
- **The list of programs** ("Choose a program") is read by the PC window from the desktop
  entries (Linux) or the start menu shortcuts (Windows), and the running processes of the same
  user are looked at to show which are open. The list, the paths, the arguments and what is
  open stay in the window: they are not sent to any device, written to a file or logged. Only
  the program that is chosen is stored, as `command` and `args` in `macros.toml`, and it is
  started with those words, never through a shell. A desktop entry is treated as data that
  may be hostile: names lose control characters and signs that turn or hide text, files and
  icons are read with size limits, and only ordinary files are opened.
- **Folder or file** buttons run `xdg-open` (Windows: `explorer.exe`) with the path as one
  argument. The path is chosen in the desktop portal's file window or written by the owner.
- **Audit logs:** the host logs pairing accept/deny/reject/timeout (with device name/id and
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
macros.toml          host-owned macro definitions (created 0600 on Unix); the previous version is kept as
                     macros.toml.bak, and a save writes macros.toml.tmp first (0600 on Unix)
layout.toml          the PC's page order and enabled flags (created on the first change; 0600 on Unix)
identity/host.json   host id, name, self-signed cert PEM, private key PEM (0600; dir 0700)
devices.json         paired device records: device_id, name, public_key_der (base64),
                     scope_numbers, paired_at_ms (0600 on Unix; atomic temp+rename)
cache/usage.bin      protobuf usage snapshot cache (normalized data, no secrets)
desktop.json         desktop window settings: keep_running_on_close, start_at_login,
                     auto_update_check, power_buttons, last_section (0600 on Unix)
connections.toml     what is on under Connections, and each one's list of devices (0600 on Unix)
obs-password         the password of OBS' remote control (0600 on Unix)
discord.json         the owner's Discord app and its sign-in (0600 on Unix)
codex-hook.json      the loopback address and secret for Codex's hook, while the listener runs (0600 on Unix)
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
- The browser keeps the paired host record and the device key in its own storage on the device
  (the key is non-extractable and stays in IndexedDB). Clearing site data forgets the pairing.
- On the host, `devices.json` is the device allowlist. Back it up only if you accept the
  public-key/scope data in it; it contains no private keys.

## Power control and Wake-on-LAN

Power buttons are a separate grant, `SCOPE_SYSTEM_POWER`. Pairing does not request it. The PC owner turns it on with
the **Power buttons** switch in Settings: the switch gives the grant to every paired device, takes it from each one
when it is turned off, and gives it to a device paired while it is on. It is off by default. A phone with the grant can power off, suspend, restart or lock the PC through the host's
power backend. The host does not run a shell for this: Linux asks logind over the system bus without
interaction, and Windows calls the shutdown, suspend and lock APIs. Lock covers only the session of the
user who runs the app. Backend failures return fixed plain
messages.

Treat the grant as strong. A stolen phone that still holds a valid pairing and the grant can power
off or restart the PC, so revoke the grant or remove the phone as soon as the phone is lost.
Turning the grant on or off closes that phone's live connection; the browser client reconnects and
authenticates again, so the new scope applies without a reload. Revoking means the next request is refused. Removing the
phone also deletes its record, as described under the lost-phone procedure below.

Wake-on-LAN is not sent from the browser client, because a browser cannot send UDP broadcast packets.
The phone Wake button is therefore gone. The host still publishes the wake targets (MAC address and
broadcast address) in its system snapshot for native clients, and it cannot check or acknowledge a wake
packet. Because
the packet is plain broadcast traffic, the network cannot authenticate it, and any device on the same
network can send one. The real switch is the BIOS or UEFI setting and the network adapter's wake
option. Turn wake off there if you do not want the PC woken from the LAN.

## Lost or stolen phone

The desktop window can remove a paired device. In **Devices**, press **Remove** and then
**Remove** again to confirm. The window deletes the record from `devices.json` (through the same
atomic write as pairing), closes that phone's live connection, and refuses its next sign-in with the
generic `Authentication failed`. Use this first. Removing all phones with **Remove all** closes
every live connection and requires each phone to pair again, so use it when you cannot tell which
phone was lost. The phone's Forget action does not remove the host record. Without the desktop
window, for example when you run the terminal host, do this:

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

What **Forget this PC** on the phone does:

- Clears this browser's pairing and device key, and the page returns to the pairing screen. The key
  is replaced on the next pairing, so a later pairing creates a new host-side device record.
- The host keeps the old device entry in `devices.json` until you remove it as above. If the
  phone is lost, always remove the entry on the host.

If you suspect the host identity file leaked, stop the host, delete
`<data-dir>/identity/host.json`, restart (new host_id/certificate/fingerprint), and re-pair
every phone. Old QR links and old pins stop working. On a phone that was already paired, a
changed host certificate fails the TLS pin before the socket opens, so the phone keeps
reconnecting/failing until the user opens the Settings sheet from the gear and taps **Disconnect**,
then pairs with a fresh QR; there is no re-pair flow without Forget.

## Linux input helper (pkexec)

The window's permission notice can give the app access to `/dev/uinput`, which the host needs to create
its virtual mouse and keyboard. The **Allow** button on the notice runs this fixed script as root through
`/usr/bin/pkexec`. The window checks that `/usr/bin/pkexec` exists before it starts anything:

```sh
set -eu
mkdir -p /etc/udev/rules.d /etc/modules-load.d
printf '%s\n' 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' > /etc/udev/rules.d/70-deck-uinput.rules
printf '%s\n' 'uinput' > /etc/modules-load.d/deck-uinput.conf
modprobe uinput
udevadm control --reload-rules
udevadm trigger --subsystem-match=misc --sysname-match=uinput
```

The script is a constant in `crates/host/src/health.rs`. It contains no user input, so the path,
the device name and the rule text cannot be changed from the phone or from a config file. The two
written files match `packaging/linux/70-deck-uinput.rules` and `packaging/linux/deck-uinput.conf`,
and tests check that they match.

What it grants:

- The udev rule tags `/dev/uinput` with `uaccess`. systemd-logind then gives an ACL on that device to
  the user who is logged in on the active local seat. Other local users get no access.
- The modules-load file loads the `uinput` module at boot. The helper does not add a sudoers rule,
  does not start a service, and does not change other devices.
- The administrator password is requested by polkit, not by DrawerDeck.
- The same steps can be run by hand with `sudo`. The commands are in [setup.md](setup.md#linux-the-fix-button-input-access).

The automated tests check the script text, the argument list and the exit-code messages with a fake
spawner. The real polkit prompt is part of the [release checklist](smoke-test.md).

To remove the helper, delete `/etc/udev/rules.d/70-deck-uinput.rules` and
`/etc/modules-load.d/deck-uinput.conf` as an administrator, then run `udevadm control --reload-rules`.
The access on the existing device node may remain until the device is created again, usually after a
reboot.

## Discovery (mDNS)

The host advertises the service `_deck._tcp.local.` on the LAN when it listens on a non-loopback
address and has at least one LAN IPv4 address. The record carries:

- the host name, as the instance name (control characters removed, at most 63 bytes),
- the bound TCP port,
- the TXT records `v=1` and `id=<host id>`,
- the LAN IPv4 addresses. Loopback, link-local, unspecified, multicast and IPv6 addresses are not
  advertised.

Nothing else is advertised: no certificate, no fingerprint, no devices, no scopes and no provider
data. The host checks its addresses every 30 seconds and registers the service again when the set
changes.

The host id is not secret. It is in the pairing QR code, and anyone on the LAN can read it from the
advertisement. The protection is the certificate pin, not the id. The phone accepts a discovered
address only if the certificate there matches the fingerprint saved at pairing. A device that
advertises the right id but presents another certificate is rejected. Such a device can be saved as a
candidate address for one attempt, until the eight-address cap pushes it out.

## Media scopes and artwork

The Media page uses the scopes that already exist. No new scope was added, so phones paired before
the media work keep their scopes and do not need to pair again.

- `SCOPE_SYSTEM_READ` lets a phone watch the media stream and fetch artwork. Watching shows, of up to
  8 sources at once, the title, artist, cover, playback state and position, and the program or website
  each comes from (before, a device had to choose a player to see its title); also the album of the
  active one. Covers and program logos are requested by id with `GetMediaArtwork`, so the phone never
  sends a URL or a path.
- `SCOPE_INPUT_CONTROL` lets a phone send media controls: play, pause, stop, next, previous, seek,
  shuffle, repeat, volume and mute. Controls are the same kind of input as the keyboard and pointer
  events, and the media keys in the keyboard page already need this scope.
  On Linux with KDE, previous and next for a YouTube video (not Shorts, not YouTube Music) press a fixed key when the browser reports
  no previous or next: Alt+Left, and Shift+N (YouTube's next video). The host first looks for the browser
  window that shows this video, by its title and window class (`org.kde.KWin`), and brings it to the front;
  without such a window no key is pressed. The phone cannot choose the key or the window, and titles and
  addresses are not logged. A key goes to the window in front, so a switch to another window in the 200 ms
  between the two would send it there.

A phone without the scope gets `PERMISSION_DENIED` for the stream, the artwork or a control. Controls
are also rate limited to 20 per second per connection (a burst of 20, refilled at 20 a second). A control
above the limit is refused with `RATE_LIMITED` and is not applied.

Artwork. The host fetches artwork itself only when a local player supplies an image URL in its metadata.
On Linux that is the MPRIS `mpris:artUrl` value. On Windows the session supplies the image bytes, and no
URL is fetched. The rules for a URL are these:

- `file://` URLs are read only when the canonical path (after resolving `..` and symlinks) lies under one
  of these roots: the system temporary directory, `$XDG_CACHE_HOME` or `~/.cache`, `~/.local/share`, and
  `$XDG_RUNTIME_DIR`. Roots that do not exist are ignored.
- `https://` URLs are fetched with the shared HTTP client. `http://`, `data:` and any other scheme are refused.
- Redirects are not followed. The request has a 5 second timeout and asks for `image/*`.
- The response must be `image/png`, `image/jpeg`, `image/webp` or `image/gif`. The type is then sniffed
  from the first bytes, and a mismatch with the declared type is refused. Empty data is refused.
- The body is read in chunks and refused above 1 MiB (1,048,576 bytes). Oversized data is never sent
  to a phone.
- The artwork id is the first 16 hex characters of the SHA-256 of the source string. It is not a secret
  and only names the cache entry. The host keeps the 24 most recently used images.
- A program's logo is the icon of the installed program that belongs to the player, drawn as for a button
  (on Windows also the icon of a running program's file). What a player says about itself (the MPRIS
  `DesktopEntry`, its bus name, the Windows app id) is only compared with the names of programs, never used
  as a path.

The host fetches a URL that a player on the PC supplied. A player that publishes a `file://` or `https://`
artwork URL therefore decides what the host reads or requests, within the rules above. The phone cannot
choose a URL.

Media state is read from the operating system session only while a phone watches the stream. The host does
not use a provider login for media.

## Macro kinds and the scopes they need

| Kind | Scope to run | What the host does | What the phone and logs see |
|---|---|---|---|
| `command` | `SCOPE_MACROS_RUN` | Opens the program in `command` with `args`, `cwd` and `env` from `macros.toml`, using an argument array and no shell. Confirmation and busy checks apply. See [Opened programs](#opened-programs). | Name, icon, colour and state only. |
| `hotkey` | `SCOPE_MACROS_RUN` | Presses the chord in `keys` through the host's input controller. Chords are written by the PC owner. No `SCOPE_INPUT_CONTROL` check is made. A button with `hold = true` keeps them down (see [Held keys](#held-keys)). | Name, icon, colour, state and that it holds. The keys are not sent. |
| `url` | `SCOPE_MACROS_RUN` | Starts the platform opener (`xdg-open`, `open` or `rundll32 url.dll,FileProtocolHandler`) with the link as one argument. Only `http` and `https` links are accepted. The opener is on its own, as an [opened program](#opened-programs) is. | Name, icon, colour and state only. The link, path and query are not logged. The output tail reads `Opened <host>`. |
| `app` | `SCOPE_MACROS_RUN` | Asks OBS, Docker, Steam or Discord to do the one thing the button names, while that program is on under Connections. See [Buttons of other programs](#buttons-of-other-programs). | Name, icon, colour, state, and what the button shows, such as the scene that is on. |
| `script` | `SCOPE_MACROS_RUN` | Writes the script text to a new file in the temp directory and runs it with an explicit interpreter argv (see below). | Name, icon, colour and state only. The script text, the interpreter and the file path are not sent or logged. What the script printed is not sent. |

### Opened programs

A program that a button opens belongs to the PC, not to DrawerDeck, and so does the opener of a website
button with the browser it may become. Quitting or updating DrawerDeck, or a phone that is lost or removed,
does not close it.

- On Unix it starts in a session of its own, with input and output on `/dev/null`. On Linux 5.11 and newer
  none of the app's open files or sockets go with it. On Windows it gets its own console and process group, and
  its window may show. The scripts, the OpenCode bell and the chat reads never do: on Windows they run with no
  console window (`CREATE_NO_WINDOW`) and in a process group of their own. The Windows behaviour has only been
  type-checked.
- It gets the environment DrawerDeck has, plus the button's `env`. When DrawerDeck runs as an AppImage, the
  variables the AppImage added for itself (`APPDIR`, `APPIMAGE`, `ARGV0`, `OWD`) are taken out.
- A program has no time limit unless `macros.toml` sets `timeout_secs` to another value than 30. Then its
  process group is killed at the limit, while DrawerDeck runs. A website's opener never has one.
- One button runs at most once at a time. The limit of four runs at the same time is for scripts, links and
  keys, and a run counts towards it only in its first 60 seconds: a phone with the Macros (run) scope can open
  every program button, each once, and can start every script button, four a minute.

### Held keys

A `hotkey` button with `hold = true` keeps its keys down while a finger is on it (`HoldKeys` and
`ReleaseKeys`, `SCOPE_MACROS_RUN`, as pressing it). The host lets the keys go when the device says so, when
its connection ends or it is removed, after 5 seconds without a sign from it, after 5 minutes at the latest,
and when the host ends. A device can only let go of what its own connection holds. A key that would not go up
is tried again every second. On Linux the kernel also lifts every key when the host's virtual keyboard goes,
however the process ended. **Windows keeps an injected key down when the process that pressed it is killed**
(Task Manager, a crash): pressing that key on the PC's own keyboard lifts it. Quitting the app and Ctrl+C on
the console program lift held keys first. The Windows behaviour has only been type-checked.

### Mic, sound, and what buttons show

| Kind | Scope to run | What the host does | What the phone and logs see |
|---|---|---|---|
| `mic`, `sound` | `SCOPE_MACROS_RUN` | Mutes or unmutes with `wpctl`, else `pactl`, as argument lists (Windows: Core Audio). A device name from `macros.toml` that begins with `-` is refused. | Name, icon, colour, the two words and on or off. No device name. |
| `lock`, `sleep` | `SCOPE_MACROS_RUN` | Locks the session or sleeps the PC through the power backend that `SystemPower` uses (logind on Linux, the lock and suspend APIs on Windows). Restart and turn off are not button kinds. | Name, icon, colour. Nothing else. |

### Lock and sleep buttons

A button of kind `lock` or `sleep` is made by the person at the PC, in the PC window, on purpose: it is one
more button, like a key press or a program. So any paired device that holds `SCOPE_MACROS_RUN` may press it,
also when the **Power buttons** switch is off. The switch still guards what a device can ask for on its own:
the `SystemPower` requests. A lock or sleep button does not let a device restart or turn off the PC.
Sleep asks first when the window makes the button, and the host checks the acknowledgement for every button
that asks first. A refused action ends the run as failed with the power backend's plain sentence.

To show that a button is on, muted or running, the host reads the mute of the mic and the sound and the
list of this user's processes (names, the first argument's file name, arguments and control group). It does
so only while a device watches the buttons or the window shows them. What is read stays in memory: it is not
logged or stored, and a device is told only a button's id, on, off or unknown, and two times. The names of
the programs, processes and audio devices are never sent.

### Info tiles

An info tile (`kind = "info"`) shows one short text or number and is never run. Its values are read only while a device
watches the buttons. Each connection gets them by its own scopes: a disk needs `SYSTEM_READ`, an AI limit `USAGE_READ`, the
days until a date and the time in another city nothing more than the buttons. GitHub's values, the meetings, the last
alert of your scripts and what an AI chat does go only to the devices in that connection's list, while the connection is on; the list is read again every second. A
device that may not see a value gets "Off on this device" and nothing of it. The path of a disk is never sent, and no value,
path or provider number is logged.

A tile with a script of its own shows the last line the script prints, at most 60 characters, without control characters
and marks that turn or hide text. **Every device that sees the buttons sees that line**, so a script should not print
anything private. The script runs as a script button's does (a file only the owner can read, removed at the end, an explicit
interpreter, no shell in between), only while a device watches the buttons, for at most 10 seconds, at most four at once;
then its whole process tree is ended. Its text, the rest of what it prints and its errors go to no device, no log and no
error message.

### Several steps

A button of several steps (`kind = "steps"`, up to 12 steps: open, keys, volume, wait, script) is checked as a whole before its
first step runs, also when a run starts at a later step: a program that is not on this PC, keys that cannot be pressed, a sound
that cannot be read or an interpreter that is missing refuses the run with `NOT_READY`, and nothing has run. Keys for a program
are pressed only when that program is proven to be in front, for up to 10 seconds; they are never pressed into another window. A
device sees the names of the steps and their states only: a step's own name, the sentence the PC makes from a program's file
name (without its folder) or the name the button gives it, the names of the keys pressed (such as Ctrl and 1, never the text a person types), a volume, a number of seconds, or "Run a script", and for a link its host name. Never a
command, an argument, a path, a script's text or output, or a link's address. A stop ends the step that runs; a
script's whole process tree is ended. "Ask me first", the one run at a time and the concurrency limit count for the whole
button, also for a start at a later step. Nothing of the steps goes into the log.

### AI chats

A device with the AI chats right (`CHATS_READ`) sees of each chat of Claude Code, Codex, OpenCode and Antigravity: the program, the title
(at most 80 characters, without control characters and marks that turn text around), its state, and since when. It never
gets what is written in a chat, a question, a folder or an id of the program, and with this right alone it cannot answer a
chat. No device can stop or start one.
Titles can be private, so no device sees a chat until "Sees the chats" is switched on for it in Connections, and each program
has a switch of its own there.

### Codex (chats and answers)

Codex's hook is a command that Codex runs for each event, with the event's JSON on stdin. The command hands only the
session id, the event name, the folder, the model, the turn, the tool and its input to the running app over loopback, with
a secret in a header. The address and the secret are in `codex-hook.json` in the data folder, owner-only, written when the
listener starts and removed when it stops. Nothing is logged. The prompt, the last message and the transcript path are not
read by the command or the app; the tool's response is not read either. The command prints only the decision's behaviour
and message, and only for a permission request that a device with the answer right (`SCOPE_CHATS_ANSWER` and `SCOPE_CHATS_READ`, as
for Claude Code and OpenCode) answers while Codex's switch is on; every failure prints nothing and exits 0. There is no
device list of its own for Codex.

### Alerts

An alert of a chat goes only to a device with the chats right, and an alert of a button only to a device with the buttons
right (`MACROS_READ`). The PC reads the chats for alerts only while such a device watches them. An alert holds the
program's name, a word for what happened, and the chat's title or the button's name, which the device could see already.
Never a run's output, a command, a path or an error text, and no alert text is logged.

#### Connections

Connections are the places alerts come from. Each is off until a person switches it on,
and each has its own list of devices that get its alerts: a device added later is in no list, and a removed device leaves
every list. A connection only reads; nothing is changed at the place it reads from.

- The settings live in `connections.toml` in the data folder: owner-only on Unix, written as the layout file is, with the
  keys this version does not know kept. A file that cannot be read or is not valid means every connection is off, and the
  file is kept aside as `connections.toml.broken`, so that nothing is written over it. The file is never logged.
- Your own scripts (`drawerdeck alert <words>`): the command does not start DrawerDeck. On Linux it calls one method,
  `Alert`, on the running app's name on the session bus (the name a second start uses); the app answers whether the
  alert was taken and the one line to print. Any program of the same user's session can call that method, so a script
  alert is as trusted as the person's session. The words are cleaned (no control characters, at most 120 characters) and
  at most 20 are taken in a minute. They are kept in memory only, are never logged, and never put in an error text. The
  command prints one line: a refused alert says why, and no line repeats the words. On Windows the command sends them to a
  loopback door (`alert-door.json`, owner-only in the data folder) that is open only while the connection is on; the same
  service takes them.
- A device that gets a connection's alert gets one short line (`source`, `what`, `name`) and nothing else
  (`docs/protocol.md`).

#### Buttons of other programs

A button of OBS, Docker or Steam needs `SCOPE_MACROS_RUN` like any button and has no list of devices: whoever may press buttons
may press it. Discord has its own list. A device sends only the button's id, or for a list the row it chose from what the PC
sent; it can name no container, game, scene or channel of its own. While a program is off under Connections, its buttons do
nothing and nothing is read. What is read is read only while a device or the window shows it.

- **OBS:** its own remote control (obs-websocket 5) on 127.0.0.1 only, port 4455 or the one you set. The password is in
  `obs-password` in the data folder; it is used for the handshake, sent to no device and never logged. The names of scenes and sources
  that a button uses go to the devices that see the button. Going live and stopping it ask first on the device.
- **Docker:** the program `docker` of this PC, as your user, with an argument array and no shell: `ps`, `start` and `stop`, of
  containers in its own list only. Nothing is created, removed, pulled or run, and no log, environment or command
  of a container is read. Stopping asks first. **Whoever may use `docker` can take over the PC,** which is why a device can do
  no more than start and stop.
- **Steam:** Steam's files are read, never written, with size limits. A press opens `steam://rungameid/<number>` for a game from
  that list. The game's picture is sent as the picture of its button. Nothing is ended.

#### Discord, through an app of your own

- The PC talks to Discord's app over its local socket (on Windows a named pipe). Its web address is asked only to exchange, renew
  and take back the sign-in: over HTTPS, redirects off, at most 15 s and 64 KB. The sign-in is asked for in Discord itself.
- `discord.json` in the data folder holds the id and secret of your app and the tokens, owner-only on Unix. **Disconnect** takes the
  sign-in back at Discord and deletes them. No secret, code or token reaches a device, a log or an error text.
- The rights asked for are `rpc`, `rpc.voice.read`, `rpc.voice.write`, `rpc.notifications.read` and `identify`. DrawerDeck
  cannot write messages, and older ones are never read.
- Only a device in Discord's list gets anything: the channel, who is in it and who speaks, and the channels it may join, under ids
  that the PC makes up. What you switch off (mic and sound, joining and leaving, who is in the channel) is not sent and is
  refused when a device asks for it. The mic and sound settings (levels, push to talk) and a person's volume or mute for
  this PC only are asked under the same rights: a device sends the person's id from the channel the PC is in, never Discord's, and
  a stranger's id is refused. A mention gives one line; the words of a message are in it only when you switch that on, at most
  60 characters.

- The pictures of the people in your channel come from Discord's picture server (`cdn.discordapp.com`), only while a device that may
  see who is there, or the window, shows the tile. No account, code or token goes along. Each picture is drawn anew as a 96 by 96
  PNG and kept in the owner-only folder `discord-pictures` of the data folder (at most 300; **Disconnect** deletes the folder). A
  device gets it under an id of the PC's own, never Discord's id, hash or address.

#### A deck that follows a program

While a deck follows a program, the PC asks once a second which window is in front: KWin on KDE Plasma, Windows itself on
Windows. A device is told only which deck goes with it and the program's name as the list of programs has it, and only when a
deck follows that program. No window title is sent, and nothing of it is stored or logged.

#### A deck as a file

A `.deck` file is data that may be hostile. It is read up to 1 MB, checked like `macros.toml`, and reading it runs, opens and
fetches nothing. The window shows what every button would do before the deck is added. **No button of it runs until you
allow it on the PC;** what the file itself says about that is ignored. When a deck is saved, the variables of its scripts and
programs (`env`), devices and sign-ins are left out. Commands and scripts are written whole.

#### Google Calendar, by its secret address

The calendar is read from the private address Google Calendar gives for the person's calendar. That address is a password:
anyone who has it can read the calendar. It is kept in its own file, `calendar-address`, in the data folder, owner-only on
Unix (written as the connections file is); Windows relies on the user-profile ACL, as the rest of the data folder does. It
is never in `connections.toml`, a log, an error text, a message to a device, a sentence of the window, or a `Debug` output:
the address type has no `Display` and its `Debug` hides it, and every error of the client is replaced by one of a few words,
because the client's own text carries the address in its URL. Disconnect deletes the file.

- A pasted address must be `https://` (`webcal://` is read as `https://`), at most 2000 characters, and carry no user or
  password. Plain `http://` is refused; only the tests reach a server on `127.0.0.1` over plain `http`.
- A read is one GET, with 15 seconds for the whole call, at most every 10 minutes, and only while the connection is on and
  a device in its list watches the alerts. It asks again only for a change (`ETag` and `If-Modified-Since` are sent back).
  At most 5 MB of the reply is read; a reply that does not begin as a calendar is "not a calendar" and is not kept. A
  redirect is followed only to the same host and scheme, up to three times; anything else is "the address does not open a
  calendar".
- The window says one of a few sentences: no address, connected (with the meetings next), the address does not open a
  calendar (not found, forbidden, not a calendar), no internet, Google asks to wait, or could not be read. A failed read
  keeps the meetings read last. The window learns only whether there is an address, never the address.
- The reader takes the fields it needs: the start, the end, the title (`SUMMARY`), the identifier, the repeats and the
  changes of a single date, the cancelled and the free (transparent) meetings. It does not keep, log or send the
  description, the place, the guests, or the attachments. A device gets one line for each meeting that is soon: the source,
  `soon`, the title (or `Busy`) and the start; nothing else.
- Nothing is changed in the calendar. The address is only read.

#### GitHub through `gh`

GitHub is read through the tool `gh`, which keeps the person's sign-in. DrawerDeck never reads, stores or sends the token,
and never runs `gh auth token` or any command that shows a token. The tool is looked for on the PATH of this PC; a file
that cannot be run is not the tool.

- `gh` runs with an argument list and no shell, in a cleaned environment: the PC's paths and the variables a program needs
  are passed on, and everything else, including the AppImage's variables, is left out. `GH_PROMPT_DISABLED=1`,
  `NO_COLOR=1` and `GH_NO_UPDATE_NOTIFIER=1` are set; `BROWSER` is set to a program that does nothing (`true` on Linux;
  not checked on Windows). A call has 20 seconds, and its output is kept to 256 KB; a call that runs out or grows too large
  is killed.
- Nothing of `gh`'s output goes into a log, an alert, an error text or a message to a device. Its text is only sorted into
  one of a few states (no tool, not signed in, signed in as a login, asks too often, no internet, failed), and each state has
  a short sentence that says what to do.
- Sign-in runs `gh auth login --hostname github.com --git-protocol https --web --skip-ssh-key`. The one-time code that `gh`
  prints is shown in the window with the address `https://github.com/login/device`; the Enter `gh` waits for is sent by
  DrawerDeck. The sign-in ends when `gh` ends, after 15 minutes, or on Cancel, which kills it. Sign-out is not DrawerDeck's:
  the window says to run `gh auth logout`, because other programs use the same sign-in.
- The question is asked at most every 3 minutes, and only while the GitHub connection is on and a device in its list watches
  the alerts. It reads my reviews, my open pull requests with the state of their checks, and the unread notifications, of
  which only mentions are kept. Nothing is changed at GitHub.
- A project list, if chosen, is `owner/name`; a name that is not that shape is refused.

The host asks for a fixed list of columns and fields and keeps nothing on disk. It does not open the files under
`~/.claude` or OpenCode's `service.json`, which holds a password, and it never starts OpenCode's service. Titles are not
logged.

#### Answering an AI chat from a device

Off at first, and a right of its own for each device (`SCOPE_CHATS_ANSWER`), which needs the AI chats right as well. A device
added later has neither. It is one right for every AI program that is on: "Can answer" beside the device, under Connections. The
first device asks once and says what the devices then see. As long as one device has the right, the answering switch of each
program that is on (Claude Code, OpenCode) is on; it goes off with the last right, with the device that had it, and with its
program. The window changes these switches only after such a press, never at its start or by showing the page: a program that is
on without its switch says "Your devices can't answer it yet" and waits for **Turn on**. Silence never allows anything: no device with the right has the page open, the time of 60 seconds is
over, the connection of Claude Code's hook is closed (it was answered on the PC), the app closes, a request is malformed, or
the worker fails. A waiting ask also ends in silence at once when no device that was shown it still holds both rights, and
when no device with both rights has watched the asks for three seconds (a page that reloads within them gets the ask back).
Each of these ends in an empty answer, and Claude Code then asks on the PC as it always does.

- **What reaches the chosen devices:** the program's name, the chat's title (only when the PC knows that chat), the project
  folder's name only, the whole command with Claude's own one-line description; a file change, its lines and a note of what
  it does beyond them (a replace of every match, a whole write); the tool's whole input as readable lines, indented so that a
  value cannot pretend to be another field; or the questions with their choices. A change or a command that cannot be shown
  whole can only be denied.
- **What never reaches a device:** the permission suggestions Claude Code offers for a lasting permission, the other fields of
  the request, the session's transcript and earlier text, the settings, the output of a command, and the secret of the hook.
  A command longer than 16 KB is not shortened: the device gets "Too long to show. Answer on the PC." and can only deny.
- **Answers:** an allow comes only from a device that was shown the ask and holds both rights when it answers, and only for an
  ask that fits it. The PC checks each answer again and takes it once. An answer is written back as allow, deny, or the answers
  to the questions asked, never as a lasting permission and never as an interrupt. The PC's own text is written as it is.
- **The local listener:** on 127.0.0.1 only, on a port kept in the data folder. It answers one path, by POST. A request needs
  the secret of 32 random bytes in its header (compared in constant time, new at every switching on), no `Origin` header, and
  the listener's own `Host`. A body is at most 1 MB, and at most 16 requests run at once. The listener runs only while the
  switch is on.
- **Claude Code's settings file:** one entry is added to `hooks.PermissionRequest` when the switch is on, and only that entry is
  taken out when it is off. The file is edited by the spans of its members, so everything else stays as it was, byte for byte;
  an entry that holds our hook and another one loses only ours. Before anything is written, the edited text is parsed and checked:
  it must hold exactly our entry (none when off) and otherwise equal the file it came from, or nothing is written and the switch
  is refused. A copy of the file as it is without our entry is made beside it at every switching on, written beside and moved
  over, owner-only. A file that is not a JSON object, or whose hooks have an unexpected form, is refused and not touched. A
  symbolic link is followed and stays a link. A file changed meanwhile is read again. A setting that turns off all hooks, or a
  managed settings file, is said in the window. A tested run of two thousand made-up settings files (nested, odd spacing, CRLF,
  unicode, escaped quotes, other hooks) switches on and off and gives back the same bytes. The one exception: an empty
  `PermissionRequest` list or an empty `hooks` object that the file already had is taken away by the switch off, as the check
  counts it equal.
- **After a restart** the switch stands as the settings file has it: our entry there is the truth. The listener starts on the
  port and with the secret of that entry, without writing the file again; if that port is taken, a new entry is written, as
  when switching on. Switches run one at a time, in the order asked. **The app's quitting does not remove the entry:** Claude
  Code then gets nothing from the port, reports a hook that cannot be reached without blocking, and asks on the PC as usual.
  Only the switch off takes the entry out.
- **Nothing of an ask is logged, written to a file, or shown by `Debug`.** The window shows the last five answers from memory
  only: what was done, the device, the time and the first line.

**Show me on the PC** (`ShowOnPc`): a device that sees the chats and may not answer can ask the PC's window to open at Connections,
with the program that waits open and a frame around the device's own "Can answer". It changes nothing: the switch is pressed on
the PC, by a person. A device gets this once in 3 seconds; the host without a window answers with an error.

#### Answering an OpenCode chat from a device

Its own switch, `[asks] opencode` in the config file, off at first. The window sets it with "Can answer", as above; a device
added later does not get the right. Nothing is written into OpenCode's files. The PC asks OpenCode
only for the working chats' folders (at most three, the two lists of each side by side), and only while a device with both
rights watches and after `opencode service status` says the service runs; the service is never started by the PC. The
folder is sent to OpenCode only; a device gets the folder's name, never its path; a helper's ask is shown on the chat without a parent, followed through
`parent_id` (at most ten steps). Ids are used in a path only when they are letters, digits, `_` and `-`.

- **What a device gets:** the same as for Claude Code. A shell request with its whole command, read from the message's tool
  entry, which must be a shell's; a command with other input (a working folder, a timeout), a message of more than one line or not text, or
  metadata, is shown as the whole input; a single-line message follows the description. A change is shown as its lines only when the patch is one file's, whole, and
  its header is a known one; a patch that OpenCode cut, a rename, a mode change, a file that is not the one named, and any
  request with a field OpenCode does not have can only be denied. Any other action shows its resources, message and metadata
  whole, as readable lines. A question is shown with its choices only; a field that is a choice with a condition, hidden,
  or with a limit leaves the form to the PC.
- **Answers:** an allow is sent as `once`, never `always`; a deny as `reject`. Before an answer goes out, the request is read
  again from OpenCode and must be the very same ask (its id, action, resources, whole command, and the question's fields
  and choices); otherwise nothing is sent and the device is told the ask is gone. An answer is taken once, while it is being
  sent another one finds the ask gone, and a failed command is reported and not sent again by the PC. An answer of one's own
  is never sent. The chosen answers of a question stand in the arguments of the `opencode` command for a moment: they are
  the program's own option values, never a text typed on the device; there is no other way to hand them over without
  reading the service's password. The arguments hold nothing else of the person.
- **The bell:** one `event.subscribe` process, which says only that something changed; the lists are the truth. It is started
  only while a device with both rights watches, the switch is on, and a chat works (read from the chats' database; nothing
  is started to look). The service's status is asked at most once a minute, and only before a bell starts. Passes of the
  lists come at most once a second, on each event block that has an event or data line; a comment is no pass. After a bell
  that ended early the next start waits 5, 10, 20, then 60 seconds, and 5 again after a bell that ran for a minute. The bell
  ends with the last watcher, the switch, the last working chat (the list was read and none works; a database that cannot be
  read changes nothing), or the app; its process and what it started are ended together, as the macros end theirs. On Windows
  it runs with no console window. A chat read (the program that lists a chat's state) ends its whole tree when its time is
  over, so a child that is started later never writes its answer. Silence, a lost connection, an ask that is answered on the
  PC, or a list that cannot
  be read never allows anything.
- **The second look:** the request is read again directly before the reply, and the device's rights and the switch are
  checked again at that same moment; with a change, nothing is sent. The reply has 8 seconds. A reply that fails or is cut off is
  looked up once: when the request is no longer listed, the answer counts as given elsewhere; otherwise the ask keeps waiting.

### Levels and outputs

A wheel or a slider sets the sound of the PC, of the mic or of one program, or the brightness of the screen; one of a few
chooses the output. A device can only turn the buttons that the PC's owner made, with `SCOPE_MACROS_RUN`. Names of
programs, sinks, ports and screens stay on the PC and are not logged. Tools are run with an argument array. The
brightness never goes below 5 %. Choosing an output changes the PC's default output and nothing else: no stream is moved,
because the sound server would tie that program to the output for good.

### Keys for one program

A keys button can be for one program. The host brings that program's window to the front, and presses the keys only
after the desktop has said that a window of this program is in front. If that is not proven within a second, nothing is
pressed. One press runs at a time, and a held button keeps its turn until it is let go. The window from before comes
back afterward, unless the person has gone to another window. Between the last look and the key press the focus can
still change, for a few milliseconds.

On KDE the host asks KWin with short scripts of its own. A script holds only a random word, the host's own bus name and
window ids that were checked for their form. It lies in the temp directory in an owner-only file, which is removed after
the question, also after a failure. An answer counts only when it comes from KWin's connection and carries the word of
the question. Window titles are not read.

### The mic of one program

A mic button can be for one program. Only what this program records is muted, never the mic itself and never another
program. The sound server remembers a muted recording and would start the program's next one muted. So the host unmutes
what it muted when it quits, and clears that memory with a recording of the PC's own output that lasts about a quarter
of a second and is thrown away. The mic is not opened for it. What is still owed is kept in `program-mics.json` in the
data directory, owner-only: it holds the names under which the sound server knows the program. After a crash it is made
good at the next start.

### Network, speed test and On air

- **The answer time** of the internet is a connection opened to one of three addresses (`ANSWER_ADDRESSES`: 1.1.1.1 and 1.0.0.1 of Cloudflare, 8.8.8.8 of Google; all port 443) every
  ten seconds, and only while a device watches `STREAM_NETWORK` (the network box) or an Internet tile is shown. The address that answered last is asked first; the others only when it does not answer. Nothing is sent over it and
  the connection is closed at once. Two checks in a row in which no address answers mean no internet.
- **The speed test** talks to one test server (`SPEED_SERVER`, `speed.cloudflare.com`) and only after a person presses Start:
  downloads and uploads of at most 8 seconds each, or 1 GB down and 500 MB up (80 MB and 20 MB on a metered connection), several streams side by side. Redirects are not
  followed, no cookies are kept, the client name is generic, and what is received is counted and dropped. An upload part is
  held in memory while it is sent (1 MB). Stop, the last watching device leaving, or a limit ends it at once.
- The speed test keeps its last three results in `speed-tests.json` in the data folder: the time and the three numbers, nothing
  of the connection, its address or the name of a Wi-Fi network. Whether the connection is metered is read from NetworkManager
  on Linux; the PC says nothing when it does not know.
- **On air** reads the names of the programs that use the mic or a camera, with the time they were first seen, and whether the
  mic is muted. On Linux that is the sound server's recordings, the camera users in `/proc`; on Windows the sessions of the mic
  and the `ConsentStore\webcam` keys, read with `reg query` and no window. The app's own microphone is never listed. No sound,
  picture or window title leaves the PC. It is read only while a device watches, at most every two seconds.
- Muting the mic from a device (`MuteMic`) needs `SCOPE_MACROS_RUN` and does what the mic button does; nothing else changes.

### How loud the mic is

A mic button of the PC's own mic can show how loud it is (`STREAM_MIC_LEVEL`, `SCOPE_MACROS_READ`). For that the host opens
the PC's default mic itself, so the PC may show its sign that a program uses the mic. It is open only while all of this is
true: a connected device watches the level (the page does so only while it shows a deck with such a button), a button that
shows it exists, and the mic is not muted. It is closed when one of them ends, when the connection ends and when the app
quits. A Bluetooth mic is opened only while another program records from it, because opening it makes the headset sound worse.

Of the sound only the loudest sample of each tenth of a second is looked at, in memory, and turned into one number from 0 to
1. The sound itself is never kept, written, logged or sent; a device gets the number only. The number says that there is
sound in the room and when, so it goes only to paired devices that may read the buttons. On Linux `parec` reads the mic as
an argument list, on Windows Core Audio. With `--dev` a pretended voice is used and no mic is opened.

### Hold to talk (the mic from a device)

A `talk` button opens the PC's microphone while a finger holds it, or mutes it (`while_held = "muted"`), and puts it
back when the finger goes (`HoldKeys` and `ReleaseKeys`, `SCOPE_MACROS_RUN`, as pressing a button). This is the first
way a device changes the microphone, so the closing rules are strict: whatever ends a hold closes the mic. That is a
release, the connection's end (also a cut in the middle of a hold), 5 seconds without a sign from the device, 5 minutes
with the finger on it (a kept mic, slide up while held, has no such limit), the device's right taken, the button deleted
or changed, and its program quitting. A kept mic follows the same rules otherwise, and a tap on it closes it. When the
app ends, every held or kept mic is muted before it stops. Every talk button on one mic counts together: the mic stays
open until the last hold on it lets go, from any device.
The mic is set with the same probes as a mic button and read back: when that fails the state says unknown and nothing
is claimed. The host never logs which device held the button or when. The device sees the mic's state only, and a
connection that ends with the mic open says so in `closed_by_link`. The PC's own mic is the one used; with `--dev` the
pretended mic is used.

## Website logos

A button of a website takes the website's logo. The window asks that website, and only the button's own address, when
the preview of a button being made shows its logo; when a website is chosen for a stored button in its column, or a
made button is saved with the app's own picture; or when **Use its logo** is pressed. Each website is asked once while
the window runs, and **Use its logo** asks again. Phones never ask a website.

The request is made by the window, with the rules of `crates/host/src/macros/icons.rs`: only http and https; 10 seconds
in all; at most 3 redirects; the page is read up to 256 KiB and a picture up to 64 KiB; at most 4 pictures are tried (the
icon links of the page, then `/favicon.ico`); the type comes from the first bytes (PNG, JPEG, GIF, WebP or ICO; an SVG is
drawn only on Linux); no cookies; the `User-Agent` is DrawerDeck and its version. Addresses of the own network and of
loopback are refused, for redirects and icon links too, unless the button's own address is one of them. A name that only
resolves to such an address is not caught by this check.

The picture is made into a PNG and stored on the PC with the button. A device gets only that PNG, through `GetMacroIcon`,
which needs `SCOPE_MACROS_READ`. Logos of programs are read from this PC's program files; no request leaves the PC for them.
The picture library that DrawerDeck carries is sent to a device as a small file from the PC (`/pictures/<name>.svg`).

## Open buttons

A button of `kind = "open"` opens one file or folder that the person chose at the PC, by its absolute path and with
the file's own folder as working folder: as a double click does, or quietly (no window, the time limit and the 8 KiB
output tail of scripts). No command line is put together from text: it is an argv, or, on Windows, `ShellExecuteW`
with no verb and no arguments. The path is never sent to a device and never logged. A device can only press the
button; it can never name a file. A deck file from somebody else brings such a button switched off, and a path to
another computer in it is not looked at.

## Script macros

A script macro (`kind = "script"`) is code that the PC owner wrote, so it is treated like a command macro
with more steps. The points that matter:

- **Who writes scripts.** Only the PC owner, in Your Decks in the desktop window or in `macros.toml`.
  Phones cannot create, edit or read a script. The `Macro` metadata sent to phones has no script text and no
  interpreter.
- **Who can run them.** Any paired device with `SCOPE_MACROS_RUN`. A phone with that scope can run every
  script macro, and the scripts are the owner's own code. The trust boundary is the same as for command
  macros, and the owner should give the macro run scope only to devices they trust.
- **Console.** A script's output is read by the app and never shown. It runs in a session of its own on Unix and,
  on Windows, with no console window (`CREATE_NO_WINDOW`), in a process group of its own. A script's tree is ended
  with it.
- **Interpreters.** `sh`, `bash`, `python` (`python3` on Linux), `powershell` (`pwsh` on Linux) are offered
  where they are installed. `cmd` and `autohotkey` are Windows only. The run is the interpreter's argv with the script
  file as an argument, and no shell in between. A missing interpreter fails the run with "Interpreter not found on this PC".
- **Temp file.** The script is written with create-new (it never overwrites a file) to
  `<temp dir>/<run id>.<extension>`. On Unix the file is owner-only (`0600`). On Windows it lives in the
  per-user temp directory and relies on that directory's permissions, as the rest of the prototype does. The
  file is removed when the run ends, including after a failed write. If the host process is killed during a
  run, the file can stay in the temp directory until the system clears it.
- **Limits and stopping.** A script has no time limit unless its button has `timeout_secs`. A person ends a
  running script with **Stop** in the window or by holding its button on a device that may press it
  (`StopMacro`, `SCOPE_MACROS_RUN`); a written limit ends it the same way. The script and what it started that
  has no window of its own get `SIGTERM`, and `SIGKILL` three seconds later (on Windows they are ended at
  once). On Linux a script runs in a session of its own. Left alone are: everything in another session, and
  every program connected to the display server (Wayland or X11, asked of the kernel), with what it started.
  A process whose open files cannot be seen is left alone too. Quitting DrawerDeck ends the script's own
  process only. A program the script opened may go on printing into the pipe it was given: a `cat` of its own
  reads it, and ends when nobody prints any more. The
  last 8 KiB of what it printed is kept. No extra environment variables are added. The script text is capped
  at 16384 bytes.
- **Logs.** The host logs the macro id, kind, run id, state and exit code. It does not log the script text, the
  file path or the output. The output tail, up to 8 KiB, stays on the PC for the window's "What it said":
  the run list that phones receive has it empty.
- **The desktop Test button.** **Test on this PC** in the editor runs a saved, unchanged script on this PC
  without the phone's confirmation step. Only someone at the PC can press it.

The reason for the hotkey row is the trust boundary. Only the chords written in `macros.toml` exist. The
phone can only trigger those macros, so it does not need the input scope to press a chord the owner
already defined. The owner who writes `macros.toml` should treat each hotkey macro as an action that
any paired phone with the macro run scope can take.

## Browser clients

The same port serves the browser version of the phone pages (see [setup.md](setup.md#use-drawerdeck-in-a-browser)).
A browser is a second client kind, with these rules on top of the phone rules:

- **Trust model.** The browser cannot pin the PC's certificate, so it warns once about the
  self-signed certificate. The PC's identity is therefore not checked by the browser. The operator
  approval is what stops an unknown browser: the PC window says that a browser asks to pair and that
  browsers cannot check the PC's identity. Approve only a link you just opened from this PC.
- **Token.** The browser link carries the single-use pairing token in the URL fragment. Browsers do
  not send the fragment to the server, so the token only reaches the page's own script. The token is
  single-use and expires, the same as the phone pairing code. Constant-time comparison applies as for phones.
- **Origin.** A WebSocket upgrade that has an `Origin` header comes from a browser and is refused
  with 403 unless the header is `https://<Host header>`. Native clients send no `Origin` and are not
  affected. A cross-site page cannot open the socket.
- **Headers.** Static responses send a Content Security Policy that allows only same-origin scripts,
  styles and fonts and WebSocket connections to the same host, `frame-ancestors 'none'`, `no-referrer`,
  `no-store`, and `nosniff`. The Permissions-Policy allows the camera only for this page (`camera=(self)`, for scanning the pairing code) and no microphone or location. The web client has no external requests, no analytics and no CDN.
- **`web.enabled`.** The `[web]` section of the config (default on). Turning it off gives browsers
  an "off" page for static files and a 503 for upgrades, before any pairing request is read. Phone
  apps are not affected. The same switch is in Settings on the PC window.
- **What the browser stores.** The paired identity (never the key) is
  kept in the browser's local storage. The device key is an ECDSA P-256 key pair generated by the
  browser with `extractable: false` and kept in IndexedDB, so page script cannot read the private key
  as bytes. Forget this PC clears the identity and the key in that browser only. The PC keeps the
  device record until it is removed on the PC.
- **Credentials and typed text.** The same rules as the native phone protocol apply: provider credentials, typed text
  and macro output are never sent to the page beyond what the page's pages show, and are not logged by the host.

Limits: a browser keeps whatever the page script can read, so anyone who can run script in that
browser origin can use a paired browser session. Use a browser profile you trust. The web client is
verified in headless Chromium only (see [smoke-test.md](smoke-test.md)).

## Update checks and trust

- The PC app asks `api.github.com` for the latest release at most once every 24 hours on its own
  (the timestamp lives in `update.json` in the data folder); a manual check ignores that limit.
- Only https requests to `api.github.com`, `github.com`, `objects.githubusercontent.com` and
  `release-assets.githubusercontent.com` are made, and redirects are followed only to those hosts.
- A download is trusted only when `SHA256SUMS` verifies against `SHA256SUMS.sig` with the public
  key embedded in the app (`crates/host/src/update_key.pem`, ECDSA P-256 SHA-256, DER or raw). The
  file's SHA-256 must appear in that signed list. Nothing is replaced or run before both checks pass.
- Size caps: 64 KiB for `SHA256SUMS`, 200 MiB for an asset. The file is written to a temp file in the
  same folder, synced, then renamed over the target; an existing file keeps its mode.
- Nothing installs without a click. The public key in the app is the project's own; a build that
  carries the placeholder key instead refuses every download.
- Besides `SHA256SUMS` and its signature, only the asset this install needs is fetched: the AppImage
  on Linux AppImage, the setup program on Windows, and the tarball on other Linux installs and
  development runs. Nothing is run by the download.
- Before a verified file is used it is checked again. The name must match the expected asset, and the
  bytes must still hash to the value from the signed list.
- Linux AppImage: the file is copied beside the running AppImage under a temporary name, hashed again,
  made executable, then renamed over the AppImage in one step. The previous file is kept as
  `<name>.previous`, one backup that the next update overwrites. If any step fails the current file is
  left as it was.
- Windows: the setup program runs only after the second click (**Run installer**). DrawerDeck closes
  first. The signature was checked at download time; the hash is checked again before the run.
- Linux packages and tarballs are only saved to `<data folder>/updates`. DrawerDeck does not install
  them.
- Update errors are plain sentences with no URLs, paths or tokens. Tokens and full URLs with query
  strings are never logged.

## Known limitations

- **No remote access or VPN built in.** Phone and PC control traffic is LAN-only with no
  relay or account service; do not port-forward TCP 47653 to the internet. The PC host still
  makes outbound requests to the configured Claude/OpenCode APIs, to GitHub, Google Calendar and
  Discord when you switch them on, and for the network box and the speed test (and runs the optional local
  `agy` and `codex` CLIs); see the sections above. Use a
  VPN such as WireGuard or Tailscale later if remote access is needed. Bind `0.0.0.0:47653`
  only on networks you trust (Windows Firewall should allow only the Private profile).
- **Device removal is in the desktop window only.** The terminal host has no remove command. Edit
  `devices.json` with the host stopped, as described above. Phone Forget leaves the host record
  intact.
- **Little per-device scope editing** after pairing: the window changes who sees the AI chats, who may answer them, and
  the power buttons for all devices. The other scopes are granted at pairing time and stored in `devices.json`.
- **A device that leaves gets no card, or loses its card.** A request waits in line behind the
  one on the PC, one at a time, and the two minutes start when its card shows; on Linux they do not
  count time the PC is asleep. While it waits in line or on the card, a device that closes or sends
  anything but a ping or pong is dropped: its card goes within about half a second, and nothing is
  stored or used up. A wrong, used or expired code is refused at once, and checked again at the
  device's turn. A phone whose Wi-Fi dropped without a word still looks open until its request
  ends.
- **Windows protection relies on user-profile ACLs.** DPAPI/CNG protection for the host key
  and Authenticode code signing are future hardening, not present. `dist/windows/DrawerDeck.exe`
  and `dist/windows/DrawerDeck-Setup.exe` are cross-built and unsigned.
- **Linux input helper.** The Allow button on the permission notice grants the active local user access to
  `/dev/uinput` through `pkexec`. See [the Linux input helper](#linux-input-helper-pkexec). The
  tarball installer does not install the udev rule, so tarball users rely on the notice's Allow button or the
  manual steps.
- **Discovery is public on the LAN.** Anyone on the same network can read the advertised host name,
  host id, port and LAN IPv4 addresses. See [Discovery (mDNS)](#discovery-mdns).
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
- **Held mouse buttons are released when a connection is lost, with limits.** The host releases
  what a connection pressed when that connection ends, or after 5 seconds with no message from it
  while a button is held (the page sends a 0,0 `PointerMove` every second). A button that another
  connection also holds stays down. The command-line host does not handle Ctrl+C or signals, so
  stopping it that way releases nothing; on Windows the button can stay down until clicked.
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
- **What the automated tests do not cover.** Windows Firewall, `SendInput`, LHM, real sensors, `/dev/uinput` devices,
  phone and tablet browsers (camera, touch, home screen) and the providers' real endpoints need real systems. They are
  checked by hand before a release, with the [release checklist](smoke-test.md). In the automated suite they are
  replaced by fakes and fixtures.

## Release and supply chain

Releases are built by the GitHub workflows in `.github/workflows/`. Every action they use is pinned to
a full commit SHA, with the tag in a comment, so a moved tag cannot change the code that runs. Dependabot
proposes newer pins weekly. A CI job runs `cargo audit` against `Cargo.lock` and fails on known
vulnerabilities. The update signing key signs `SHA256SUMS`. Its private half lives only in the
protected `release` environment secret and in the owner's password manager. The publish step waits for
a required reviewer, and a tag must point at a commit on `main`. See [releasing.md](releasing.md).
