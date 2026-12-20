# Web client, fixes, release pipeline

Date: 2026-12-20. Written from the owner's request. The owner opted out of questions, so every call below is a ruling.

## Intent

1. A browser version of the phone app, for people who cannot or do not want to install the Android app (iPhone, iPad, other tablets, locked-down devices). It has a full-screen button and a way back.
2. A list of fixes and design corrections the owner found while using the app, plus anything else an audit finds.
3. A README that explains the project with current screenshots, and a release pipeline with in-app update checks, so a new version reaches people through GitHub or inside the app.

## Order of work

Phase W (web client) first, then Phase F (fixes), then Phase R (README, release, updates). Inside a phase, tasks that touch different files run in parallel. Infrastructure-only tasks of Phase R (update core, CI workflows) may overlap Phase F because they touch different files.

## Rulings

### Web client
- **Served by the PC, not by a public website.** The host serves the web app over HTTPS on the same port as the WebSocket (`https://<pc>:47653/`). A page hosted on the internet cannot reach a private LAN host with a self-signed certificate, and cannot pin it. Serving from the PC keeps one origin, no cloud, no relay.
- **Certificate trust.** Browsers cannot pin the PC's certificate. The person accepts the browser's certificate warning once per browser. Documented plainly as a weaker guarantee than the app's pinning. Pairing still needs the single-use token and an explicit approval on the PC, and the approval card says the device is a browser. A setting in the PC window (`web.enabled`, on by default) switches browser access off; when off, the host answers browsers with a short "Browser access is off" page and refuses browser pairing.
- **Pairing in a browser.** The PC shows a browser link `https://<ip>:<port>/#pair=<token>` (and a QR of it; the phone's camera app opens it). The fragment is never sent to the server. A pasted link also works.
- **Keys.** The browser makes a non-extractable ECDSA P-256 key with WebCrypto and keeps it in IndexedDB. Signatures from WebCrypto are raw 64-byte `r||s`; the host accepts them in addition to ASN.1 DER (wire format unchanged, tested). Public keys are SPKI DER as before.
- **Origin check.** A WebSocket upgrade that carries an `Origin` header must match the host's own `https://<host>:<port>`; otherwise it is refused. Native clients send no Origin.
- **No dependencies.** Plain ES modules, no bundler, no npm packages, no CDN, no external fonts, no analytics. Fonts are the bundled Funnel and Martian files converted to WOFF. A strict Content-Security-Policy. Protobuf is encoded and decoded by a small schema-driven codec generated from `deck.proto`; Rust golden fixtures keep it byte-compatible.
- **Parity.** Pages: Usage, System, Macros, Media (with the volume thumbwheel), Keyboard, Touchpad; Settings with colour theme, connection, PC name, forget this PC, full screen. The page list follows the PC layout like the app. Browser limits are stated in the UI and docs: no vibration on iOS, full screen is not available for web pages on iPhone (a hint to add to the Home Screen is shown), pull to refresh is app-drawn.
- **Full screen.** A button toggles the Fullscreen API where it exists, with an exit button; the manifest uses `display: standalone` with `fullscreen` preference so "Add to Home Screen" launches without browser chrome.

### Fixes
- **Site icons for web macros.** The PC fetches the site's icon when the macro is saved (apple-touch-icon first, then the largest `rel=icon`, then `/favicon.ico`), validates it by magic bytes and a 64 KiB cap, and stores it in the data dir. No third-party icon service. The phone gets `icon_hash` in the catalog and fetches the image on demand (additive proto: a field on `Macro` and a request and response pair, same pattern as media artwork). The text symbol stays as the fallback.
- **Duplicate devices.** Approving a pairing whose device name matches an existing device replaces that entry (the old key is revoked); the approval card says so. The device list shows "last seen"; if older duplicates already exist, one button removes them.
- **Idle media source.** A player with no title and a stopped state is not a source. With nothing playing the page says so and shows no player pill.
- **Stuck toast on the phone.** Found by reproducing: the run strip or a snackbar for link and program macros never clears. Fixed with a time-bound state machine and a unit test.
- **Equal-height cards** in Usage and System rows on the phone, in landscape and in two-column portrait, and in the web client.
- **Desktop identity and navigation.** A fixed left sidebar in every section and every window width (icons only below 860 px), never moving. Jargon and decorative status pills removed; status is one dot and a word. A keycap-inspired visual language in the Open Deck brand. Faster scrolling.
- **Connect page.** Larger QR (fills the right panel in narrow windows with the link details below it), the pairing link is hidden behind a Copy button.

### Release and updates
- **Version source.** One `VERSION` file, read by a script that updates Cargo, Gradle and the web constants and checks they agree in CI.
- **Update check.** The PC app asks the GitHub Releases API for the latest release (on start, then every 24 hours, and on a "Check for updates" button in Settings). A newer version shows a dismissible banner in the window and a row in Settings. The phone app has the same check in Settings, About, and opens the release page for the APK. Nothing installs without a click.
- **Update integrity.** Each release has `SHA256SUMS` and `SHA256SUMS.sig`, an ECDSA P-256 SHA-256 signature made in CI with a private key kept in a repository secret. The app embeds the public key (P-256 via the `p256` crate already in the tree) and installs only an asset whose hash is in a correctly signed `SHA256SUMS`. Linux AppImage: download, verify, atomically replace the running AppImage file, ask to restart. Windows: download the per-user installer, verify, run it after the person confirms. Linux `.deb` and tarball installs only link to the release page.
- **No publishing without the owner.** Workflows, scripts and docs are written and tested locally. Pushing, tagging, creating a release and changing repository visibility wait for the owner's explicit go-ahead. A private repository cannot serve anonymous downloads or API reads: the app shows "Couldn't check for updates" until the repository is public; the owner decides when.

## Non-goals
Accounts, cloud relay, a public hosted copy of the web app, auto-install without a click, an app-store listing, a service worker (not possible over a self-signed certificate).
