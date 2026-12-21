# Open Deck

<p align="center">
  <img src="docs/brand/open-deck-lockup-on-ink.png" alt="Open Deck" width="600">
</p>

Open Deck turns your phone into a small control panel for your PC. It shows how much of your AI tool
limits you have used, how busy the PC is, and what is playing. It runs your macros (saved buttons that
open a program, a web page, a key combination or a script), controls media, and works as a touchpad and
keyboard. It was made because a phone on the desk is a handy place to check and control a PC without
getting up. It works only on your own network: there is no account, no cloud service and no relay.

Open Deck has two parts. The **PC app** runs on Windows or Linux and is where you make macros and choose
the pages. The **phone app** runs on Android. If you do not want to install the phone app, the PC app also
serves a **browser version** that works in any modern browser on the same network.

> **Status: private prototype.** Version 0.1.0 is built and tested in several ways, but no release has been
> published yet, and the Windows app has not been run on a real Windows computer. See
> [Verification](#verification) and [Known limitations](#known-limitations) before you rely on it.

## Features

<table>
<tr>
<td align="center"><img src="docs/screenshots/desktop-connect.png" alt="The Connect section of the Open Deck PC window with the pairing QR code" width="440"><br><sub><b>Connect.</b> Scan this code with the phone to pair it.</sub></td>
<td align="center"><img src="docs/screenshots/desktop-macros.png" alt="The Macros section of the PC window with three example macros" width="440"><br><sub><b>Macros.</b> Made on the PC, shown on every paired phone.</sub></td>
</tr>
</table>

- **Usage limits.** Claude, OpenCode Go and Antigravity show how much of each limit you have used and when
  it resets. The PC asks the providers only while a phone is on the Usage page.
- **System readings.** CPU load and temperature, GPU where the PC reports one, memory, disk space and network
  speed. Linux reads hardware sensors directly. Windows reads LibreHardwareMonitor when it runs with its web
  server turned on.
- **Macros.** Four kinds: a program, a web link, a key combination and a script. A phone sees only a macro's
  name, icon and colour. Commands and script text stay on the PC. A web link macro shows its site's icon on
  the PC, the phone and the browser; the PC converts the icon to PNG when you save the macro or
  change its address.
- **Media.** Shows the title, artist, artwork and position of what the PC is playing, with play, pause, next,
  previous, seek, shuffle, repeat, volume and mute.
- **Touchpad and keyboard.** Pointer movement, clicks, two-finger scrolling, drag lock, text entry, special
  keys, shortcuts and media keys.
- **One scan to pair.** Scan the QR code with the phone camera: the camera opens the browser pairing page.
  On Android with the app installed, the page tries the app once and the app opens and pairs; otherwise the
  browser pairs. On iPhone the browser pairs directly. Each pairing still needs your approval on the PC.
- **Grouped remote home.** The phone app and the browser client open on four cards for Monitor, Buttons, Media
  and Input, with live readings, macro keys, media controls and shortcuts, plus a Settings row. The pages open
  from the cards with a back button, and the PC's page choices and order still apply.
- **Pages you choose.** The Pages section on the PC turns pages on or off and sets their order. The phone
  follows that layout.
- **Ten colour themes.** Deck is the default. Each device keeps its own choice.

<table>
<tr>
<td align="center"><img src="docs/screenshots/phone-usage.png" alt="Usage page on the Android phone" width="200"><br><sub><b>Usage</b></sub></td>
<td align="center"><img src="docs/screenshots/phone-system.png" alt="System page on the Android phone" width="200"><br><sub><b>System</b></sub></td>
<td align="center"><img src="docs/screenshots/phone-keyboard.png" alt="Keyboard page on the Android phone" width="200"><br><sub><b>Keyboard</b></sub></td>
</tr>
<tr>
<td align="center"><img src="docs/screenshots/web-macros.png" alt="Macros page in the browser version, 390 by 844" width="200"><br><sub><b>Macros</b> in the browser</sub></td>
<td align="center"><img src="docs/screenshots/web-media.png" alt="Media page in the browser version with the volume wheel" width="200"><br><sub><b>Media</b> in the browser</sub></td>
<td align="center"><img src="docs/screenshots/web-settings.png" alt="Settings sheet in the browser version" width="200"><br><sub><b>Settings</b> in the browser</sub></td>
</tr>
</table>

The phone screenshots are from one Android phone with the PC's own readings. The Macros, Media and Settings
browser screenshots use simulated data and example names, not a real PC.

## Get started in 5 minutes

1. **Download.** Open the Releases page of this repository and download the files for your system. A
   release has not been published yet, so this step applies once one is.
2. **Install the PC app.**
   - **Windows 10 or 11:** run `DeckHost-Setup.exe`. It installs for your user only and needs no administrator
     rights. Open Open Deck from the Start menu.
   - **Linux:** use the AppImage (`DeckHost-x86_64.AppImage`): make it executable with `chmod +x` and run it.
     On Debian, Ubuntu or Mint, `sudo apt install ./deck-host_<version>_amd64.deb` also works.
3. **Install the phone app.** Download the Android APK from the same release and open it on the phone. Android
   asks you to allow installs from the app you opened it with. Allow that once, then install.
4. **Pair.** Open Open Deck on the PC and keep the window open. It shows a QR code. Scan the code with the
   phone's camera app: the camera opens the browser pairing page. On Android with the phone app installed,
   the page tries the app once and the app opens and pairs; otherwise the browser pairs. Then click
   **Approve** on the request in the PC window. Nothing is paired until you approve it.
5. **Use it.** Make sure the phone and the PC are on the same Wi-Fi. The Usage page should fill in within a few
   seconds.

If you would rather not install the phone app, use the browser version instead. See
[Use it in a browser](#use-it-in-a-browser).

## Make your first macro

![The Macros section of the PC window](docs/screenshots/desktop-macros.png)

1. In the Open Deck window, open **Macros** and click **Add macro**.
2. Choose a kind (**Program**, **Web link**, **Key combination** or **Script**), then give it a name and fill in
   what it should run or open.
3. Click **Save**. The button appears on every paired phone straight away. Tap it on the phone's Macros page.

Macros run only on the PC, and only when a paired phone asks for them. Read each script before you save it.

## Use it in a browser

The PC serves the phone pages on the same address and port as the phone app, so any browser on the same network
can open them. There is nothing to install. Scan the QR code in the PC window with the phone's camera app, or
use **Copy pairing link** in the PC window. If the Android app is installed, the page tries the app
once and stands down if the app opens; otherwise pairing continues in the browser. On iPhone the camera opens
the browser directly.

- **The certificate warning.** Open Deck makes its own certificate on your PC, and browsers do not trust it, so the
  browser warns once. The connection is encrypted, but the browser cannot check that it is your PC, so continue only
  from a link you have just opened from the Open Deck window. The PC window's pairing steps, the browser pairing
  page's first visit and the setup guide all explain this warning in plain words.
- **Full screen.** The full screen button in the home header hides the browser's address bar where the browser
  allows it. On iPhone, full screen for a web page is not available, so the pairing page shows how to use
  **Add to Home Screen** in the Share menu and open Open Deck from the home screen instead.
- **Limits.** The PC must be running and reachable. iPhone browsers do not vibrate, and the page draws its own pull to
  refresh. Keyboard and touchpad input use the browser's own events: on the touchpad, use one finger and keep it on
  the pad, and two fingers to scroll. Full details are in
  [docs/setup.md](docs/setup.md#use-open-deck-in-a-browser).

## Updates

- The PC window checks GitHub about once a day while it is open, and shows a banner when a newer version exists.
  You can also press **Check for updates** in **Settings**.
- The phone app checks in its Settings and About screens, and opens the release page for a new APK.
- Every release has a signed list of file checksums. The PC app installs an update only after the signature and
  the file's checksum both check out, and only after you click **Update**.
- In a build where the update key has not been set up, the window says **Updates aren't set up in this build**
  and nothing is downloaded.

![The Updates group in Settings](docs/screenshots/desktop-settings-updates.png)

## How it works

```text
  Android phone app ─┐                              ┌─ browser (same pages)
                     │  one encrypted connection    │
                     │  on your Wi-Fi (TLS 1.3)     │
                     ▼                              ▼
        ┌──────────────────────────────────────────────┐
        │ Open Deck on the PC (host)                    │
        │  usage limits   hardware readings   media    │
        │  macros         touchpad and keyboard input  │
        └──────────────────────────────────────────────┘
                     │
                     ▼
        Open Deck window: Connect, Macros, Pages, Settings
```

The phone or browser checks the PC's certificate on every connection, and the PC checks each device's key. Provider
logins stay on the PC. See [docs/protocol.md](docs/protocol.md) for the wire format.

## Privacy and security

- **Your network only.** Open Deck has no account and no relay. The only outside requests are the daily update check
  to GitHub and the one request to a site when you save a web macro, to fetch its icon.
- **Credentials stay on the PC.** Provider tokens and keys, and anything you type, are never sent to a phone or
  written to a log.
- **Pairing needs your approval.** Each pairing uses a single-use code, and the PC asks you to approve it. Each phone
  or browser has its own key, and what it may do is granted per device.
- **The phone checks the PC.** The app pins the PC's certificate from the QR code, whether it pairs from the app
  link or the browser link. Browsers cannot pin it, which is why they warn once.
- **Macros run without a shell.** A program macro runs with a fixed list of arguments. A phone can run a macro but
  never sees or changes its command.

Details are in [docs/security.md](docs/security.md).

## Troubleshooting

- **The phone cannot find the PC.** Check that both are on the same Wi-Fi network, not a guest network. Some routers
  block devices from talking to each other, which stops discovery; the saved address can still work.
- **The firewall blocks the connection.** Allow TCP port 47653 on private networks. Allow UDP port 5353 as well if you
  want the phone to find the PC on its own. The Checks card in the window shows the command to open the port on
  Linux with `firewalld` or `ufw`. See [docs/setup.md](docs/setup.md#4-windows-firewall-private-network-only).
- **Mouse and keyboard do not work on Linux.** The phone can still pair and read data without input access. In the
  Checks card, click **Fix** and approve the system prompt once. It adds a udev rule that gives your user access to
  `/dev/uinput`. See [docs/setup.md](docs/setup.md#linux-the-fix-button-input-access).
- **The browser shows a certificate warning.** This is expected. See [Use it in a browser](#use-it-in-a-browser).
- **Usage shows Not available.** The provider is not installed or not signed in on the PC. The row gives the reason.

More help is in [docs/setup.md](docs/setup.md#7-troubleshooting).

## Known limitations

- **No release yet.** Version 0.1.0 has not been published, and there is no store listing and no code signing
  certificate for Windows.
- **Windows has not run on Windows.** The Windows app was checked under Wine, which is not Windows. Firewall prompts,
  media, media keys, keyboard input, power actions and Wake-on-LAN are unverified on a real Windows computer.
- **Power controls and Wake-on-LAN are not run on hardware.** The Windows power path was type-checked only. No real
  Wake-on-LAN packet was tested, and the Linux logind path has not run on a real machine. See
  [docs/smoke-test.md](docs/smoke-test.md).
- **Linux desktops.** The Linux packages were started in headless containers on several distributions. No desktop
  session was used, so the Fix prompt and tray behaviour are untested.
- **Phone checks are on one phone.** The phone app was looked at on one OnePlus phone, in portrait and landscape, for
  some screens only. Other phones and screens are not checked.
- **Linux keyboard text.** Text typed on a Linux PC is limited to US-layout printable ASCII, plus newline and tab.
- **Media depends on the player.** Titles, artwork and controls come from what each player publishes. Some streaming
  sites refuse seeking.
- **Usage sources can change.** Provider data comes from the providers' own tools and endpoints, which can change.
  When data is old, the row says so and never shows invented numbers.
- **Site icons.** The PC converts JPEG, GIF, WebP and ICO icons to PNG when it saves a web link, so non-PNG
  icons are no longer rejected. A site that offers only an SVG icon, blocks the fetch or has no usable icon
  keeps the text symbol, and phones never contact the site.
- **Grouped remote home.** The grouped home is checked by JVM and Node tests and in headless Chromium. It has
  not yet been looked at on a real phone.
- **Touchpad drag lock.** If the connection drops while a drag is held, the left button may stay down on the PC.
  Tap **Left** once after reconnecting to clear it.
- **Saving macros rewrites the file.** Comments written by hand in `macros.toml` are lost on the first save from the
  window. The old file is kept as `macros.toml.bak`.
- **Browser client.** It is checked in headless Chromium only. Real phone browsers have not been checked for
  touch input, the iPhone Add to Home Screen hint, the one-scan handoff from the camera, or the certificate
  warning flow.

## Verification

What has been run, and where the record is:

- The full local check on 2026-12-21: Rust format, lint and workspace tests (957 tests, including the
  site icon conversion, one-scan pairing links and the page layout), the Windows cross-target checks, the
  web client's Node tests (435 tests) and the Android unit tests (592 tests in 59 classes; Gradle reused
  the build from the Android grouped-home commits) with the debug APK (36,806,364 bytes, SHA-256
  `3d75669b884caf414965afa2b43654479e3d9c81dc4d5e0496c9839b8739f2dd`).
- The web client's browser check in headless Chromium inside Docker (`scripts/verify-web.sh`) on 2026-12-21,
  one green run: 3 origin checks, 15 pairing and page checks (including the media volume wheel, a
  finger-sized touchpad contact and the grouped home) and 2 layout checks.
- The full local check on 2026-12-20: Rust format, lint and workspace tests (929 tests, including the
  host's loopback TLS tests for pairing, scopes, watch streams and input), the Windows cross-target
  checks, the web client's Node tests (400 tests) and the Android unit tests (592 tests) with the debug APK.
- The web client's browser check in headless Chromium inside Docker (`scripts/verify-web.sh`), five green
  runs on 2026-12-20, including the media volume wheel.
- The Linux packages were started in unprivileged containers with a virtual display on eight distributions
  (31 rows green). Results are in [docs/compatibility.md](docs/compatibility.md).
- The Windows executable and its installer were run under Wine. Nothing has run on real Windows.
- The built binary served the browser client over TLS in a throwaway container: the web index with its
  security header, `version.json`, and 404 for unknown paths.
- The release asset pipeline was rehearsed locally end to end with a throwaway signing key
  (`scripts/release-dry-run.sh`). The GitHub workflows themselves have never run.
- The desktop window was captured under a virtual display in a container. Nothing was clicked on a real desktop.
- The phone app was installed on one OnePlus phone and looked at for the pages in the screenshots above. The
  grouped remote home, the favicon keys, the one-scan pairing handoff and the touchpad fix are covered by tests
  and the headless browser check; they have not been checked on a real phone yet (see
  [smoke-test.md](docs/smoke-test.md)).

The full dated record, and what is still to be checked by hand, is in
[docs/compatibility.md](docs/compatibility.md), [docs/ui-review.md](docs/ui-review.md) and
[docs/smoke-test.md](docs/smoke-test.md).

## Build from source

Requirements: Rust stable (1.100.1 is pinned), JDK 17, Android SDK platform 36 with build-tools 36.0.0, and Node 22 for
the web tests. Docker is used for the Linux packages and the browser checks.

```bash
export PATH="$HOME/.cargo/bin:$PATH"

# Rust format, lint and tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Everything in one go (Rust, Windows target check, Android tests and APK)
./scripts/check.sh

# Web client tests
node --test 'web/test/**/*.test.js'

# Desktop artifacts: Linux AppImage, .deb, tarball, Windows exe and installer
./scripts/build-desktop.sh --no-smoke

# Android tests and debug APK
cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon

# A development host with simulated readings, for trying the pages without providers
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

Build outputs go to `dist/` and `target/`, which are not committed. The full command list is in
[AGENTS.md](AGENTS.md#commands). The guides are in [docs/](docs/):
[setup](docs/setup.md), [security](docs/security.md), [protocol](docs/protocol.md),
[development](docs/development.md), [releasing](docs/releasing.md), [compatibility](docs/compatibility.md),
[UI review](docs/ui-review.md) and [smoke test](docs/smoke-test.md).

## Contributing

This is a private project run by its owner. Read [AGENTS.md](AGENTS.md) before you change anything. It sets out
the layout, the frozen toolchains, the security rules and the test gates, and [docs/development.md](docs/development.md)
explains the workflow. Keep each change focused, add a test for each behaviour change, and run the gates before you
report that a change works.

## Licence

There is no licence file in this repository yet, so no licence is granted. Ask the owner before you copy, reuse or
redistribute any of this code.
