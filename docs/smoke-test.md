# Open Deck manual smoke-test checklist (real hardware)

> **Android app removed (2026-12-21).** The phone app and its checks are retired. Items that mention the
> Android app, the camera-app handoff, `deck://` links, the in-app camera scanner, the Android back button, or
> the phone Wake button are kept only as history and are not run. The browser client, served by the PC, is the
> phone and tablet client; check it with the browser items in each section.

**Status: IN PROGRESS.** Host and Android JVM tests, the debug APK build, the Windows GNU target
type-check, the Linux artifact matrix and the Wine checks are run by the scripts named in
[compatibility.md](compatibility.md). A physical-device USB smoke baseline passed on 2026-12-19
on a OnePlus CPH2649 (Android 16, SDK 36) with Linux `deck-host --dev` over `adb reverse`:
install and cold launch, paste-link pairing with host approval, the notification prompt, the
Usage, System, Macros, Touchpad and Keyboard pages, the foreground service, one dev macro run,
and Forget and unpair. That baseline predates the polish pass. Parts of the polish pass were checked
on the same phone (see [ui-review.md](ui-review.md)). Sections 18 and 20 list the checks that have not
been run. Section 17 covers the desktop app. Section 19 covers Windows media. Nothing has run on Windows
hardware, with real provider credentials, or with LibreHardwareMonitor installed. The checklist boxes remain
unchecked unless you verify each item yourself. Record the date, the OS and phone versions, the build hash, and
any failures beside the checklist when you run it.

Use a build from the current commit (`scripts/check.sh` passes; note APK path, size and SHA-256 from its output).

Names: the PC app and the browser client are both **Open Deck**. Executable and archive names
(`DeckHost.exe`, `DeckHost-x86_64.AppImage`, `deck-host`) are unchanged.

## 1. Windows host build and startup

- [ ] `cargo build -p deck-host --release` succeeds on Windows with MSVC Build Tools; binary
      exists at `target\release\deck-host.exe`.
- [ ] `.\target\release\deck-host.exe --help` shows the documented flags
      (`--data-dir`, `--config`, `--macros`, `--bind`, `--dev`, `--advertise`).
- [ ] First real-mode run creates `%LOCALAPPDATA%\deck\config.toml`, `macros.toml`,
      `identity\host.json`, and prints the pairing panel: host id/name, `Mode` =
      `Live: real providers and PC sensors`, `SHA-256 fingerprint`, addresses, data
      dir/config/macros paths, `PAIR A PHONE` steps, reprint timing, terminal QR,
      `Pairing link: https://...`.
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
      `seven_day_*`) windows with reset times; after a poll or the refresh icon the data changes.
      Expired login shows `Sign in needed` with the refresh instruction, and refreshing Claude Code
      login recovers on the next poll or refresh.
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
      `Unavailable` with install guidance. CLI 1.4.0 shows `Not available` with the update hint.
- [ ] Manual refresh per provider updates state; tapping the icon again right away is refused with the
      rate-limit notice (60 s manual cooldown).
- [ ] Pull to refresh, per page (there is no refresh button any more):
      - **Usage:** pull down from the top of the list. The spinner shows, then the cards update. A pull right
        after a refresh shows the "Checked recently. Try again in Ns." snackbar and no spinner. The list still
        scrolls down normally and a scroll that starts mid-list does not refresh. Not-available rows are not asked.
      - **System, Macros:** pull down from the top. The spinner ends when the PC sends its current state, or
        after 4 s at most when it does not change.
      - **Media:** pull down on the artwork or the title area. Dragging the volume wheel or the seek bar moves
        the control and does not refresh. Spinner ends as above.
      - **Offline:** with the phone disconnected, a pull ends at once with no spinner and the offline state.
      - **Keyboard, Touchpad, Settings:** a pull does nothing.
      - **Haptics:** a light tick when the pull reaches the threshold and a soft tick when the refresh finishes
        (haptics on in Settings). Reduced motion: the indicator fades in, without the spring.
- [ ] Stop/disable a provider or simulate failure (for example temporarily unset the key):
      previous windows stay visible marked `Stale`, not empty or fabricated.
- [ ] Host restart reloads cached usage as `Stale` and then refreshes (`cache\usage.bin`).

## 4. Hardware sensors (Linux native; Windows optional LibreHardwareMonitor)

- [ ] `--dev` shows simulated CPU/GPU temp values; live mode reads real sensors and never
      mixes in mock readings.
- [ ] **Linux:** in live mode (`deck-host` without `--dev`), System shows real CPU temp from
      `/sys/class/hwmon` (for example `CPU Tctl`), GPU temp (`GPU edge` from `amdgpu` or
      `GPU Core` from `nvidia-smi`), storage temps (`NVMe Composite`/`NVMe Sensor 1`), and
      fans (`CPU fan`/`GPU fan`, including a real 0 RPM reading) in the Other sensors card and
      the section cards; no root is required.
- [ ] **Linux:** with `nvidia-smi` installed, the GPU card shows GPU utilization (and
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
      bad-address/bad-pin links are rejected. Pasting the `https://<PC address>:<port>/#pair=...&fp=...&host=...&name=...&addr=...`
      browser link works the same way, and malformed links, a short fingerprint or a missing name are rejected.
- [ ] **One-scan with the camera app, app installed:** scan the PC's QR code with the phone's own camera app.
      The camera app opens the `https://` browser page, and on Android that page tries `deck://pair` once; Open
      Deck receives the link from that handoff on cold start and through `onNewIntent` when the app was already
      running, the browser page stands down, and the pairing screen waits for approval on the PC. Nothing needs
      to be pasted or scanned inside the app.
- [ ] **One-scan with the camera app, no app installed:** uninstall the app, then scan the same QR code with the
      phone's camera app. The camera app opens the `https://` browser page in the phone browser; on Android the
      page briefly tries `deck://pair` once, shows the "Open the app" fallback link during the attempt, and
      then continues in the browser when the app does not open. On iPhone the browser pairs directly with no
      handoff attempt and the pairing page shows the Add to Home Screen hint.
- [ ] **Browser page stands down when the app takes over:** with the app installed, open the browser link from
      the PC window in Chrome on Android. The Chrome page becomes hidden as the app opens. Only one pairing
      request reaches the PC; the browser page never sends a second one with the same token. If Chrome stays
      visible (app did not open), browser pairing continues after about 1.5 seconds.
- [ ] **Already paired:** with the app paired to this PC, scan a fresh QR code. The app opens with a plain
      "already paired with this PC" note and sends no new pairing request. With the app paired to a different PC,
      scanning shows a plain note to remove the current PC in Settings first, and no pairing starts.
- [ ] In the PC window, **Copy pairing link** copies the `https://...` link and **Copy app link** copies the
      `deck://pair?...` link; both carry the same token and work when pasted into the app's pairing field or
      the browser page.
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
      ongoing low-importance notification ("Open Deck is keeping your PC connection ready"); denying
      still allows the connection behavior as implemented.
- [ ] Notification persists while app is backgrounded; tapping it returns to the app.
- [ ] While paired, swiping the app away (where applicable) does not immediately drop the
      foreground service/notification.
- [ ] **Settings → Forget this PC** stops the foreground service and removes the notification.

## 8. Reconnect behavior

- [ ] Toggle phone Wi-Fi off and on: connection enters reconnecting state and returns to
      Ready, resubscribing active page streams without duplicating events or losing the host.
- [ ] Stop and restart `deck-host` (same data dir/identity): phone reconnects and
      re-authenticates automatically; active page reloads current snapshot(s).
- [ ] Change to an unreachable host address (e.g. PC off Wi-Fi): phone shows reconnecting/
      failed state with backoff, not a crash.
- [ ] Removed device while host restarted: phone cannot authenticate and shows the generic
      authentication failure; **Settings → Forget this PC** and a fresh QR pairing are required.
- [ ] Host identity/certificate regeneration: the phone fails the TLS pin before opening a
      socket and keeps failing/reconnecting (not a handshake authentication-failure screen);
      it recovers only after **Forget this PC** and pairing with a fresh QR.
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
- [ ] Media page streams once per second while open; leaving it stops the media samples. Returning shows the
      current track straight away.
- [ ] Macros page receives catalog and live run state; leaving and returning still shows the
      current catalog and recent runs (Watch sends current state first).
- [ ] Touchpad/Keyboard watch no streams (no usage/system/macros/media events while active).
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
- [ ] **Phone browser touchpad:** in Chrome on Android (and any phone browser), open the browser client's
      Touchpad page. One finger drags the pointer, a tap clicks, two fingers scroll, and dragging past the edge
      of the pad keeps moving the pointer until release. Confirm no palm filter drops the finger touch. Record
      the browser and phone versions.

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

## 12. Open Deck on the PC: macros, pages and the phone

Everything in this section is pending hardware verification. None of it has been run on a phone or on a
Windows PC. Use a build from the current commit, with the PC running Open Deck and a phone paired to it.

**Macros made on the PC**

- [ ] With no macros on the PC, the phone's Macros page shows the empty state, which says to make macros in
      Open Deck on this PC.
- [ ] Add a macro in the Macros section (Blank, or a preset) and Save. The line "Saved. Phones updated." shows,
      and the new key appears on the phone within one second, without a restart.
- [ ] Edit the label, icon and colour and Save. The key on the phone changes within one second.
- [ ] Move a macro up and down and Save. The phone's grid follows the new order.
- [ ] Duplicate a macro. Delete one, confirming on the second step. The key disappears from the phone within one
      second, and the list is empty again when every macro is gone.
- [ ] Save writes `macros.toml`, and `macros.toml.bak` holds the previous version. Hand-written comments are gone
      after the first save from the window.
- [ ] Edit `macros.toml` in a text editor and click **Reload from file**. The list changes. Save an invalid file and
      click **Reload from file**. The error shows, and the list stays as it was.
- [ ] Script macro: pick an interpreter that the editor shows as found (sh on Linux, or PowerShell and cmd on
      Windows), write a one-line script, Save, then press **Test on this PC**. Record the output shown. The script
      text does not appear on the phone.
- [ ] Interpreters the editor shows as not found are disabled. A script macro whose interpreter is missing fails
      with "Interpreter not found on this PC".
- [ ] Windows: each of `powershell`, `cmd` and `autohotkey` runs a short script. The temporary script file is
      removed when the run ends.
- [ ] A script macro with **Ask before running** asks on the phone before it runs.

**Pages made on the PC**

- [ ] The Pages section lists Usage, System, Macros, Media, Keyboard and Touchpad, all on, in that order, and the
      phone shows the same order.
- [ ] Turn **Media** off and Save. The Media card disappears on the phone within one second. If the phone was on
      the Media page, it returns to the home screen.
- [ ] Turn Media back on and Save. The card and page return in the PC's order.
- [ ] The last page that is on cannot be turned off. Its switch is faded and the tooltip reads "At least one page
      stays on."
- [ ] Move a page up and down and Save. The phone's home card order (by each group's first enabled page) and
      page order inside two-page groups follow.
- [ ] With unsaved changes, leaving the Pages section, or switching to another section, is refused until the
      changes are saved or reverted.
- [ ] The phone's Settings sheet lists the PC's pages with "Pages are set in Open Deck on your PC." and has no
      switches or reorder controls.
- [ ] With the phone closed and the PC off, relaunch the phone app: the home cards and pages match the last
      layout the PC sent. Record the result.

**Phone shell and Settings**

- [ ] The phone opens on the grouped home screen with Monitor, Buttons, Media and Input cards and a Settings
      row at the bottom. No bottom bar and no rail appear in either orientation.
- [ ] The Settings row has a gear icon, and its dot is green when connected, amber while reconnecting and red
      when offline. About says the same in words.
- [ ] Switch the PC's network off. A slim banner slides in at the top of the page with "Reconnecting to <PC name>"
      or "Offline. <PC name> is not connected". The page content does not move. Tapping the banner opens Settings.
      The banner goes away when the phone is connected again.
- [ ] Media fits one screen with no scrolling, in portrait and landscape, at 360 by 640 dp and on the owner's
      phone. With more than one player, the player is chosen from a dropdown.
- [ ] Settings, then Colour theme: the list shows all ten themes with their colours, and the current theme has a
      check. Picking one applies it at once. Close the app and open it again: the theme is kept.
- [ ] Pull to refresh works on Usage, System, Macros and Media as described in section 3, and does nothing on
      Keyboard, Touchpad and Settings.
- [ ] The Settings sheet sections are Appearance, Controls, Pages and About, in that order.
- [ ] About shows the PC name. Rename the PC in the Settings section of the window and Save. The phone shows the
      new name after its next connect. The PC's name is applied when Open Deck next starts.
- [ ] Forget this PC asks for confirmation. After Forget, the home keeps the last PC layout until the next pairing
      replaces it.
- [ ] Haptics on: a tick when a pull reaches the threshold and a soft tick when it finishes. Haptics off: no ticks.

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
      system/macro/refresh/media requests and no system/macro/media stream events. Input events are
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
      fields/buttons remain usable; scroll works on Usage, System, Macros, Media, Keyboard, the
      Settings sheet, Pairing and the QR scanner.
- [ ] Safe-area/edge-to-edge handling around status/navigation bars and camera cutouts.
- [ ] Touch targets remain reasonably large (48dp+) on the home cards, chips, macro keys and segment switches.

## 16. Final UI polish items (verify on hardware)

The presentation work is recorded in [ui-review.md](ui-review.md). No emulator or Windows terminal visual
verification exists. On hardware, verify:

- [ ] Android visual system: dark Material roles (no default purple or pink fallbacks), tracked display
      and title type, tabular numerals, 20dp gutters, 16dp cards and tiles, 20dp sheet and trackpad,
      12dp controls and 8dp keys; no clipped text at 360dp or large font scale.
- [ ] Home at phone and tablet widths: the four cards fit, a two-column grid appears at wide widths, no text
      clips, and the Settings row stays at the bottom.
- [ ] Usage: plan label and provider hierarchy, status badge, refresh icon, semantic banners, right-aligned large
      percentages, 8dp animated meters, limit-reached danger state, stale data retained while reconnecting.
- [ ] System: CPU hero tile with its sparkline and no backward hook near the newest sample, the Disk space
      card with its Volumes drop-down, the Other sensors card, the temperature colours, honest empty copy, the
      footer.
- [ ] Macros: key grid, glyph and label on each key, confirm dot, running spinner and disabled state, run strip
      sizes naturally with both an error and terminal output (including large font); no stale output while running.
- [ ] Touchpad: guidance and offline banner; the pad surface; active drag lock shows its edge and the tray with
      Left, Right and Drag; gesture and release behavior unchanged.
- [ ] Keyboard: the text field first, the input well, IME Send still works; keycaps with `Backspace` and
      `Select All` fully visible at 320-360dp; all keys and shortcuts 48dp+; offline banner and disabled sends.
- [ ] Pairing and QR: the brand lockup, the Scan QR action, busy and error insets, the paste toggle; scanner
      corner brackets and scrimmed hint, error and action remain readable over bright and dark camera scenes;
      permission screens and exact error strings intact.
- [ ] Settings sheet: see section 12 and section 20.
- [ ] Motion and accessibility: press feedback starts on touch-down for tiles, keys, buttons, cards, scanner
      actions and drag segments; no bounce and no infinite loops; reduced motion or animator scale 0 turns
      animations off or down; TalkBack roles and content descriptions; 48dp+ targets everywhere.
- [ ] Rust PC host in a real terminal or Windows Terminal: `--help` text; startup panel hierarchy; long paths,
      host names, CJK and emoji wrap within 80 display columns while the raw QR and `Pairing link:` stay on one
      line; refreshed `NEW PAIRING CODE` panel; dev loopback bind lists only loopback (plus explicit
      `--advertise`) and still warns about `--bind 0.0.0.0:47653`; a non-loopback bind omits the loopback warning;
      approval `PAIRING REQUEST` block lists device, address and human scopes with the trust cue and
      `Approve this phone? [y/N] ` default deny; device names with control or newline characters cannot add
      prompt lines; logs go to stderr compactly with ANSI only on a TTY.
- [ ] Native Windows MSVC build and run, Windows terminal QR scan reliability, and all earlier hardware checklist
      sections still pass.

## 17. Desktop app: Linux and Windows

Build the artifacts on Linux from the repository root with `./scripts/build-desktop.sh --no-smoke`.
Pass `--linux-only` to skip Windows. The outputs are gitignored under `dist/`. Verified in containers
before this pass: the Linux artifacts started on the distribution images, the Windows executable is
a PE32+ GUI-subsystem binary with resources, and the Wine round trip passed. Not verified: any
item below on Windows, a real phone scanning the window's QR code, and clicking Approve, Deny, Copy
link, Retry, Remove, Remove all, Fix or the window close button with a mouse on a real desktop session.

**Linux artifacts (run on the desktop, not in a container)**

- [ ] `./scripts/build-desktop.sh --no-smoke` exits 0 and prints the sizes and SHA-256 of
      `dist/linux/deck-host`, `dist/linux/DeckHost-x86_64.AppImage`,
      `dist/linux/deck-host_0.1.0_amd64.deb`, `dist/linux/deck-host-0.1.0-linux-x86_64.tar.gz`,
      `dist/windows/DeckHost.exe` and `dist/windows/DeckHost-Setup.exe`.
- [ ] Double-click the AppImage (or `chmod +x` it and run it). The Open Deck window opens with no
      terminal. Without FUSE, `APPIMAGE_EXTRACT_AND_RUN=1 ./DeckHost-x86_64.AppImage` also starts it.
- [ ] The Open Deck window opens at 1120x700 (resizable, minimum 880x560). Two columns show at this width,
      and the content scrolls in each column. The Open Deck mark, the `OPEN DECK` label, the Running status
      and the mode chip `Live: real providers and PC sensors` are visible.
- [ ] `~/.local/share/deck` (or `$XDG_DATA_HOME/deck`) gets `config.toml` (mode 0600,
      `bind = "0.0.0.0:47653"`), `macros.toml` (0600) with no macros, `identity/host.json`
      (0600 in a 0700 directory), `desktop.json` and `deck-desktop.log`. `.deck-dev` is not used.
- [ ] No amber loopback banner appears with the default bind. With `--dev` or
      `--bind 127.0.0.1:47653` the banner appears, and it says phones cannot reach this PC.
- [ ] `sudo apt install ./dist/linux/deck-host_0.1.0_amd64.deb` on a Debian or Ubuntu system installs
      the binary, the menu entry (named Open Deck), the icons, the udev rule and the modules-load file. The
      menu entry starts the app. `sudo apt remove deck-host` removes them.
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

- [ ] The QR is black on white with a quiet zone, and it scans from the screen with the Open Deck phone
      camera app. A long link fits its card.
- [ ] **Copy pairing link** copies the `https://` link and **Copy app link** copies the `deck://pair?...`
      link, so either pastes into the phone app or browser. Both are shown when browsers are on.
- [ ] With a small `pairing_ttl_secs` the QR and link rotate, and the previous link is rejected.
- [ ] Scanning with the phone camera app opens the browser page; with the app installed on Android the app
      opens from the page's handoff and pairs, and otherwise the browser pairs (see section 6). The four
      numbered steps on the card include the browser certificate warning sentence.
- [ ] Scanning or pasting on the phone shows a **Pairing request** card at the top of the window. It
      lists the device name, the address and the access in plain words. Approve admits the phone and
      the **Paired devices** card lists it. Deny makes the phone show "Denied on host".
- [ ] Closing the window while a request is pending denies it.

**Close, background and errors**

- [ ] With "Keep running when I close the window" on (the default), the close
      button minimises the window. The host still listens on TCP 47653 (`ss -ltn | grep 47653`), and
      a paired phone can still connect.
- [ ] With that setting off, the close button stops the host, and TCP 47653 is released.
- [ ] Quit Open Deck and Ctrl+Q stop the host and release TCP 47653, with the setting on or off.
- [ ] With another process on TCP 47653, the window shows "Couldn't start Open Deck" with the exact
      error, and Retry works once the port is free.
- [ ] A broken `macros.toml` shows the exact error on the card, and Retry works after the file is fixed.

**Windows executable and installer (Windows 10 and 11, x64)**

- [ ] `DeckHost-Setup.exe` runs as a normal user without a UAC prompt, installs to
      `%LOCALAPPDATA%\Programs\Deck Host`, and the Start Menu shortcut `Open Deck` starts the app.
- [ ] The "Start Open Deck when I sign in" option is unchecked by default. When checked, the
      `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `Deck Host` is written (the value keeps
      its old name on purpose).
- [ ] Uninstall from Settings, Apps removes the files, the shortcut and the Run value, and keeps
      `%LOCALAPPDATA%\deck`.
- [ ] Silent install and uninstall (`DeckHost-Setup.exe /S`, then `Uninstall.exe /S`) work.
- [ ] Run the installer while `Open Deck` is open. Record what happens. The installer does not check
      for a running copy, so a locked file may make the copy fail.
- [ ] `DeckHost.exe` opens without a console window and shows the Open Deck mark in Explorer. The file
      properties show the product name Open Deck and the description Open Deck.
- [ ] The window renders correctly at 100, 125 and 150 percent scaling.
- [ ] The Windows Firewall rule for TCP 47653 on the Private profile lets a phone on the same Wi-Fi
      connect (see section 4).

## 18. Checks from the polish pass that have not been run

Nothing in this section was run before the polish pass was recorded. Each item needs a real phone,
a real desktop session or real Windows.

**Phone: every page in both orientations**

- [ ] Home, Usage, Macros, Media, System, Touchpad and Keyboard in portrait and landscape on a phone about
      360 dp wide. Nothing clips, and opened pages start under the status bar with the back header; the
      home screen has the four group cards and the Settings row.
- [ ] Landscape on a short phone (height below 480 dp): the home still shows all four cards and the Settings
      row can be reached, and the page content still scrolls.
- [ ] Font scale 1.3 on Touchpad and Keyboard: the hint line and key labels do not overlap. Record any
      clipped control.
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
- [ ] In portrait with the keyboard open, the opened page keeps its back header and the keyboard
      closes back to the same destination.
- [ ] Type text, rotate the phone, and confirm the text is still in the field. Record whether the
      keyboard closes on rotation.

**Settings sheet**

- [ ] Open Settings. The Controls section is below Appearance. The **Mouse pointer speed** slider runs from
      0.5x to 2.5x and its value label updates while you drag.
- [ ] After you release the slider, close the app fully and open it again. The speed is kept.
- [ ] At 2.0x a 100 dp movement on the phone moves the PC pointer about twice as far as at 1.0x.
- [ ] Natural scroll on (the default): a two-finger move down scrolls the page content down on the
      PC, on Linux and on Windows. With it off, the direction reverses.
- [ ] Haptics on: ticks on keyboard keys, macro taps and drag-lock toggles. Haptics off: no ticks.
- [ ] Keep screen on: the screen stays awake while the home screen is open. After leaving Open Deck,
      the phone's normal screen timeout applies.

**Media keys on Linux and Windows**

- [ ] Keyboard page, MEDIA group, on KDE Wayland: Play or pause pauses a playing player, Next and
      Previous change tracks, Volume up and down change the output volume, and Mute toggles mute.
- [ ] The same six keys on Windows, with a player open.
- [ ] Record any key the desktop does not handle. The host maps the keys to uinput or SendInput, and
      the desktop decides what they do.
- [ ] The six media preset macros (Add macro, then the presets in the Macros section of Open Deck) press the
      same keys from the phone's Macros page.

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
      row with the host's reason. The rows sort after providers with data and show no empty meters.
- [ ] **Check again** on a not-available row works once, then is disabled with a countdown for the
      cooldown.
- [ ] Pull to refresh on Usage does not call not-available providers. The host log shows which providers were
      asked.
- [ ] When a live provider answers "too many requests", the refresh icon is locked, its name reads the
      host's wait, and the snackbar reads "Checked recently. Try again in Ns.".
- [ ] No "Updated ... ago" or "Next check in" line appears on the cards.

**Linux installers and the missing-library message**

- [ ] The AppImage on a system without FUSE, with `APPIMAGE_EXTRACT_AND_RUN=1`, and with FUSE.
- [ ] On a system without `libxkbcommon-x11`, the AppImage prints the missing-library message and
      exits. With a display set, it also shows the message in zenity or kdialog when one is installed.
      Record what the plain binary does on the same system: it panics.
- [ ] The tarball on a non-Debian distribution: `install.sh` runs and the menu entry starts the app.

## 19. Windows media control (not run on Windows)

The Windows media backend has been type-checked for the Windows GNU target and its pure logic is unit
tested on Linux. Nothing below has run on a Windows PC. Run these on a Windows 10 or 11 PC with the desktop
host open and a phone on the Media page.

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
- [ ] Volume: drag the thumbwheel on the phone, from any point of the wheel. The ridges follow the finger, a flick keeps coasting, a touch stops it, and a firm tick is felt at 0 and 100. Dragging while muted unmutes.
- [ ] The PC output volume (Settings, System, Sound) changes to match, and the level shown on the phone follows it.
- [ ] Mute: the phone mute control mutes the PC output and the phone shows it. Unmute restores it.
- [ ] Shuffle and repeat, where the player offers them, change on the PC and on the phone.
- [ ] Close every media app. The Media page shows no active player and no error. Starting Spotify
      again brings the player back without restarting the host.
- [ ] With the Core Audio path unavailable (for example, no default output device), the volume and
      mute controls press the media keys. Record how far each press moves the level.

## 20. Checks for the final build

These are the remaining manual checks for the final build. Items that are already listed above are
referenced, not repeated.

**Phone, every page in both orientations**

- [ ] Open the home screen, then each of Usage, Macros, Media, System, Touchpad and Keyboard in portrait
      and landscape at about 360 dp wide (section 18 has the details).
- [ ] Each page opens from its home card, and the card order follows the Pages section on the PC. A two-page
      group shows its group title and segment switch with a back chevron.

**Home at 320 dp**

- [ ] At 320 dp width, the four cards and the Settings row fit with targets at least 48 dp and nothing
      overlaps. Record any card that clips.

**Settings sheet with TalkBack**

- [ ] With TalkBack on, open Settings. The sheet's sections are read in order: Appearance, Controls, Pages and
      About.
- [ ] The Pages section is read as a list of the PC's pages. Its rows have no switches and no move actions.
- [ ] The Colour theme row is announced with the current theme name, and it opens the list of themes.

**Theme switching on the phone**

- [ ] Open Settings, then Colour theme. Pick each of the ten themes in turn. The screen restyles as each one is
      picked, with no restart.
- [ ] The selected entry shows a check and is announced as selected. The theme name and its swatches are
      readable in the list.
- [ ] Close the app fully and open it again. The last chosen theme is still applied on the first frame.

**Theme switching on the PC**

- [ ] Open the Theme dropdown in the Settings section and pick each theme. The window restyles without a restart.
- [ ] After a pick, `desktop.json` holds the new `theme_id`. Restarting the app keeps that theme.
- [ ] The Quiet buttons (Remove, Cancel, Retry and the Copy pairing link / Copy app link buttons where they
      are secondary) remain readable in each theme.

**Media page against Spotify, YouTube and Netflix**

- [ ] Linux (KDE Wayland): Spotify, a YouTube tab in Firefox or Chromium, and a Netflix tab in a browser. For each:
      title, artist or site name, artwork, play and pause, seek, next and previous. Record the result per app and
      whether seek works in Netflix.
- [ ] Windows: Spotify, a YouTube tab in Chrome, and a Netflix tab in Edge (section 19 has the details).
- [ ] Volume and mute on both systems. Record whether the volume slider or the volume keys are used, and how
      far each key press moves the level.

**Media keys and macros of each kind**

- [ ] The Keyboard page MEDIA group on Linux and Windows (section 18).
- [ ] Each macro kind (section 18): command, hotkey and url, with the run strip result.

**Checks card Fix and start at login**

- [ ] Linux: the Fix button on an account without `/dev/uinput` access, and the outcome message for a cancelled
      prompt (section 18).
- [ ] Start at login on Linux and on Windows (section 18). Record whether the window flashes.

**Remove one and remove all phones**

- [ ] With one paired phone, Remove and Remove again removes it. The card shows "Removed <name>".
- [ ] With two or more paired phones, the Paired devices card shows **Remove all**. Pressing it turns into
      `Remove all N phones?` with a Remove all button and a Cancel button. Escape cancels.
- [ ] Confirming removes every phone. The card shows `Removed N phones` for a few seconds. Every phone's next
      sign-in fails, and each shows the Forget this PC message.
- [ ] Opening the row Remove confirm cancels a pending Remove all confirm, and the other way round.

**mDNS after an IP change**

- [ ] Section 18 has the steps. Record the time from the address change to the new address appearing in the
      browser, and whether the paired phone reconnects without pairing again.

**Windows installer and uninstaller**

- [ ] Section 17 has the steps. Also check that the uninstaller removes the `Open Deck` Start Menu shortcut,
      the uninstall entry, and the `Deck Host` Run value when start at login was on.

**Usage Not available rows and the refresh lock**

- [ ] Section 18 has the steps. Record how long the refresh icon stays disabled after a rate-limited response.

**Desktop window at the minimum size**

- [ ] Resize the Open Deck window to 880 by 560. The two columns stay side by side, nothing is cut off, and
      the header label `OPEN DECK` does not overlap the Running pill. Record the widths where it becomes
      crowded.
- [ ] Resize back to 1120 by 700. The columns regain their widths, and the QR code stays the largest element on
      the right.

## 15. Web client in a real browser (pending hardware)

Headless Chromium in Docker is covered by `scripts/verify-web.sh`, which runs with a dev host.
It does not replace these steps on a real phone or PC browser. Status: **pending**. Record the
browser, the OS and the date next to each step.

1. Turn browser access on in Settings on the PC window. Scan the QR code in the PC window with the
   phone's camera app. The camera opens the browser pairing page. On Android with the app installed,
   expect the page to try the app once and the app to open and handle the pairing; otherwise expect
   the browser page to continue and pair. On iPhone, expect the browser to pair with no app attempt.
2. The first visit shows the browser certificate warning. Expect the pairing page to explain it once
   ("Your browser warned you because this PC issues its own certificate. That is normal here.") and
   not again after a reload. Open the details and continue to the page.
3. Approve the browser on the PC. Expect the grouped home screen with Monitor, Buttons, Media and
   Input cards and a Settings row. Approve the first request once and check no second request arrives
   from the browser page.
4. Open Monitor (Usage and System segments) and expect real readings. On iPhone, check that the pairing
   page showed the Add to Home Screen hint before pairing, choose Share, Add to Home Screen, open from
   the home screen, and check the page opens standalone. On a browser with full screen, press the full
   screen button in the home header.
5. Run one macro from the Buttons card or Macros page. Expect the key to show a favicon or its symbol,
   and to show that it ran or failed.
6. On the Media card or page, drag the volume wheel. Expect the volume to change on the PC.
7. Type on the Keyboard page and press Send. Expect the text to appear in the focused PC app.
8. Use the Touchpad page with one finger: move, tap, two-finger scroll, and drag past the pad edge
   while holding. Expect the pointer to move on the PC and the drag to keep going until release.
9. Run a two-page group back and forth (Input: Keyboard / Touchpad). Expect the back chevron returns
   to home and the Page hash routes (`#/usage` and so on) open the page with the back header.
10. Switch the PC layout (turn a page off) while the phone is connected. Expect the group card to
    disappear or update while the page list follows.
11. Forget this PC on the Settings page. Expect the pairing screen. Expect the PC still lists the
    browser until it is removed there.
12. Turn browser access off in Settings and reload the phone page. Expect the "off" page.

## 21. Icons, one-scan pairing, grouped home and fixes (2026-12-21, pending hardware)

Everything in this section is pending a real phone, a real phone browser and a real Windows PC.
Unit tests and the headless Chromium check cover the logic; record what actually happens beside each row.

**Favicons on the phone and PC window**

- [ ] Save a web link macro for a site whose best icon is JPEG, PNG, GIF, WebP or ICO (for example a
      news site or YouTube). Expect the site's icon on the PC window, the phone Macros page and the
      phone's Buttons card, not just on one surface.
- [ ] Save a web link macro that has no stored icon yet (edit an older macro or add a new one), then
      save it without changing the address. Expect the icon to be fetched and shown.
- [ ] Change a web link macro's address to another site and save. Expect the new site's icon after the
      fetch. Change it to a site with no usable icon and save; expect the old icon to clear to the
      text symbol.
- [ ] In the editor, press Remove icon, then Save. Expect the text symbol to stay for that editing
      session. Change the address and save; expect a fetch again.
- [ ] A site that publishes only an SVG icon keeps its text symbol. The PC window shows the plain
      message when no usable image is found.

**Scan with the camera app, app installed and not installed**

- [ ] With the Android app installed, scan the PC window's QR code with the phone's camera app.
      Expect the camera to open the `https://` browser page, the page to try `deck://pair` once, and
      Open Deck to open from that handoff (cold and while already running); the browser page stands
      down and the pairing screen waits for approval on the PC.
- [ ] Without the app installed, scan the same QR code with the phone's camera app. Expect the
      camera to open the `https://` browser page, the page's one attempt to find no app, and the
      browser to pair after approval.
- [ ] On Android with the app installed, open the browser link from the PC window in Chrome. Expect
      Chrome to hide as the app opens, and only the app's pairing request to reach the PC. If Chrome
      stays visible, expect browser pairing to continue and an "Open the app" link during the brief
      attempt.
- [ ] With the app already paired to this PC, scan a fresh QR code. Expect the app to open with the
      already-paired note and no new request. With the app paired to another PC, expect the note to
      remove the current PC in Settings first.
- [ ] Paste the `https://...#pair=...&fp=...&host=...&name=...&addr=...` link into the app's pairing
      field and into the browser page. Expect both to parse and pair. A malformed link, a short
      fingerprint or a missing name shows the plain error and no crash.

**Add to Home Screen on iPhone**

- [ ] On an iPhone, scan the QR code with the camera app. Expect the pairing page to open in Safari
      with the Add to Home Screen hint visible, and no "cannot open app" alert.
- [ ] Choose Share, Add to Home Screen, open Open Deck from the home screen, and pair the browser.
      Expect the home screen to show the grouped home without the hint.

**Certificate warning flow**

- [ ] On the first browser visit, expect the privacy warning before the pairing page loads. Open the
      details and continue to the page. Expect the pairing page's one-time sentence about the PC's
      own certificate.
- [ ] Reload the pairing page or pair again in the same browser. Expect the sentence not to appear a
      second time. Confirm the PC window's four numbered steps include the same plain sentence.

**Touchpad in Chrome with a finger**

- [ ] On a real Android phone in Chrome, open the Touchpad page and drag with one finger. Expect the
      PC pointer to move smoothly, with no dropped touch from palm rejection. Tap clicks, two-finger
      drag scrolls, and dragging past the pad edge keeps moving until release.
- [ ] On iPhone Safari, check the same touchpad moves. Record any gesture the browser claims.

**Grouped home on device**

- [ ] Open the app on a phone: expect four cards (Monitor, Buttons, Media, Input) and a Settings row,
      with no bottom bar or rail in portrait or landscape.
- [ ] Tap each card header: Monitor opens with Usage / System segments, Input with Keyboard / Touchpad
      segments, Buttons and Media open directly. Use the back chevron and the Android back button to
      return home.
- [ ] Rotate with a group page open. Expect the same group, page and selected segment to stay open.
- [ ] Turn a page off in the PC's Pages section. Expect its card or segment to disappear while the
      others stay, and an empty group to hide.
- [ ] Check the home cards update live (CPU/GPU, first macro keys, media transport) and stop
      watching streams while a group page is open.

**Web grouped home**

- [ ] Open the browser client: home route `#/` shows the four cards and Settings row with no bottom
      bar or rail, the PC name in the header, the connection dot and the full screen button.
- [ ] Open a group, switch a segment, and use the browser back button. Expect the back chevron and
      the browser back button to return to the matching page or home.
- [ ] On a wide window or tablet, expect the two-column card grid; on a phone, one column.

## 22. Power controls and Wake-on-LAN (pending hardware, 2026-12-21)

**Power controls (PC with the Windows app and a real phone)**

- [ ] Pair a phone without the power grant. Expect the System page power actions to show the disabled
      hint, and the PC to be unchanged.
- [ ] Turn on power controls for that phone in Paired devices. Expect the hint to go away.
- [ ] Power off from the phone through the confirm sheet. Expect the PC to shut down.
- [ ] Sleep from the phone. Expect the PC to suspend and wake from the keyboard or a button.
- [ ] Restart from the phone. Expect the PC to restart and the phone to reconnect after it is back.
- [ ] Turn power controls off in Paired devices while connected. Expect the phone to disconnect and the
      next power action to be refused.

**Wake-on-LAN (retired for the browser client)**

- The browser cannot send Wake-on-LAN packets, so the phone Wake button is gone. The BIOS or UEFI and
  network adapter settings still matter for any native client, but there is no phone-side check here.

**Linux (desktop session, logind)**

- [ ] Power off, suspend and restart from the phone on a Linux desktop. Expect logind to act without a
      password prompt. This is not yet run.
