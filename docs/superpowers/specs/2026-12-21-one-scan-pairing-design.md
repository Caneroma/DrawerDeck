# One-scan pairing (design)

Date: 2026-12-21. From the owner: scanning the pairing QR should be all a person does. The phone
decides: app installed, pair through the app; app missing, pair through the browser. Both paths
automatic.

## Current state

The desktop Connect page QR encodes the app-only link `deck://pair?v=1&host=<id>&name=<pc
name>&addr=<ip:port>&fp=<sha256>&token=<hex>` (`crates/host` builds it; the Android
`PairingPayload.kt` parser consumes it strictly, with the certificate fingerprint for pinning).
Three problems:

1. The Android app registers no `deck://` intent filter (the manifest has only MAIN/LAUNCHER), so
   the phone's own camera app cannot open it. The link only works pasted or scanned *inside* the
   app's pairing screen.
2. A phone without the app gets nothing from a `deck://` QR: camera apps do not open unknown
   schemes.
3. The browser pairing link (`https://<ip>:<port>/#pair=<token>`) exists and the web client
   accepts it, but it is not what the QR shows, and nothing hands a browser session over to the
   app when the app exists.

## Goals

1. One QR, one scan, any phone camera: with the app installed, the app opens and pairs; without
   it, the browser opens and pairs. No choice presented to the person scanning.
2. The app keeps its strict pairing validation and certificate pinning on either path.
3. Paste still works: the app's pairing field and the web client accept both link forms.

## Non-goals and anti-goals

- No change to the pairing gates: single-use token, fresh device signature, explicit owner
  approval on the PC. No new trust in the handoff: the browser page only forwards fields the QR
  already carried.
- No new wire protocol fields (the pairing flow itself is unchanged; only the link format and
  who opens it).
- No account, cloud, or public site: the link points at the PC on the LAN, as today.

## The fix

1. **The QR carries the browser pairing link with the app payload inside**
   (`crates/host` link building + `crates/desktop` Connect page):
   `https://<ip>:<port>/#pair=<token>&fp=<fingerprint>&host=<host id>&name=<pc name>&addr=<ip:port>`
   (repeat `addr` for each address the PC offers). The web client ignores keys it does not know,
   so the token-only form keeps working. The QR tile sizing already adapts its module count; the
   builder checks the denser payload stays comfortably scannable at the rendered sizes.
2. **The web page hands off to the app once, automatically, and stands down if the app takes over**
   (`web/public/js`): when the page lands with a pair fragment that carries the app fields *and the
   device looks like Android* (`shouldAttemptHandoff`, a plain user-agent gate; iPhone, iPad and
   desktop skip the handoff entirely so Safari never shows a cannot-open alert, and browser pairing
   starts immediately there), the page builds the `deck://pair?...` link from the fields and
   navigates to it once. During a short settle window (about 1.5 seconds) the page watches its own
   visibility: if the page is hidden, the app opened and took over the single-use token, so the page
   stands down and shows a quiet note that the app is pairing; it never sends its own pairing
   request. If the page stays visible to the end of the window, no app took it, and the browser
   pairing continues automatically. A plain "Open the app" link is visible during the window as a
   fallback for browsers that block the automatic attempt; tapping it is the only manual step anyone
   ever needs, and pairing still continues on its own if nobody taps it.
3. **The app becomes a system handler and reads both forms** (`android/`):
   - `MainActivity` gains a `deck://pair` intent filter (VIEW, BROWSABLE) with `singleTop`, and
     routes an incoming pairing link into the pairing screen, on cold start and through
     `onNewIntent`.
   - When the app is already paired: a link for the same PC opens the app with a plain
     "already paired with this PC" note, and a link for a different PC shows a plain note to remove
     the current PC in Settings first. There is no silent replace and no new confirmation flow.
   - The pairing input path (paste and in-app camera scan) accepts both the `deck://pair?...`
     form and the new `https://...#pair=...&fp=...&host=...` form, with the same strict
     validation and the same `PairingPayload` result, so pinning works from either.
4. **The Connect page shows one QR** (`crates/desktop`): the phone/browser QR toggle is removed;
   the one QR encodes the browser pairing link. Two Copy buttons stay: "Copy pairing link" copies
   the `https://` form, "Copy app link" copies the `deck://` form (both carry the same token). The
   CLI pairing panel prints both links (it currently prints only `deck://`).

## Residuals, stated plainly

- An iPhone cannot be a pairing target for the app link (there is no iOS app); on iPhone the
  scan lands in the browser, which is the intended path there, and no handoff is attempted.
- The fragment carries every advertised address, never trimmed, so the app always has the full
  list to try; the QR gets denser on multi-address PCs, which the tile sizing absorbs.
- The automatic handoff depends on the browser allowing a scheme navigation without a tap.
  Chrome-family browsers do; the visible "Open the app" fallback link covers the rest. The real
  behavior lands on the manual smoke list with the camera scan and the intent.

## Tests

- Host/desktop: link-building unit tests for the new fragment form (escaping of the PC name,
  multiple addresses, the fp), and the Connect page still renders the QR from that string.
- Web: pure-function unit tests for building the `deck://` handoff link from a fragment and for
  the settle rule; the existing pairing checks keep passing.
- Android: JVM tests for the https-form parser beside the existing `deck://` parser tests
  (valid, malformed, wrong fingerprint length, missing keys), and for the intent routing helper.
- Full gates at the end: `scripts/check.sh` plus `verify-web.sh`.

## Left to the builder

- Where the https pairing link is generated today (host side), so the new fragment reuses that
  address choice rather than inventing one.
- The exact settle delay for the handoff (about 1 to 2 seconds; short enough to feel automatic,
  long enough for the intent to fire).
- Hint wording on the web page during the handoff attempt, in the project's plain style.
