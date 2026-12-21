# Grouped remote home: navigation redesign (design)

Date: 2026-12-21. From the owner: the bottom bar has become cluttered with six pages plus
Settings and does not suit that many pages; navigation should stop crowding and scrolling, and
stay out of the way. The owner approved direction A ("grouped remote home") on 2026-12-21 after
mockups v1 to v3 (v3 showed the real favicons, the app's fonts and the macro key design), and
asked for sharper border radii ("Border radius and all can be a bit sharper tho current ones seem
too rounded").

## Current state

`DeckShell` (`android/.../ui/shell/DeckShell.kt`) stacks the page content over `DeckTabBar` in
portrait, or beside `DeckRail` in landscape. Both list the PC-owned pages from `PageLayout.resolve`
plus Settings (the rail scrolls and fades on short screens; the tab bar clips labels). The web
client mirrors the same pattern in `web/public/js/ui/nav.js` (`navMode`, bottom bar or rail).
With six pages plus Settings the bar is the most crowded thing on the screen.

## Goals

1. Navigation never crowds or scrolls: a home screen with four group cards and one Settings row.
2. Every page stays one tap from home and opens full screen with a back chevron; two-page groups
   use a segment switcher instead of a bar.
3. The home is a remote, not a menu: live previews and quick actions on the cards (monitor
   readings, first macro keys with their favicons, media transport).
4. The PC-owned page layout is respected: disabled pages and empty groups stay hidden, order
   follows the layout.
5. Sharper radius family across the Android app and the web client, per the owner's request.
6. The web client follows the same pattern so phone app and browser feel alike.

## Non-goals and anti-goals

- No new pages, no new wire fields or streams: the home uses the existing system, macros and
  media streams.
- No change to Settings content, pairing, connection handling, pull-to-refresh on pages, notices,
  keep screen on, or the desktop window.
- No new dependencies.
- No bottom bar and no rail anywhere, in either orientation.

## The design

### Groups

Fixed by page type, in this membership:

| Group | Pages | Opens as |
|---|---|---|
| Monitor | Usage, System | group page with a Usage / System segment switcher |
| Buttons | Macros | straight to the Macros page |
| Media | Media | straight to the Media page |
| Input | Keyboard, Touchpad | group page with a Keyboard / Touchpad segment switcher |
| Settings | not a PC page | the existing Settings sheet, from a quiet row at the bottom |

Group order follows the position of the group's first enabled page in the PC layout; pages inside
a group keep their layout order. A group with no enabled page is hidden. When no page is enabled
at all, the existing empty state (with its open-settings action) shows instead.

### Home destination

- Header: the PC name and the existing connection indicator (live dot and its states).
- Monitor card: title and chevron; two chips from the system snapshot: CPU usage percent with a
  bar, GPU temperature with a bar (and fan when present). Before the first snapshot: "--".
- Buttons card: title, a "<n> macros" caption (hidden at zero) and up to four macro keys, built
  like the Macros page keys (square, radius 8 after the sharper family, favicon or glyph, label
  below, lime dot when a macro asks to confirm). Tapping a key runs it; confirm macros open the
  same "Run <label>?" dialog. The header and chevron open the group.
- Media card: title and a caption (the track title, or "Nothing playing"); a transport row
  (previous, play/pause, next) acting directly, with the same enabled rules as the Media page.
- Input card: title and chevron; two chips, Keyboard and Touchpad, that open the group with that
  segment selected.
- Settings row: "Settings" with the short caption "theme, haptics, updates"; opens the existing
  Settings sheet.

### Opened group page

- Header: a back chevron (content description "Back") and the title: the group title for
  two-page groups (Monitor, Input) with the segment switcher under it; the page title for
  single-page groups (Macros, Media) without segments.
- The page content below is the existing page, unchanged (pull-to-refresh, notices, sections).
- Back returns to Home. Android system back from a group page returns to Home; on Home it does
  the default root behaviour.
- Rotation keeps the destination (home, group, selected segment) via saved state.

### Landscape and tablets

The home uses a two-column card grid when the width allows (about 600 dp and up) and one column on
phones. Opened pages fill the screen with the same back header. No rail.

### Streams

Home watches the system, macros and media streams while it is the active destination; opening a
group page switches to that page's streams exactly as today (`streamsFor`); returning to Home
switches back; disconnect clears everything (existing `controller.watch` semantics).

### Sharper radius family (owner request)

Android `DeckShapes` (`ui/theme/Dimensions.kt`):

| Token | Now | New |
|---|---|---|
| card, tile | 22 | 16 |
| sheet (top) | 28 | 20 |
| trackpad | 28 | 20 |
| tray | 20 | 14 |
| dialog | 24 | 18 |
| control, field, segment, inset | 16 | 12 |
| banner | 14 | 10 |
| key | 12 | 8 |
| badge | 8 | 6 |

Web (`web/public/css/tokens.css`): the same mapping with value-named tokens: `--r-12` becomes
`--r-8` (8 px), `--r-16` becomes `--r-12` (12 px), `--r-22` becomes `--r-16` (16 px), `--r-28`
becomes `--r-20` (20 px), with every usage updated. The desktop window is unchanged.

### Web client (same pattern)

The web nav (bottom bar or rail with pages, Settings and the full screen button) is replaced by the
same grouped home: a Home route (`#/`) with the same group cards fed by the store's live data
(system values, macro keys with favicons, media transport) and opened groups with the back header
and segments. Settings stays the existing sheet, reachable from the home row and still at
`#/settings`. The full screen button moves into the home header (and stays in the Settings sheet
entry); the iPhone Add to Home Screen hint on the pairing landing is unchanged. Page hash routes
(`#/usage` and so on) keep working, so the browser back button and existing links behave.

## Residuals, stated plainly

- The new home is verified by JVM and Node tests and a debug build here; no real-device look at
  the redesigned screens (smoke list row).
- Mockup v3 was static HTML; the real build uses Compose and the actual tokens.
- Removing the tab bar and rail deletes the helper code and tests that only served them
  (TabBarSizing, TabLabelFit, RailFit, RailScrollHint and their tests); shared pieces
  (connection indicator and banner, notice visuals) stay.
- The web client's rail/nav helpers and their tests are replaced the same way.

## Tests

- Android pure model tests: groups from a page layout (order, hidden disabled pages and groups,
  empty state, single-page versus two-page groups, default selection), home card model (first
  four macros in order, media transport state, monitor formatting), streams for home, destination
  state transitions including back.
- Android gate: `./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`.
- Web pure model tests: groups from the page list, home card state, segment routing and the home
  route; existing router and shell tests updated; `node --test 'web/test/**/*.test.js'`.
- Full gates in the final task of the plan: `./scripts/check.sh` and `./scripts/verify-web.sh`.
