# Deck manual smoke-test checklist (real hardware)

**Status: IN PROGRESS.** Host/Android JVM tests, the debug APK build, and the host Windows GNU
target type-check with mingw (`x86_64-w64-mingw32-gcc` 16.2.0, run by `scripts/check.sh`) are
verified. An initial physical-device USB smoke baseline passed on 2026-12-19 with a OnePlus
CPH2649 (Android 16, SDK 36) and Linux `deck-host --dev` over `adb reverse`: install/cold
launch, paste-link pairing + host approval, notification prompt, paired Usage/System/Macros/
Touchpad/Keyboard/Pages rendering, foreground service, one dev macro run, and Forget/unpair.
There was no Windows hardware, no real provider credentials/endpoints, and no
LibreHardwareMonitor installation for that run. The checklist boxes below remain unchecked
unless you verify each item yourself (camera QR scanning, same-LAN pairing, real input effect
on a PC, reconnect, rotation/large fonts, native Windows MSVC build/run, real providers/LHM,
and security negatives are still pending). The one-click desktop app (`crates/desktop`) builds
on Linux and cross-builds to a Windows GUI-subsystem PE here; its Linux release window was
smoke-launched on this KDE Wayland session (temporary data dirs and loopback ports only), while
Windows desktop runtime and real-phone pairing through the window's Approve/Deny card remain
unverified — use section 17 for those checks. Record date, OS/phone versions, build hash, and
any failures beside the checklist when you run it.

Use a build from the current commit (`scripts/check.sh` passes; note APK path/size/SHA-256
from its output).

## 1. Windows host build and startup

- [ ] `cargo build -p deck-host --release` succeeds on Windows with MSVC Build Tools; binary
      exists at `target\release\deck-host.exe`.
- [ ] `.\target\release\deck-host.exe --help` shows the documented flags
      (`--data-dir`, `--config`, `--macros`, `--bind`, `--dev`, `--advertise`).
- [ ] First real-mode run creates `%LOCALAPPDATA%\deck\config.toml`, `macros.toml`,
      `identity\host.json`, and prints the pairing panel: host id/name, `Mode` =
      `Live — real providers and PC sensors`, `SHA-256 fingerprint`, addresses, data
      dir/config/macros paths, `PAIR A PHONE` steps, reprint timing, terminal QR, and
      `Pairing link: deck://pair?...`.
- [ ] Second run reuses the same `host_id`/fingerprint and does not overwrite config/macros.
- [ ] `--dev --data-dir .deck-dev --bind 127.0.0.1:47653` runs with `Mode` =
      `Development — simulated usage, sensors, and input`, creates the two dev sample
      macros, and shows clearly labeled simulated usage/system. The panel lists only
      `127.0.0.1:47653` (no discovered LAN/Docker addresses) and warns that a real phone
      requires `--bind 0.0.0.0:47653` (`--advertise` only adds another address).
- [ ] Adding `--advertise 192.0.2.10:47653` to that loopback `--dev` run lists both
      `192.0.2.10:47653` and `127.0.0.1:47653` and still shows the loopback warning
      (advertising does not change what the listener can accept).
- [ ] Ctrl+C stops the host cleanly.
- [ ] `RUST_LOG=info` stderr logs contain no tokens, credentials, typed text, or macro
      output.

## 2. Firewall and LAN reachability

- [ ] Windows Firewall has an inbound TCP 47653 rule for the **Private** profile only (no
      Public rule, no router port-forwarding).
- [ ] Phone and PC are on the same LAN/Wi-Fi; client isolation is off.
- [ ] Pairing panel `Addresses` lines list an address the phone can reach (or use
      `--advertise <pc-lan-ip>:47653` / `host.advertised_addrs`).
- [ ] Loopback binding `127.0.0.1:47653` is reachable from an emulator/local test only, not
      from a physical phone (expected failure).

## 3. Real providers and manual refresh

- [ ] Claude: after Claude Code login, Usage shows real 5-hour/Weekly (and any
      `seven_day_*`) windows with reset times; after a poll or **Refresh** the update time and
      data change. Expired login shows `Sign in needed` with the refresh instruction, and
      refreshing Claude Code login recovers on the next poll/Refresh.
- [ ] OpenCode Go: after signing in to OpenCode Go on the PC, the host reads the active
      `opencode-go` credential read-only from OpenCode's local store, and Usage shows
      rolling/weekly/monthly windows and plan if present. If an env key is set
      (`OPENCODE_API_KEY` or configured `api_key_env`, new terminal after `setx`), it
      overrides the stored key. Missing/unusable or rejected key shows `Sign in needed` with
      guidance and no key text. For custom OpenCode installs, confirm
      `usage.opencode.credentials_db` points at the credentials database.
- [ ] Antigravity: with CLI 1.5.22+ and a quota-supporting login, `agy usage --json` works
      and the Usage page shows the groups/windows and reset times. API-key-only login does
      not supply quotas (expected error/unavailable state), and a missing `agy` shows
      `Unavailable` with install guidance.
- [ ] Manual **Refresh** per provider updates state; tapping again immediately is rejected
      with the rate-limit notice (5 s cooldown). **Refresh all** behaves as expected.
- [ ] Stop/disable a provider or simulate failure (for example temporarily unset the key):
      previous windows stay visible marked `Stale`, not empty or fabricated.
- [ ] Host restart reloads cached usage as `Stale` and then refreshes (`cache\usage.bin`).

## 4. Hardware sensors (Linux native; Windows optional LibreHardwareMonitor)

- [ ] `--dev` shows simulated CPU/GPU temp values; live mode reads real sensors and never
      mixes in mock readings.
- [ ] **Linux:** in live mode (`deck-host` without `--dev`), System shows real CPU temp from
      `/sys/class/hwmon` (for example `CPU Tctl`), GPU temp (`GPU edge` from `amdgpu` or
      `GPU Core` from `nvidia-smi`), storage temps (`NVMe Composite`/`NVMe Sensor 1`), and
      fans (`CPU fan`/`GPU fan`, including a real 0 RPM reading) in the grouped hardware
      list; no root is required.
- [ ] **Linux:** with `nvidia-smi` installed, the GPU tile shows GPU utilization (and
      memory when present) plus `GPU Core` temp; when `nvidia-smi` is missing or fails,
      NVIDIA fields are simply omitted and the rest of the System page still updates.
- [ ] **Linux:** on a machine with no readable sysfs sensors, live mode honestly shows the
      no-sensor state ("No temperature or fan sensors reported." / "No sensor").
- [ ] **Windows:** run LibreHardwareMonitor (admin if required for motherboard/CPU sensors)
      with Remote Web Server enabled; `http://127.0.0.1:8085/data.json` loads in a PC
      browser.
- [ ] With `system.lhm_url = "http://127.0.0.1:8085/data.json"`, System shows temperature
      (°C), fan (RPM), and other supported sensors (W, %, V, MHz); no `N/A`/disabled entries
      appear as sensors.
- [ ] Without LHM running (or with `lhm_url` unset), base CPU/memory/network/disk/uptime
      still update; on platforms without native sensors (for example macOS) sensors are
      honestly empty ("No temperature or fan sensors reported."), and on Linux hwmon
      sensors still appear.

## 5. Macros on Windows

- [ ] Add harmless test macros to `macros.toml` (or use examples): success (`cmd /C echo
      hello`), confirm-required (`confirm = true`), failure (`cmd /C exit 3`), timeout
      (long-running command with short `timeout_secs` that spawns a child), busy (long macro
      tapped again while running), and output (more than 8 KiB stdout/stderr).
- [ ] Success shows `Succeeded`, exit 0, duration, and output tail.
- [ ] Confirm macro shows a confirmation dialog; cancel sends nothing; confirm runs with the
      flag and succeeds. A custom/forged client without `confirm_acknowledged` receives
      `CONFIRM_REQUIRED` (covered by host tests; verify phone behavior is only UX).
- [ ] Failure shows `Failed` with exit code 3 and combined stdout/stderr tail.
- [ ] Timeout shows `Timed out` after the configured timeout and leaves no orphaned child
      process (`tasklist` check; Windows `taskkill /T /F`).
- [ ] Duplicate run while active is rejected/disabled (`BUSY`); concurrent runs beyond 4 are
      rejected if tested with multiple macros.
- [ ] Output tail is truncated to the last 8 KiB and contains the ending marker.
- [ ] Macro metadata on the phone contains labels/colors/icons/groups, never command/args/
      cwd/env; logs do not include macro output.
- [ ] Edit `macros.toml`, restart host, confirm catalog updates; invalid TOML/duplicate id/
      bad color fails startup with a clear error.

## 6. Phone pairing: QR, paste, approval/denial

- [ ] Fresh install opens the pairing screen with **Scan QR on PC** and **Paste pairing link**.
- [ ] Tapping **Scan QR on PC** opens the in-app **Allow camera** screen; tapping **Allow
      camera** triggers the system permission prompt. Denying shows the denied/permission
      flow with manual-entry and "Allow camera" retry; granting opens the camera preview.
- [ ] Scanning the terminal QR pairs successfully; an unrelated QR shows an invalid-code
      error and does not send a request.
- [ ] Pasting the raw `deck://pair?...` link works; malformed/unknown-version/missing-field/
      bad-address/bad-pin links are rejected.
- [ ] After scanning/pasting, phone shows "Waiting for approval on your PC..." (host sent
      `PairPending`), and host terminal shows a `PAIRING REQUEST` block with device name,
      remote address, requested access in plain names, the trust reminder ("Only approve
      if you just scanned or pasted a pairing code from this PC."), and
      `Approve this phone? [y/N]`.
- [ ] Answering `n`/Enter denies: phone shows "Denied on host", nothing is saved on phone,
      and `devices.json` is unchanged.
- [ ] Letting a QR expire/rotate, then using the old link: host rejects with the generic
      "Pairing code invalid or expired"; phone shows failure; a fresh QR succeeds. Confirm
      the terminal reprints a new QR/link at the expected interval (~240 s default).
- [ ] Approving with `y` or `yes` saves the pairing, phone reconnects and authenticates, home
      screen appears, and `devices.json` contains the new device with UUID id and all five
      scopes.
- [ ] Reused token cannot pair a second device; two simultaneous requests with one token
      admit only one device (host test also covers this).

## 7. Foreground notification and service

- [ ] On Android 13+, notification permission is requested after pairing; granting shows the
      ongoing low-importance notification ("Deck is keeping your PC connection ready"); denying
      still allows the connection behavior as implemented.
- [ ] Notification persists while app is backgrounded; tapping it returns to the app.
- [ ] While paired, swiping the app away (where applicable) does not immediately drop the
      foreground service/notification.
- [ ] **Pages → Forget this PC** stops the foreground service and removes the notification.

## 8. Reconnect behavior

- [ ] Toggle phone Wi-Fi off and on: connection enters reconnecting state and returns to
      Ready, resubscribing active page streams without duplicating events or losing the host.
- [ ] Stop and restart `deck-host` (same data dir/identity): phone reconnects and
      re-authenticates automatically; active page reloads current snapshot(s).
- [ ] Change to an unreachable host address (e.g. PC off Wi-Fi): phone shows reconnecting/
      failed state with backoff, not a crash.
- [ ] Removed device while host restarted: phone cannot authenticate and shows the generic
      authentication failure; **Pages → Forget this PC** + fresh QR pairing is required.
- [ ] Host identity/certificate regeneration: the phone fails the TLS pin before opening a
      socket and keeps failing/reconnecting (not a handshake authentication-failure screen);
      it recovers only after **Pages → Forget this PC** and pairing with a fresh QR.
- [ ] Stall a connection attempt (for example blackhole the host/port or drop Wi-Fi
      mid-handshake): the phone leaves Connecting/Authenticating/Reconnecting within roughly
      10 s, cancels the attempt, and rotates address or backs off rather than hanging
      indefinitely.
- [ ] While the PC approval prompt is unanswered after `PairPending`, wait longer than 10 s:
      the phone stays in its waiting-for-approval state (no handshake timeout), and answering
      `y` still completes pairing.

## 9. Watch streams / traffic behavior

- [ ] On Usage page, usage updates arrive; leaving the page (switch to Touchpad/Keyboard)
      stops background usage updates visibly (no fresh usage arriving/displayed; confirm
      with host debug logs or a local proxy if desired, no packet capture required).
- [ ] System page streams ~1 Hz updates; leaving System stops background system pushes;
      returning shows a fresh current snapshot immediately after Ack.
- [ ] Macros page receives catalog and live run state; leaving and returning still shows the
      current catalog and recent runs (Watch sends current state first).
- [ ] Touchpad/Keyboard watch no streams (no usage/system/macros events while active).
- [ ] Multiple phones (if available) watching pages independently receive events without
      cross-talk; one device's requested scopes gate what it can request.

## 10. Touchpad gestures and input (Windows SendInput / Linux uinput)

- [ ] **Linux real mode:** confirm `[ -w /dev/uinput ]` succeeds (udev ACL or `input` group;
      no root needed) before starting `deck-host` without `--dev`. After pairing, confirm
      `/proc/bus/input/devices` lists `Deck Virtual Mouse` and `Deck Virtual Keyboard`; the
      virtual devices disappear when the host exits. If `/dev/uinput` is not writable, the
      host still starts and input is a no-op/unsupported without crashing.
- [ ] **Linux:** pointer move/click/scroll/drag works under KDE Wayland (and X11) at the
      compositor level; confirm scroll direction matches logical semantics (two-finger drag
      down scrolls down/up as expected) and elevated/locked sessions may still block input.
- [ ] One-finger drag moves the PC pointer with correct direction/relative scaling.
- [ ] One-finger tap clicks left; two-finger tap clicks right; Left/Right buttons work.
- [ ] Two-finger drag scrolls vertically/horizontally with expected direction; a gesture
      that partially scrolls then transitions to a one-finger drag (or vice versa) does not
      jump or leak fractional deltas (pointer and scroll accumulators stay isolated).
- [ ] **Drag** lock presses and holds left mouse button; moving pointer drags items; tapping
      **Drag on** releases. Switching pages (or hiding the Touchpad page) while still
      connected releases the left button. Known prototype limitation: if the connection drops
      or the app is killed mid-drag, the release cannot be delivered (inputs are dropped once
      not Ready and the host has no release-on-disconnect state), so a held button can remain
      stuck; after reconnecting, tap **Left** once (left down+up) to clear it. Verify this
      recovery behavior and do not expect disconnect/hide-while-disconnected release.
- [ ] Touchpad/Keyboard show a clear disabled message when not connected; inputs do nothing
      while disconnected.

## 11. Keyboard input

- [ ] Typing in the text field and tapping **Send** injects the whole buffer as text into
      the focused PC app and clears the buffer; IME Send action does the same. On Windows
      this supports Unicode/UTF-16; on Linux it supports printable ASCII plus newline/tab
      only (US layout, with Shift for uppercase/symbols) and rejects non-ASCII characters
      such as accents/emoji without partial input.
- [ ] **Backspace** edits the local buffer while non-empty; when empty it sends a host
      backspace. Emoji/multi-byte characters delete as whole code points in the buffer.
- [ ] Empty buffer cannot Send; oversized text (>4096 UTF-8 bytes) is rejected/does not
      crash (verify phone behavior/notice).
- [ ] Special keys grid (Esc, Tab, Enter, Backspace, Delete, Home, End, PgUp, PgDn, arrows)
      work in a desktop text editor/browser.
- [ ] Shortcut row (Copy, Paste, Cut, Undo, Redo, Select All, Save, Find, Alt+Tab) performs
      the expected actions on ordinary desktop apps (with Ctrl on Windows and Linux; Linux
      also maps Meta shortcuts). Verify Linux multi-character text sends arrive in order
      and fast typing is not dropped (background worker paces keys).
- [ ] Verify known UIPI limits on Windows (input does not target elevated windows or
      UAC/secure desktop) and Linux compositor/locked-session limits (expected limitations;
      document actual behavior, do not treat as a bug unless different).

## 12. Pages sheet and layout persistence

- [ ] Defaults are Usage, Macros, System, Touchpad, Keyboard, all visible, in that order.
- [ ] Up/Down reorder tiles and tab bar immediately; disabled at list ends.
- [ ] Hide/show toggles visibility; hiding the last visible page is refused/disabled with
      the "At least one page stays visible" explanation. Hiding the active page falls back to
      the first visible page.
- [ ] Add macro page: blank title falls back to group name or "Macros"; optional title
      trimmed/capped; group filter "All macros" or a specific group lists only that group's
      macros; empty group shows a clear empty state.
- [ ] Remove a macro page works; built-in pages cannot be removed. Removing the active macro
      page selects a remaining visible page.
- [ ] Reset pages asks for confirmation, restores defaults, removes custom macro pages.
- [ ] Rotate device with the Pages sheet open, and background/restore the process while it is
      open: layout edits are preserved, the sheet does not overwrite persisted custom layout
      with defaults, and the draft does not revert from async DataStore writes.
- [ ] Kill/relaunch the app: page layout persists in DataStore while pairing persists.
- [ ] Forget this PC asks for confirmation, clears the paired-host record, stops the service,
      and returns to onboarding; layout remains stored for the next pairing.

## 13. Pairing lifecycle / host device removal

- [ ] **Forget this PC** on phone: onboarding returns; host still lists old device in
      `devices.json` (documented limitation).
- [ ] Stop host, remove the phone's entry from `devices.json`, restart: phone shows
      authentication failure and cannot connect; Forget + new QR pairing succeeds and creates
      a new `device_id`.
- [ ] After **Forget this PC**, re-pairing the same phone with a fresh QR works. (There is no
      re-pair flow without Forget; on host identity/certificate change the phone keeps failing
      the TLS pin/reconnecting until Forget is used.)

## 14. Security negatives

- [ ] Wrong certificate pin (tamper `fp` in a pasted `deck://pair` link / run a different
      TLS server with the real host address) fails TLS and does not connect.
- [ ] Wrong/unknown token, expired token, malformed scopes/name/key/signature in a custom
      client are rejected with generic PairDecision/auth failures and connection close
      (host integration tests cover protocol level; verify docs/behavior match).
- [ ] Removed device cannot authenticate (`Authentication failed`).
- [ ] Device with limited scopes (edit `devices.json` scope_numbers with host stopped, e.g.
      only `1` = usage) can watch usage but gets `PERMISSION_DENIED` RPC errors for
      system/macro/refresh requests and no system/macro stream events. Input events are
      different: there is no `PERMISSION_DENIED` RPC response for input — the host logs a
      permission denial and drops the input (verify via custom client or UI disabled state;
      host tests cover enforcement).
- [ ] Input events without `INPUT_CONTROL` produce no host input and only a permission-denied
      log (no error response); invalid input events are silently dropped and never logged
      with contents.
- [ ] Logs/terminal/errors never show provider credentials/keys, host/device private keys,
      handshake nonces, typed text, or macro output. Note the pairing QR and printed terminal
      pairing link contain the single-use pairing token by design; verify the token does not
      appear elsewhere in logs/errors.

## 15. Orientation and small-screen checks

- [ ] Portrait and landscape on a small/large phone: no clipped primary controls; text
      fields/buttons remain usable; scroll works on Usage, System, Macros, Keyboard, Pages,
      Pairing and QR scanner.
- [ ] Safe-area/edge-to-edge handling around status/navigation bars and camera cutouts.
- [ ] Touch targets remain reasonably large (48dp+) and tab rail scrolls horizontally.

## 16. Final UI polish items (Task 16 — complete, verify on hardware)

The presentation-only Apple-design polish is complete and reviewed; see
[ui-review.md](ui-review.md). No real Android device, emulator, or Windows terminal visual
verification exists here. On hardware, verify:

- [ ] Android visual system: complete dark Material roles (no default purple/pink fallbacks),
      tracked display/title type, tabular numerators, 20dp gutters, 22dp cards / 16dp wells
      and controls / 12dp keycaps; no clipped text at 360dp or large font scale.
- [ ] DeckHome header/tabs/snackbar: host name ellipsis, status dot + label + RTT fit on one
      line at 360dp; tonal `Pages` control and animated selected tab; no full-width divider;
      snackbar styling readable.
- [ ] Usage: plan eyebrow/provider hierarchy, status dot/label, freshness + Refresh target,
      semantic banners, right-aligned large percentages, 8dp animated meters, limit-reached
      danger state, stale data retained while reconnecting.
- [ ] System: CPU hero tile with smoothed 60-sample sparkline and **no backward hook near the
      newest sample/end dot**; equal-height Memory/GPU tiles; CPU temp row; Network inset;
      grouped hardware inset rows with hairline dividers and right-aligned mono values;
      honest empty-sensors copy; storage meters; single host/OS/uptime footer.
- [ ] Macros: tonal tiles with accent glyph well, press scale starting on touch-down, running
      spinner + disabled/running clarity; confirm dialog; latest-run card sizes naturally
      with both an error and terminal output (including large font) and only the output well
      scrolls; no stale output while running; `LATEST RUN`/`No output.` copy intact.
- [ ] Touchpad: guidance + offline banner; 28dp trackpad plane; active drag lock shows
      primary 1.5dp edge, soft wash, and "Drag lock active"; segmented Left/Right/Drag tray
      with 56dp segments, pressed/highlighted states, and unchanged gesture/release behavior.
- [ ] Keyboard: "Keyboard" heading; 16dp input well, IME Send still works; 3-column keycaps
      with "Backspace"/"Select All" fully visible at 320-360dp; all keys/shortcuts 48dp+,
      offline banner + disabled sends, same text/backspace semantics.
- [ ] Pairing/QR: custom brand mark, `PAIR YOUR PHONE` hero, busy/error/status insets, 56dp
      Scan QR CTA, paste toggle with 16dp well; scanner corner brackets and scrimmed
      hint/error/action remain readable over bright/dark camera scenes and scroll in
      landscape/short viewports; permission screens and exact error strings intact.
- [ ] Pages sheet: 28dp top sheet, grouped inset page list with hairline dividers, primary
      switches, 48dp Up/Down/Remove targets, last-visible caption, fixed `Page title` +
      `Optional` field, grouped radio semantics with TalkBack, quiet Forget + confirm, 52dp
      Done, restore sheet after rotation still uses persisted pages, hiding the active page
      falls back and switches watch streams.
- [ ] Motion/accessibility: press feedback starts on touch-down for tiles/keys/buttons/tabs/
      scanner actions/drag segments; no bounce/infinite loops; reduced-motion/animator scale
      turns animations off or down; TalkBack roles/content descriptions and contrast pass;
      48dp+ targets everywhere.
- [ ] Rust PC CLI in a real terminal/Windows Terminal: `--help` copy/examples; startup
      panel hierarchy; long paths/host names/CJK/emoji wrap within 80 display columns while
      raw QR and `Pairing link:` stay single-line; refreshed `NEW PAIRING CODE` panel; dev
      loopback bind lists only loopback (+ explicit `--advertise`) and still warns about
      `--bind 0.0.0.0:47653`; non-loopback bind omits the loopback warning; live LAN/firewall
      note; approval `PAIRING REQUEST` block lists device/address/human scopes with
      scanned-or-pasted trust cue and `Approve this phone? [y/N] ` default-deny; device names
      with control/newline characters cannot add prompt lines; logs go to stderr compactly
      with ANSI only on a TTY; templates/comment wording readable.
- [ ] Native Windows MSVC build/run, Windows terminal QR scan reliability, and all earlier
      hardware checklist sections still pass.

## 17. Desktop app (one click) — Linux and Windows (Task 20)

Build the artifacts on Linux from the repository root with `./scripts/build-desktop.sh`
(builds both platforms when `x86_64-w64-mingw32-gcc` is present; `--linux-only` skips
Windows). Artifacts are gitignored under `dist/`. Verified here: Linux release window opens
and host listens (temporary data dirs, loopback ports only); `.desktop` validates; Windows PE
is a PE32+ GUI-subsystem executable. Not verified here: anything below run on Windows, real
phone QR scan from the window, clicking Approve/Deny/Copy link/Retry with a mouse, and closing
via the window close button (release smoke used `timeout`, exit 124).

**Linux one-click launch**

- [ ] `./scripts/build-desktop.sh` exits 0 and prints `desktop-file-validate: passed`,
      `Windows PE: Subsystem 00000002 (Windows GUI)`, and sizes/SHA-256 for
      `dist/linux/deck-host`, `dist/linux/Deck Host.desktop`, `dist/linux/deck-host.svg`,
      `dist/windows/DeckHost.exe`, and `dist/windows/DeckHost-Setup.exe`.
- [ ] `desktop-file-validate "dist/linux/Deck Host.desktop"` is quiet; the file has absolute
      `Exec=/…/dist/linux/deck-host`, `Icon=/…/dist/linux/deck-host.svg`, `Terminal=false`,
      `Type=Application`.
- [ ] From the file manager or app launcher, double-click **Deck Host** (KDE may ask once to
      trust/allow launching); no terminal opens. Alternatively run `dist/linux/deck-host`.
- [ ] A dark 560x840 **Deck Host** window opens (resizable, minimum 460x660, content scrolls),
      with the teal 3-bar brand mark, tracked `DECK HOST`, host name, green dot + `Running` +
      primary listening address, and mode chip `Live — real providers and PC sensors`.
- [ ] `~/.local/share/deck` (or `$XDG_DATA_HOME/deck`) is created with `config.toml` (0600,
      `bind = "0.0.0.0:47653"`), comment-only `macros.toml` (0600), `identity/host.json`
      (0600 in a 0700 dir), and `deck-desktop.log`; `.deck-dev` is untouched.
- [ ] No amber loopback banner on the default 0.0.0.0 bind; the LAN hint mentions TCP 47653
      on private networks. With `--dev` or `--bind 127.0.0.1:47653`, the amber
      "Loopback only — real phones can't reach this PC." banner appears with the
      `bind = "0.0.0.0:47653"` / `--bind 0.0.0.0:47653` instruction.

**Window QR, link, and pairing**

- [ ] The QR is crisp black-on-white, centered, dominant, has a white quiet zone of at least
      four modules and ~4 px modules at the default width; it scans from the screen with the
      Deck phone camera (camera/ML Kit). A long URI still fits the card.
- [ ] Below the QR are the three numbered steps; the `deck://pair?v=1…` URI appears in a
      darker monospace well, can be selected with the mouse, wraps without horizontal
      scrolling, and **Copy link** copies it so it pastes into the phone's **Paste pairing
      link** flow (button briefly shows `Copied`).
- [ ] Text reads "A fresh code appears automatically every 240 seconds (each code is valid
      for 300 seconds). Each code is single-use." With a small `pairing_ttl_secs` (for
      example 90 → refreshes every 30 s) the QR and link visibly rotate, and the previous link
      is rejected.
- [ ] Scanning/pasting on the phone makes a **Pairing request** card appear at the top of
      the window within a frame or two: amber border/tracked label, large title, Device /
      Address / Access rows with human-readable access (Usage limits, PC metrics, Macros
      (view), Macros (run), Mouse & keyboard; Unspecified access if sent), trust cue "Only
      approve if you just scanned or pasted a pairing code from this PC.", and large teal
      **Approve** / dark red **Deny** buttons.
- [ ] Control characters/newlines in a crafted device name cannot add fake rows or buttons;
      long names/addresses wrap or truncate with `...` and the buttons stay usable.
- [ ] Clicking **Approve** admits the phone (home screen opens, foreground service starts);
      the card disappears, a brief `Paired <name>` line appears, and the **Paired devices**
      card lists the device name and `Paired YYYY-MM-DD` (count badge updates) within about a
      second; no keys/secrets are displayed. Restarting the host window still lists the
      device.
- [ ] On a fresh code, clicking **Deny** makes the phone show "Denied on host"; no device is
      added, the card disappears, and a new code can be generated/rotated for another try.
- [ ] Closing the window (or killing the process) while a card is pending denies the request
      instead of leaving the phone paired.
- [ ] Multiple scan attempts while a card is pending do not break the card; only one pairing
      is admitted for a single-use token, and any extra request is denied/ignored after the
      decision.

**Close, errors, and Retry**

- [ ] Clicking the window close button exits the process and host; TCP 47653 is no longer
      listening (`ss -ltn | grep 47653` on Linux, `netstat -ano | findstr 47653` on Windows),
      and the terminal-free process list shows no leftover `deck-host`/`Deck Host`.
- [ ] Occupy TCP 47653 (for example run the CLI host or a second Deck Host on the same
      port), then launch another Deck Host window: it shows the red `Stopped` pill, the card
      **Couldn't start Deck Host** with the exact error
      (`Couldn't listen on 0.0.0.0:47653: Address already in use (os error 98/10048)`),
      **Retry** (teal) and **Quit** buttons, and the note "Closing this window stops the
      host." No crash dialog/console exit.
- [ ] Free the port and click **Retry**: the window returns to Starting then Running with a
      fresh QR; closing it releases the port again. With the port still busy, Retry returns
      to the same error card.
- [ ] Corrupt/remove permissions on `config.toml` or break `macros.toml` syntax → error card
      shows the exact config/macros error; fixing the file and clicking Retry succeeds
      without relaunching. **Quit** closes the app.

**Windows executable**

- [ ] Run `dist/windows/DeckHost-Setup.exe` on a Windows 10/11 x64 PC as a normal user. It
      installs without a UAC prompt to `%LOCALAPPDATA%\Programs\Deck Host`, and the Start Menu
      shortcut starts the app. If SmartScreen warns because the prototype is unsigned, use
      "More info → Run anyway" for your own build.
- [ ] Copy `dist/windows/DeckHost.exe` to a Windows 10/11 x64 PC (no DLLs to install) and
      double-click it. No console window appears (PE subsystem is Windows GUI), and the file
      shows the Deck Host icon in Explorer.
- [ ] The same dark Deck Host window, fonts, QR, and layout render correctly at 100%, 125%,
      and 150% display scaling; the window is resizable with a working scrollbar.
- [ ] `%LOCALAPPDATA%\deck` gets `config.toml`, `macros.toml`, `identity\host.json`, and
      `deck-desktop.log`; Windows Firewall (Private profile) allows TCP 47653; a real phone on
      the same Wi-Fi scans the window QR and pairs via Approve; Deny works; the paired list
      shows the device from `devices.json`.
- [ ] Closing the window stops the process and frees the port (`netstat -ano | findstr
      47653`); a port-busy launch shows the error card and Retry recovers after freeing it.
- [ ] Live providers, native sensors, optional LHM (`system.lhm_url`), macros, and input
      behave as in the CLI live checks above when launched from the desktop app.

**Dev/testing flags (not part of the one-click launcher)**

- [ ] `dist/linux/deck-host --dev --data-dir <temp> --bind 127.0.0.1:47654` (or
      `--data-dir <temp>` with a `config.toml` bind) shows the amber
      `Development — simulated usage, sensors, and input` chip, simulated usage/sensors/input,
      the loopback banner, and starts cleanly; closing it cleans up.
- [ ] `--help` prints the short usage text; `--data-dir=`/`--bind=` forms work; unknown flags
      exit non-zero with a clear message in a terminal.

