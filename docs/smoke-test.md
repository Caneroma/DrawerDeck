# Deck manual smoke-test checklist (real hardware)

**Status: IN PROGRESS.** Host and Android JVM tests, the debug APK build, the Windows GNU target
type-check, the Linux artifact matrix and the Wine checks are run by the scripts named in
[compatibility.md](compatibility.md). A physical-device USB smoke baseline passed on 2026-12-19
on a OnePlus CPH2649 (Android 16, SDK 36) with Linux `deck-host --dev` over `adb reverse`:
install and cold launch, paste-link pairing with host approval, the notification prompt, the
Usage, System, Macros, Touchpad and Keyboard pages, the foreground service, one dev macro run,
and Forget and unpair. That baseline predates the polish pass. Section 18 lists the checks from
the polish pass that have not been run. Section 17 covers the desktop app. Nothing has run on
Windows hardware, with real provider credentials, or with LibreHardwareMonitor installed. The
checklist boxes remain unchecked unless you verify each item yourself. Record the date, the OS
and phone versions, the build hash, and any failures beside the checklist when you run it.

Use a build from the current commit (`scripts/check.sh` passes; note APK path/size/SHA-256
from its output).

## 1. Windows host build and startup

- [ ] `cargo build -p deck-host --release` succeeds on Windows with MSVC Build Tools; binary
      exists at `target\release\deck-host.exe`.
- [ ] `.\target\release\deck-host.exe --help` shows the documented flags
      (`--data-dir`, `--config`, `--macros`, `--bind`, `--dev`, `--advertise`).
- [ ] First real-mode run creates `%LOCALAPPDATA%\deck\config.toml`, `macros.toml`,
      `identity\host.json`, and prints the pairing panel: host id/name, `Mode` =
      `Live: real providers and PC sensors`, `SHA-256 fingerprint`, addresses, data
      dir/config/macros paths, `PAIR A PHONE` steps, reprint timing, terminal QR, and
      `Pairing link: deck://pair?...`.
- [ ] Second run reuses the same `host_id`/fingerprint and does not overwrite config/macros.
- [ ] `--dev --data-dir .deck-dev --bind 127.0.0.1:47653` runs with `Mode` =
      `Development: simulated usage, sensors, and input`, creates the two dev sample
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
      different: there is no `PERMISSION_DENIED` RPC response for input. The host logs a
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

## 16. Final UI polish items (prototype, verify on hardware)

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


## 17. Desktop app: Linux and Windows

Build the artifacts on Linux from the repository root with `./scripts/build-desktop.sh --no-smoke`.
Pass `--linux-only` to skip Windows. The outputs are gitignored under `dist/`. Verified in containers
before this pass: the Linux artifacts started on the distribution images, the Windows executable is
a PE32+ GUI-subsystem binary with resources, and the Wine round trip passed. Not verified: any
item below on Windows, a real phone scanning the window's QR code, and clicking Approve, Deny, Copy
link, Retry or the window close button with a mouse on a real desktop session.

**Linux artifacts (run on the desktop, not in a container)**

- [ ] `./scripts/build-desktop.sh --no-smoke` exits 0 and prints the sizes and SHA-256 of
      `dist/linux/deck-host`, `dist/linux/DeckHost-x86_64.AppImage`,
      `dist/linux/deck-host_0.1.0_amd64.deb`, `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz`,
      `dist/windows/DeckHost.exe` and `dist/windows/DeckHost-Setup.exe`.
- [ ] Double-click the AppImage (or `chmod +x` it and run it). The Deck Host window opens with no
      terminal. Without FUSE, `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage` also starts it.
- [ ] A dark Deck Host window opens at 560x840 (resizable, minimum 460x660), the content scrolls, and
      the lime key mark, the host name, the Running status and the mode chip
      `Live: real providers and PC sensors` are visible.
- [ ] `~/.local/share/deck` (or `$XDG_DATA_HOME/deck`) gets `config.toml` (mode 0600,
      `bind = "0.0.0.0:47653"`), `macros.toml` (0600) with the six media hotkeys, `identity/host.json`
      (0600 in a 0700 directory), `desktop.json` and `deck-desktop.log`. `.deck-dev` is not used.
- [ ] No amber loopback banner appears with the default bind. With `--dev` or
      `--bind 127.0.0.1:47653` the banner appears, and it says phones cannot reach this PC.
- [ ] `sudo apt install ./dist/linux/deck-host_0.1.0_amd64.deb` on a Debian or Ubuntu system installs
      the binary, the menu entry, the icons, the udev rule and the modules-load file. The menu entry
      starts the app. `sudo apt remove deck-host` removes them.
- [ ] `./install.sh` from the unpacked tarball installs into `~/.local` without a password prompt,
      the menu entry starts the app, and `./uninstall.sh` removes the files it installed.

**Checks card**

- [ ] The Checks card shows the Phone connection, Mouse and keyboard control, and Firewall rows.
      When all three are OK the card collapses to "Ready to pair".
- [ ] With a dev or loopback bind, the Phone connection row warns and names the bind change.
- [ ] Fix button and polkit: see section 18, "Linux input fix on real distributions".
- [ ] Firewall row: on a system with firewalld or ufw enabled and TCP 47653 closed, the row warns
      with the command. Copy command puts it on the clipboard and shows "Copied" briefly.

**Pairing from the window**

- [ ] The QR is black on white with a quiet zone, and it scans from the screen with the Deck phone
      camera. A long link fits its card.
- [ ] The `deck://pair?...` link can be selected, and **Copy link** copies it so it pastes into the
      phone's pairing screen.
- [ ] With a small `pairing_ttl_secs` the QR and link rotate, and the previous link is rejected.
- [ ] Scanning or pasting on the phone shows a **Pairing request** card at the top of the window. It
      lists the device name, the address and the access in plain words. Approve admits the phone and
      the **Paired devices** card lists it. Deny makes the phone show "Denied on host".
- [ ] Closing the window while a request is pending denies it.

**Close, background and errors**

- [ ] With "Keep running in the background when the window closes" on (the default), the close
      button minimises the window. The host still listens on TCP 47653 (`ss -ltn | grep 47653`), and
      a paired phone can still connect.
- [ ] With that setting off, the close button stops the host, and TCP 47653 is released.
- [ ] Quit Deck Host and Ctrl+Q stop the host and release TCP 47653, with the setting on or off.
- [ ] With another process on TCP 47653, the window shows "Couldn't start Deck Host" with the exact
      error, and Retry works once the port is free.
- [ ] A broken `macros.toml` shows the exact error on the card, and Retry works after the file is fixed.

**Windows executable and installer (Windows 10 and 11, x64)**

- [ ] `DeckHost-Setup.exe` runs as a normal user without a UAC prompt, installs to
      `%LOCALAPPDATA%\Programs\Deck Host`, and the Start Menu shortcut starts the app.
- [ ] The "Start Deck Host when I sign in" option is unchecked by default. When checked, the
      `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Deck Host` is written.
- [ ] Uninstall from Settings, Apps removes the files, the shortcut and the Run value, and keeps
      `%LOCALAPPDATA%\deck`.
- [ ] Silent install and uninstall (`DeckHost-Setup.exe /S`, then `Uninstall.exe /S`) work.
- [ ] Run the installer while `Deck Host` is open. Record what happens. The installer does not check
      for a running copy, so a locked file may make the copy fail.
- [ ] `DeckHost.exe` opens without a console window and shows the Deck Host icon in Explorer.
- [ ] The window renders correctly at 100, 125 and 150 percent scaling.
- [ ] The Windows Firewall rule for TCP 47653 on the Private profile lets a phone on the same Wi-Fi
      connect (see section 4).

## 18. Checks from the polish pass that have not been run

Nothing in this section was run before the polish pass was recorded. Each item needs a real phone,
a real desktop session or real Windows.

**Phone: every page in both orientations**

- [ ] Usage, Macros, System, Touchpad and Keyboard in portrait and landscape on a phone about 360 dp
      wide. Tab bar and rail labels fit, nothing clips, and the status strip shows the host name, the
      connection pill and the round-trip time.
- [ ] Landscape on a short phone (height below 480 dp): the status strip is shorter and the content
      still scrolls.
- [ ] Font scale 1.3 on Touchpad and Keyboard: the hint line and key labels do not overlap. The tab
      bar scrolls, which is the intended fallback.
- [ ] Usage in landscape on a wide phone shows two provider columns. System shows its tiles two
      across in portrait on a 360 dp phone.

**Rotation with drag lock held**

- [ ] Turn on drag lock on the touchpad, rotate the phone, then drag and release. The drag continues
      or stops without a jump. Release the finger, then check that the PC's left button is not stuck.
      If it is, tap Left once and record the result.
- [ ] Rotate the phone with the drag lock on and no finger down. Turn drag lock off. The PC button is
      released.

**Keyboard with the keyboard open in landscape**

- [ ] Open the keyboard in landscape. The text field stays visible at the top of the left pane. Send
      and Backspace are reachable by scrolling that pane. The right pane scrolls on its own.
- [ ] In portrait with the keyboard open, the tab bar is hidden and comes back when the keyboard
      closes.
- [ ] Type text, rotate the phone, and confirm the text is still in the field. Record whether the
      keyboard closes on rotation.

**Settings sheet**

- [ ] Open **Pages** and the settings are below the page list. The pointer speed slider runs from
      0.5x to 2.5x and its value label updates while you drag.
- [ ] After you release the slider, close the app fully and open it again. The speed is kept.
- [ ] At 2.0x a 100 dp movement on the phone moves the PC pointer about twice as far as at 1.0x.
- [ ] Natural scroll on (the default): a two-finger move down scrolls the page content down on the
      PC, on Linux and on Windows. With it off, the direction reverses.
- [ ] Haptics on: ticks on keyboard keys, macro taps and drag-lock toggles. Haptics off: no ticks.
- [ ] Keep screen on: the screen stays awake while the Deck home screen is open. After leaving Deck,
      the phone's normal screen timeout applies.

**Media keys on Linux and Windows**

- [ ] Keyboard page, MEDIA group, on KDE Wayland: Play or pause pauses a playing player, Next and
      Previous change tracks, Volume up and down change the output volume, and Mute toggles mute.
- [ ] The same six keys on Windows, with a player open.
- [ ] Record any key the desktop does not handle. The host maps the keys to uinput or SendInput, and
      the desktop decides what they do.
- [ ] The six media hotkey macros in the starter `macros.toml` press the same keys from the Macros
      page.

**Macros of each kind**

- [ ] `command`: a command macro runs its program, the run strip shows the output tail, and the
      confirm prompt appears when the macro sets `confirm`.
- [ ] `hotkey`: a hotkey macro presses its chord on the PC. Test with a text editor focused and a
      chord that you define in `macros.toml`.
- [ ] `url`: a url macro opens the link in the default browser. The phone shows only the name and
      state, and the run strip shows `Opened <host>`.
- [ ] A hotkey macro on a PC without input access shows "Couldn't press the keys on this PC".
- [ ] A command macro with a short `timeout_secs` is stopped and its process tree is killed.

**Linux input fix on real distributions**

- [ ] On an account without `/dev/uinput` access, the Mouse and keyboard control row shows **Fix**.
      Cancelling the prompt shows "Cancelled. Nothing was changed.". Approving restarts the host, and
      the row becomes OK. A phone can then move the pointer.
- [ ] Run the check on one Debian or Ubuntu family system, one Fedora or Arch family system, and one
      system without a polkit agent. The last one should show "This PC has no permission prompt
      installed (polkit). Use the manual steps.".
- [ ] `getfacl /dev/uinput` shows an ACL for the logged-in user after the fix. Record whether the
      access survives a reboot.
- [ ] Run the manual steps from [setup.md](setup.md) on one system and record the result.

**Start at login**

- [ ] Linux: turn on start at login. `~/.config/autostart/deck-host.desktop` is written. When started
      from the AppImage, its `Exec` line points at the AppImage. After logging out and back in, the
      host starts minimised and a phone can connect. Turning the setting off removes the file.
- [ ] Windows: turn on start at login. The `Deck Host` value under the HKCU Run key is written. After
      signing out and back in, the app starts minimised. Turning it off removes the value. Record
      whether the window flashes before it minimises.

**Removing a paired phone**

- [ ] In **Paired devices**, press Remove and then Remove again. The card shows "Removed <name>" for
      about four seconds.
- [ ] The phone's live connection drops, and its next sign-in fails.
- [ ] On the phone, the "Forget this PC" banner appears. Tapping it returns the app to pairing.
      Pairing again with a fresh code works.
- [ ] `devices.json` no longer lists the removed phone.

**Discovery and rediscovery after an address change**

- [ ] Change the PC's LAN address (a DHCP renewal or a switch to another network) while the host runs.
      Within about 30 seconds, an mDNS browser shows the new address. On Linux, `avahi-browse -rt
      _deck._tcp` is one option.
- [ ] A phone that saved the old address reconnects after the change without pairing again. Its
      label reads "Looking for this PC on your network" while it searches.
- [ ] On a network with client isolation, discovery finds nothing and the saved address still works
      when the PC is reachable. Record what you see.

**Usage: not-available rows and the refresh lock**

- [ ] With no Antigravity CLI and no OpenCode sign-in, those providers show a compact "Not available"
      row with the host's reason. The rows sort after providers with data.
- [ ] **Check again** on a not-available row works once, then shows `Wait Ns` for 30 seconds.
- [ ] **Refresh all** does not call not-available providers. The host log shows which providers were
      asked.
- [ ] When a live provider answers "too many requests", the refresh button shows the host's wait,
      and the snackbar reads "Checked recently. Try again in Ns.".
- [ ] "Next check in" appears under the update time of a provider with data.

**Linux installers and the missing-library message**

- [ ] The AppImage on a system without FUSE, with `APPIMAGE_EXTRACT_AND_RUN=1`, and with FUSE.
- [ ] On a system without `libxkbcommon-x11`, the AppImage prints the missing-library message and
      exits. With a display set, it also shows the message in zenity or kdialog when one is installed.
      Record what the plain binary does on the same system: it panics.
- [ ] The tarball on a non-Debian distribution: `install.sh` runs and the menu entry starts the app.

## 19. Windows media control (not run on Windows)

The Windows media backend has been type-checked for the Windows GNU target and its pure logic is
unit tested on Linux. Nothing below has run on a Windows PC. Run these on a Windows 10 or 11 PC
with the desktop host open and a phone on the Media page.

- [ ] Spotify playing a track: the title, artist and artwork match Spotify. The player is named
      "Spotify" in the player list.
- [ ] Spotify: play, pause, seek (drag the bar, then check the position on the PC), next and
      previous change the track and state on both the PC and the phone.
- [ ] A YouTube video in a Chrome tab: the title and thumbnail match the tab. The player is named
      "Chrome". Play, pause and seek work.
- [ ] A Netflix title in an Edge tab: the title and artwork appear. The player is named "Edge".
      Play and pause work. Record whether seek works, since Netflix may refuse it.
- [ ] With two players, the one that is playing is the active one. Select the other player on the
      phone and confirm it becomes active until it stops.
- [ ] Volume: move the phone slider. The PC output volume (Settings, System, Sound) changes to match,
      and the level shown on the phone follows it.
- [ ] Mute: the phone mute control mutes the PC output and the phone shows it. Unmute restores it.
- [ ] Shuffle and repeat, where the player offers them, change on the PC and on the phone.
- [ ] Close every media app. The Media page shows no active player and no error. Starting Spotify
      again brings the player back without restarting the host.
- [ ] With the Core Audio path unavailable (for example, no default output device), the volume and
      mute controls press the media keys. Record how far each press moves the level.
