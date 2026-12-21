# Open Deck UI review

> **Android app removed (2026-12-21).** The phone screens below that were drawn for the Android app are
> history. The browser client, served by the PC, is the phone and tablet client and uses the same tokens.

This file describes the current design of the browser client and the PC app, both called Open Deck.
The earlier passes are kept under [Previous passes](#previous-passes) at the end. Where a value
changed, the section above is the reference.

## Brand

- **Mark.** The Open Deck mark is the owner's artwork, processed by `scripts/process-brand.py`. It is a
  cream rounded square with a circular cut-out and a lime corner at the top right with a small corner
  bracket. The cut-out and the bracket are transparent, so the mark takes the background behind it. The
  mark keeps its own colours in every theme.
- **Lockup.** The mark with the `Open Deck` wordmark in cream. `packaging/brand/open-deck-lockup.png` is
  transparent, so it is meant for a dark background. The README shows it on an ink panel from
  `docs/brand/open-deck-lockup-on-ink.png`.
- **Name.** The phone app and the PC app are both Open Deck. The PC window title, its header label `OPEN DECK`, and the
  Start Menu and menu entries use the same name. File names, commands, package and URI identifiers keep their earlier
  names.
- **Launcher and notification icons.** The adaptive launcher icon uses the `#0B0C0A` background and the
  mark as its foreground, with a monochrome layer for themed icons. The notification icon is a white
  silhouette in five densities.
- **In the app.** The pairing screen shows the lockup. The in-app mark is drawn from the processed PNG.
  The desktop header uses the 256 px mark, and the window icon uses the same bytes.
- Brand files and their checks are described in [brand.md](brand.md).

## Palette

The values below are the Deck theme, the default. They are the tokens in
`scripts/data/palettes.json` (the `deck` theme) and `crates/desktop/src/palettes.rs`. On the phone
every token is theme driven: `Color.kt` exposes each name as a getter that reads the active palette, so
the names in call sites do not change when the theme changes.

| Role | Hex | Used for |
|---|---|---|
| Ink | `#0B0C0A` | Screen background, launcher icon tile |
| Well | `#0D0E0B` | Inset wells, the pairing link well |
| Surface | `#151613` | Cards, bars, sheets |
| Raised | `#1C1D19` | Raised controls and keys |
| Highest | `#262721` | Pressed and selected surfaces |
| Text cream | `#F3F1E8` | Primary text |
| Soft text | `#D5D3C8` | Body text on the desktop |
| Muted | `#A3A599` | Secondary labels |
| Faint | `#8A8C80` | Tertiary labels |
| Accent lime | `#DAFA9C` | "Act here" and "live" (the text on lime is `#0B0C0A`) |
| Hairline | cream at 10 percent | Separators |
| Strong hairline | cream at 20 percent | Stronger separators |
| Outline | cream at 40 percent | Border of quiet buttons and keys (3:1 on each surface) |
| Success | `#4ADE80` | Connected and OK states |
| Warning | `#FBBF24` | Warnings, amber temperatures, the pairing request |
| Danger | `#F87171` | Deny, Remove, errors, hot temperatures |
| Info | `#60A5FA` | Informational states |
| Scrim | ink at 80 percent and 70 percent | Behind the camera view and sheets |

The lime accent is also used on the selected tab in the phone's tab bar and on its indicator. That is
outside the "act here" and "live" rule. It is listed under open decisions.

Contrast is checked by `web/test/ui/palettes.test.js` (Node tests) and by `palettes::tests` (desktop), using
WCAG relative luminance. Every theme must pass these rules:

- Text, muted and faint reach 4.5:1 on background, surface and raised.
- Accent reaches 4.5:1 on background and surface. On-accent reaches 4.5:1 on accent.
- Success, warning, danger and info reach 4.5:1 on surface. Danger also reaches 4.5:1 on raised.
- Neutral text reaches 4.5:1 on the pressed fill (highest).
- Accent text and icons (`DeckAccentLabel`) reach 4.5:1 on background, surface and raised. Fills, meters,
  indicators and borders keep the accent itself and need 3:1.
- Outline reaches 3:1 on background, surface and raised.
- Highest is at least 1.1:1 against raised, so a pressed fill is visible.

Corner radii. The family is 12, 16, 22 and 28. Cards and tiles use 22, sheets use 28 at the top, quiet
buttons and keys use 12. The Android tray (20), dialog (24), desktop card (18) and desktop chip (13) sit
outside the family and are listed under open decisions.

Press feedback. Pressed controls scale to 0.97 with a 90 ms ease-out tween and no bounce. On Android this is
`Modifier.pressScale`. On the desktop the pill buttons scale to 0.97 while the pointer is down. Reduced
motion turns the animation off.

## Colour themes

Every theme is dark. There is no light theme. A theme is a full palette: background, surface, raised,
highest, well, text, muted, faint, accent, accent dim, on-accent, the four semantic tones and the outline
alpha. Hairline, strong hairline, outline, camera scrim and sheet scrim are derived from those fields.

| Id | Name |
|---|---|
| `deck` | Deck (default) |
| `github-dark` | GitHub Dark |
| `github-dimmed` | GitHub Dark Dimmed |
| `catppuccin-mocha` | Catppuccin Mocha |
| `dracula` | Dracula |
| `nord` | Nord |
| `tokyo-night` | Tokyo Night |
| `gruvbox-dark` | Gruvbox Dark |
| `rose-pine` | Rosé Pine |
| `one-dark` | One Dark |

Official values for background, text and accent are kept. Where a contrast rule failed, only muted, faint,
surface steps, semantic tones and the outline alpha moved. The `deck` palette equals the values in the
palette table above, and `PalettesTest` checks this. `DeckAccentLabel` equals the accent when that passes
4.5:1 on every fill. Otherwise it moves toward the cream text in 5 percent steps until it passes.

**Phone.** `DeckPaletteState.current` holds the active palette. The root in `MainActivity` writes it from the
saved theme id in a `SideEffect` above `DeckTheme`. `DeckTheme` builds the Material colour scheme from it.
The Appearance section of the Settings sheet has one **Colour theme** row. Tapping it opens a dropdown with the ten
themes, each with its name, four swatches (background, surface, text, accent) and a check on the selected one. Choosing
a theme applies it at once and saves it. The saved id is also
copied to the `deck_theme_cache` shared preferences file, so the first frame after a cold start uses the
saved theme.

**Desktop.** `crates/desktop/src/palettes.rs` holds the same ten palettes with the same ids, names and
values. A unit test parses `scripts/data/palettes.json` and fails when an id, a name, a colour or an outline alpha differs.
The Settings section has a Theme dropdown. Each entry shows swatches. Picking a theme applies it at once
and saves it as `theme_id` in `desktop.json`. An unknown id loads as Deck. `theme::apply_palette` swaps the
current palette and re-applies the egui visuals. The brand mark keeps its fixed colours in every theme.

## Type

- Funnel Display: display and headline text, the host name on the desktop, and card titles.
- Funnel Sans: titles, body text and labels.
- Martian Mono: micro labels, numeric values, tab labels and the pairing link.

The three variable files are bundled in `packaging/fonts/` with their OFL texts. On Android they are in
`res/font/` and set to weights 400, 500 and 600 through font variations. The weight is always set in code,
because the Funnel Sans file defaults to a light weight.

The desktop window cannot select variation axes, so it embeds static instances. `scripts/gen-static-fonts.py`
writes them to `packaging/fonts/static/` with the OFL texts beside them: Funnel Sans 400, 500 and 600,
Funnel Display 500 and 600, and Martian Mono 400 and 500. Each family keeps egui's own fonts as fallbacks.
The families are `Proportional` (Funnel Sans 400), `sans-medium`, `sans-semibold`, `display` (Funnel Display
600), `display-medium`, `Monospace` (Martian Mono 400) and `mono-medium`. Re-run the script after changing a
variable file.

Micro labels use positive tracking. Tab labels are Martian Mono 10 sp with 0.3 sp tracking. The desktop
draws no symbol that depends on a fallback font: check and cross marks and chevrons are painted.

## Phone shell

The phone app has no header row. Each page starts directly under the status bar. The page name is not repeated at
the top, because the navigation names the page.

Portrait (width at most height):

- **Bottom bar** on a 1 dp hairline edge. It has one item for each enabled page, in the order the PC sets, and
  **Settings** as the last item. Each item is at least 48 dp. The selected page shows its title under its icon. When
  the items do not fit the width, the page items scroll and Settings stays at the end. The bar is hidden while the
  keyboard (IME) is open.
- **Settings** has a gear icon and an accessible label. A dot on the icon shows the connection: green when connected,
  amber while reconnecting and red when offline. The Settings sheet names the state in words, so colour is not the
  only signal.
- **Banner.** While the phone is reconnecting or offline, a slim banner slides in over the top of the page:
  `Reconnecting to <PC name>`, or `Offline. <PC name> is not connected`. It is an overlay, so the page does not move.
  Tapping it opens Settings. It goes away when the phone is connected again.
- Page content fills the height under the status bar. Pages do not reserve space for a header.

Landscape (width greater than height):

- **Left rail**, 88 dp wide, with the page icons in 48 dp rows and a 2 dp indicator on the left edge. The Settings gear
  sits alone at the bottom of the rail, separated from the pages.

Layout decisions are in pure functions with unit tests: `DeckLayout` (`isLandscape`, `isCompactHeight`),
`TabBarSizing` (the 48 dp target rule and the pinned Settings width), `TabLabelFit`, `tabScrollTarget`, `columnsFor`,
`touchpadArrangement`, `macroGridSpec` and `primarySpans`.

## Icon tabs

Tabs and rail items use a 24 dp outline icon per page instead of an uppercase label. The icons are vector
drawables in `res/drawable/ic_tab_*.xml` (and `ic_media_*` for the Media page), tinted lime when selected and
muted otherwise.

- Selected: the icon in lime, and the page title under it in Martian Mono 10 sp, lime, on one line. The title
  slot is the same height on every tab, so the icon does not move when the selection changes.
- Unselected: the icon only.
- Each tab has the page title as its content description, the `Tab` role and the `selected` state. The selected
  tab also shows its title and the lime indicator, so colour is not the only cue.
- Nothing animates beyond the colour fade on press and selection.

## Settings sheet

The Settings item opens one bottom sheet. It scrolls and is capped at 560 dp wide in landscape. Its sections, in order,
each with a micro-label heading. Rows are at least 56 dp tall. A switch row is tappable across its full width.

- **APPEARANCE**: one **Colour theme** row with the current theme name and a swatch strip. Tapping it opens a dropdown
  that lists the ten themes, each with its name, four colour swatches and a check on the selected one (see Colour
  themes).
- **CONTROLS**: `Mouse pointer speed` (0.5x to 2.5x), `Natural scroll`, `Haptic feedback`, and `Keep screen on while the
  app is open`.
- **PAGES**: the PC's pages in the PC's order, read only, with the sentence `Pages are set in Open Deck on your PC.`
  There are no reorder or switch controls on the phone. The layout is set in the Pages section of Open Deck on the PC.
- **ABOUT**: `Open Deck` and its version, the paired PC name (read only), the connection state in words, and `Forget this
  PC`, which asks first.

The phone's own settings are stored on the phone and are not sent to the PC. Page order and visibility are not.

## Macro key grid

Macros are a grid of square keys, sized by `macroGridSpec`. The macros are grouped by their group name, with a heading
for each named group, in the order the groups first appear. Macros without a group come first, with no heading.

- Gutters are 16 dp on each side and the gap between keys is 10 dp.
- Keys are square and at most 120 dp. Phones get three columns in portrait and five or six in landscape. Tablets get
  four to six, following the width.
- Each key has a 22 dp radius, the raised fill and a hairline border. The icon glyph is large and centred. Its size
  steps down for longer text (24 sp for up to two characters, 18 sp for three, 14 sp for longer), so it stays on
  one line. The label sits below in 12 sp, at most two lines.
- Macros with `confirm` show a small lime dot. A running macro shows a spinner on a dimmed key.
- A run strip below the grid shows the state of the last run. It reads "Running. Output appears when it
  finishes." while the macro runs, and "No output." when the output is empty. A Details control shows the output
  tail.
- A tap is accepted only when the connection is ready and the macro is not already running. An accepted tap gives
  a haptic tick when haptics are on.

## Quiet buttons

Low emphasis actions (Cancel, Forget, Reset layout, Details, Paste pairing link and the in-card actions) share one
look: a raised fill, a 1 dp `DeckOutline` border and a label, at 44 dp visible height with a 48 dp touch target,
12 dp corners. `DeckButtonTone` picks the colours:

- `Neutral`: cream text (the default).
- `Accent`: lime text, for the next step.
- `Danger`: red text, for removal (Forget, Remove, Reset).

Pressed fills `DeckSurfaceHighest` and scales to 0.97. Disabled labels sit at 45 percent alpha and the outline at
half its alpha. `compact` gives the 36 dp visible height used inside cards and sheet rows. `DeckActionPill` is the
same look without a touch handler, for rows that are already the tap target (the macro run strip).

Contrast rule: the outline is a non-text control edge, so it reaches 3:1 against the ink background, the surface and
the raised surface. Labels reach 4.5:1 on the raised fill. `ContrastTest` enforces these pairs.

Text-only actions remain text when they are not refreshes or the next step. Refresh is never a text action.

## Refresh icons

Refresh is an icon wherever it appears on a card (`DeckIconButton`, Accent tone), not a text button. There is no header
refresh action.

- **Usage cards.** One refresh icon at the top right of each card header, after the state badge.
- **Not available rows.** The `Check again` icon. It is disabled with a countdown while the host cooldown runs.
- **Icon.** `ic_refresh.xml`, a 24 dp outline with two circular arrows (from `scripts/gen-refresh-icon.py`).
  The icon is 40 dp (36 dp compact) with the gear's raised fill and outline, inside a 48 dp touch target.
- **Lock.** While a lock runs the icon is disabled at 45 percent alpha and its accessible name reads
  `Refresh, available in 42s`, with the state `Locked`. A tap turns the icon once in 600 ms, unless the system
  animator scale is 0. A rate-limited refresh shows the snackbar `Checked recently. Try again in 42s.`

**Pull to refresh.** Usage, System, Macros and Media refresh when the page is pulled down from the top. Keyboard,
Touchpad and Settings do not use it, because a pull there would clash with their own gestures.

- The indicator sits on the raised surface with the accent arc. A light tick plays when the pull reaches the threshold,
  and a soft tick when the refresh finishes.
- Usage asks each provider that is not in the Not available state, one request each. A pull within the manual cooldown
  ends at once and shows the cooldown message instead of spinning.
- System and Macros, and Media, ask the PC again for its current state by watching the page's stream again.
- The spinner ends when fresh data arrives, or after 4 seconds at most. Offline, a pull ends at once and the offline
  state shows.
- A vertical drag on the Media seek slider or the volume wheel does not start a pull.
- Reduced motion: the indicator fades in while the pull is held, with no stretch.

The cards no longer show `Updated ... ago` or `Next check in` lines. The state badge (`Live`, `Stale`, `Sign in
needed`, and so on) and the warning banner carry the status. A stale provider keeps its last windows and the
`Stale` badge.

## System page

Essentials come first, then one collapsed card for everything else:

- **CPU**: load with the sparkline and the package or Tctl temperature.
- **GPU**: load, VRAM used of total with a meter, and the primary temperature. The card appears only when the host
  reports GPU data.
- **Memory**: used of total with a meter and percent.
- **Disk space**: one summary card. Its header shows the hottest drive temperature. The body shows the used share
  of the primary volumes as a large percent, the line `used of total`, and one meter (lime, amber from 85 percent,
  red from 95 percent). The totals add the primary volumes only.
- **Network**: down and up rates.
- **Footer**: host name, operating system and uptime.

Disk rules. Mounts are tidied first. Pseudo and transient mounts (`/tmp`, `/run`, `/snap`, `/dev`, `/sys`, `/proc`,
container stores and AppImage mount paths) and volumes under 1 GiB are hidden. Volumes with the same total and used
bytes are one filesystem and show once, under the shortest mount path, with a `+N more mounts` note. The Volumes
drop-down under the summary is collapsed by default and shows the mount count. Expanded, it lists each primary
volume with its meter, then an `Also mounted` list with the hidden and merged mounts, which have no meters. The
drop-down is hidden when one volume is the only mount. With no disks at all the card is not shown.

Other sensors. Every other sensor sits in one collapsed `Other sensors · N` card at the bottom. Its header is the same
expandable header as the Volumes drop-down, and it keeps its own saved state. Expanded, it lists the sensors in
sub-groups named CPU, GPU, Memory, Storage, Network, Cooling and Board and power. Each sensor is assigned by
`classifySensor`, which reads the lower-cased group and label text. Every sensor and disk appears in exactly one
place: a disk in the Disk space card or the Volumes list, and a sensor in a primary card or in Other sensors.

Temperature colours: below 70 C is cream, 70 C up to 85 C is amber, and 85 C or more is red. NaN, infinite and negative
readings count as normal. Lime is never used for a temperature.

Wide and landscape layouts. Cards flow into columns of at least 300 dp. `primarySpans` decides the span of each card.
CPU and GPU sit side by side in the first row, each taking half the width. Without a GPU, the CPU card spans the full
row only while fewer than three primary cards are shown. The Other sensors card and the footer always span the full
width. Portrait keeps one column.

The grouping, the colour bands, the disk rules and the spans are covered by JVM tests. The Disk space card and the
CPU and GPU row were checked on the owner's phone (see Verification).

## Media page

The page fits one screen with no scrolling at phone sizes, in portrait and landscape. The layout comes from a pure
function, `MediaLayout.plan`, which has JVM tests at the phone sizes and at tablet widths.

- **What it shows.** A square artwork tile (22 dp radius, hairline border, a music glyph while loading or when there is
  none), the title (two lines), the artist, and the album when there is room. A seek bar shows the position and the
  total in Martian Mono. Artwork is decoded off the main thread, downsampled to 512 px on its longer side, and kept in an
  LRU of eight bitmaps. The controller also keeps eight artwork byte arrays by id.
- **Players.** When more than one player is known, a pill above the artwork shows the active player's name with a
  chevron. Tapping it opens a dropdown that lists each player with a playing indicator. Choosing one switches the
  session, as before. A single player shows its name as plain text.
- **Controls.** The play or pause button is 72 dp (80 dp on tablets), with the glyph morphing between play and pause.
  Previous and next sit beside it, at least 48 dp each. Shuffle and repeat sit at the edges of the row when the player
  supports them. Back 10 s and forward 10 s appear only in landscape and on tablets, when the player supports seeking
  and there is room. Then mute and the volume thumbwheel with the percentage. When the PC cannot report its volume, the row
  shows `Vol -` and `Vol +`, which send the volume keys.
- **Drags.** The seek thumb grows while it is dragged and shows a time bubble. A seek sends one seek on release. A
  volume drag sends at most every 80 ms, and the final value on release. Play, pause and mute update at once and yield
  to the next snapshot.
- **Position.** While playing, the phone shows the snapshot position plus the time since the snapshot arrived on the
  phone, capped at the duration. A duration of 0 reads `Live`. The phone does not compare host and phone clocks.
- **States.** `Looking for media on this PC` while loading, the host's reason when media is unavailable, `Nothing
  playing` with no player, and the last track dimmed when the player is stopped. A disabled control says why, both on
  screen and to TalkBack.
- **Wide and landscape.** The artwork and the player are on the left, and the controls are on the right, vertically
  centred. On a short phone in landscape (568 by 320 dp) the volume row shares a row with the skip buttons, so the wheel is at least 120 dp wide and the artwork gives way to it.
- **Verification.** The Media page was looked at on the owner's OnePlus in portrait and landscape with the Task 7c build.
  See the Mobile pass section for what was and was not seen.

## Desktop window

Superseded where it differs by [Desktop identity pass, 2026-12-20](#desktop-identity-pass-2026-12-20).

- The window starts at 1120 by 700 and its minimum size is 880 by 560. From 860 logical pixels it shows two columns.
  Below 860 it shows one centred column, at most 680 px wide, with 16 dp margins, and the cards stacked in the order
  pairing request (when one is waiting), Checks, pairing, paired devices and settings.
- Cards have an 18 dp radius and a hairline border. Pill buttons are lime for the next step (Approve, Copy link, Fix,
  Retry), outlined for quiet actions, and outlined in red for danger (Deny, the confirm step of Remove).
- The header has the Open Deck mark, the `OPEN DECK` label, the status pill, the host name, a status row
  with the primary address and a mode chip in the sans face. This header is the Connect section's header. The
  2026-12-20 desktop pass below replaces the compact layout of the other sections, and the section switcher.

Wide layout (two columns):

- **Left column**, scrolling on its own: the brand header, status and mode chip, then the Checks card (which collapses
  to `Ready to pair` when all is well), the Settings card (keep running when I close the window, start when I sign in,
  and the Theme dropdown), and the Paired devices card. The card header shows `Remove all` when two or more phones are
  paired. The `Remove all` button asks for confirmation inline.
- **Right column**, scrolling on its own: the pairing request card when one is waiting (amber edge, the same buttons,
  scrolled into view), then the Pair a phone card. The QR code is the largest element. It is sized to the largest
  whole-module square that fits the column on a white tile with a 4-module quiet zone. From 560 px of column width the
  three steps and the link well sit beside the QR. Below that they sit under it.
- **Footer** across the full width: the background note on the left and `Quit Open Deck` on the right. The
  starting and error cards are centred, 640 px wide at most.
- **Column widths.** The left column is 40 percent of the row, kept between 340 and 460 px, with a 20 px gap and 20 px
  outer padding. The pure rules live in `crates/desktop/src/layout.rs`.

Quiet buttons on the desktop (`Tone::Quiet`, `Tone::QuietDanger`) use the raised fill and a 1 px outline in the theme
outline colour, with a 12 px radius and at least 32 px height. Hover uses the highest fill, press uses one step lighter,
and a disabled button is drawn at 45 percent alpha. Two transient fills sit below 4.5:1 in some themes and are not
covered by the rules: the pressed quiet fill and the danger wash of the danger hover.

## Verified and not verified

The phone results below come from earlier builds, unless the Mobile pass section says otherwise. Where a result
describes the header or the Settings sheet, that layout has since been replaced.

Phone, on the owner's OnePlus CPH2649 (Android 16), by USB with `adb` and screenshots:

- Portrait and landscape for the first shell, Usage, the System hero and the landscape keyboard (first device review
  of the Task 1 to 5 build). The review found defects, which were fixed and checked again: the tab bar clipped the
  last label, the rail labels touched the edge, the CPU temperature tile was garbled, network values were cut off,
  the landscape hero was too tall, the touchpad kept an old navy gradient, and Usage showed one column in landscape.
- Icon tabs render in portrait (five icons, the selected tab shows its label).
- The Disk space card in portrait, and CPU beside GPU in landscape.
- Quiet buttons with visible outlines, in portrait.
- The page-title header with the gear, the Settings sheet, and the page drag reorder (driven with `adb` swipes). The
  order was saved and restored.
- Live theme switching and readable accent labels across the themes. The owner's theme was restored afterwards.
- Refresh icons in the header and on the cards, and the removed text lines.

Not verified on a device:

- The Media page, in any orientation, and the Media tab icon in use.
- The macro key grid and the run strip in their current form, in portrait and landscape.
- The Keyboard page with the keyboard open in landscape, and the tab bar hiding while the keyboard is open.
- Rotation with drag lock held.
- The usage Not available rows, the Check again icon and the refresh lock timing.
- TalkBack behaviour of the Settings sheet and the theme list.
- Font scale 1.3, phones narrower than 360 dp, and the header at 320 dp.
- The discovery label in the connection pill.

Desktop, captured under Xvfb in an Arch container (no real desktop session, no mouse clicks):

- The default 1120 by 700 window, the minimum 880 by 560 window and the 560 by 840 narrow fallback, with the Checks
  card, the pairing card and the error card. The fonts were checked against the static weights.
- The colour themes `deck`, GitHub Dark, Catppuccin Mocha and Gruvbox Dark in the wide layout.
- Not recorded here: the pending pairing request in the wide layout, the Remove all confirm, and the header label
  `OPEN DECK` at the minimum width. The final rebuild and its checks are recorded in
  [compatibility.md](compatibility.md).
- Not verified: a real desktop session, DPI scaling, multi-monitor setups, and Windows.

Reduced motion is handled by the animator scale check on both platforms and was not tested on a device.

## Open decisions

1. The lime accent on the selected tab. The brief reserves lime for "act here" and "live". Moving the selected tab to
   cream would fit the brief.
2. Radii outside the 12, 16, 22, 28 family: tray 20, dialog 24 (Android), card 18 and chip 13 (desktop). Either align them
   to the family or record them as the chosen values.
3. Hairline strengths: the brief says 10 to 14 percent. The code uses 10 percent for hairlines and 18 to 20 percent for
   strong hairlines.
4. Reduced motion on the phone and the desktop: review and test on a device before the claim is made.

## Desktop pass, 2026-12-20

Scope: the desktop window only (`crates/desktop`). This pass replaces the older desktop text above where they differ:
the window and header say `Open Deck`, the footer quit button is `Quit Open Deck`, and the section switcher is the
main navigation at every size.

Audit. Every running section was captured in Xvfb (release binary, temporary data directories, loopback bind) at
880 by 560, 1280 by 800 and 1920 by 1080. Starting and error cards were not re-captured in this pass.

Findings and fixes:

- **Connect header on other sections.** Macros, Pages and Settings kept the large Connect header and status block.
  They now open with a compact bar: the mark, the PC name and the status pill. In the wide window the section switcher
  sits on the same row. In the narrow window the switcher is a full-width row under the bar. Connect keeps the big
  status block.
- **Settings and Pages layout.** Pages and Settings are one centred column (Pages up to 720 px, Settings up to 680 px),
  so Save and Revert are visible at 1280 by 800 without scrolling. Macros keeps its list and editor columns.
- **Shortcuts follow the switcher.** Ctrl+1 Connect, Ctrl+2 Macros, Ctrl+3 Pages, Ctrl+4 Settings. Checked in the
  harness: Ctrl+3 opens Pages.
- **Page icons.** The ASCII symbols are replaced by six vector icons drawn with the egui painter in the row's text
  colour: usage gauge, system chip, macros grid, play, keyboard and touchpad (`crates/desktop/src/page_icons.rs`).
- **Emoji and symbols.** The window's font setup kept egui's fallbacks but the monochrome emoji font was not compiled
  in, so symbols drew as boxes. The `egui` crate now enables its `monochrome_emoji_fonts` feature for the window. No new
  crate; `Cargo.lock` gains one line for the direct dependency. The fallback test is in `theme.rs`.
- **Quiet destructive actions.** `Deny` and the first `Remove all` are outlined in the theme outline colour and turn red
  only on hover. Every destructive action still needs a second step (`Remove`, `Remove all`, Delete on a macro).
- **Hover on segments.** The hovered section segment shows full text, so its label meets 4.5:1 on the highest fill in
  every theme. The test covers text on the well and the highest fill, and muted text on the well.
- **PC name.** Settings has a PC name field with Save, saved with `HostIdentity::set_host_name`. The helper text is
  "Phones see this name. It applies the next time the app starts." The running host is not restarted.
- **Text.** Window and card text says `Open Deck` in place of `Open Deck Host` and `Deck Host`. Paths, identifiers and the
  Windows sign-in value name stay as they were.

Verified in Xvfb screenshots (`.superpowers/sdd/2026-12-20-open-deck-host-macros/shots/task4a-*.png`):
Connect, Macros, Pages and Settings at each of the three sizes; Connect with 0, 1 and 7 paired devices; the Ctrl+3 and
Ctrl+4 shortcuts.

Not verified: the phone side, Windows runtime and tray behaviour, real emoji rendering on Windows, the starting and error
cards after this pass, keyboard focus rings on every control (the segments, pill buttons and the list controls draw a
ring; the switches and link fields were not checked with Tab), and any light palette (all ten themes are dark).

## Desktop identity pass, 2026-12-20

Scope: the desktop window (`crates/desktop`) and this section. This pass replaces the layout, navigation and copy
of the two desktop sections above (`Desktop window` and `Desktop pass, 2026-12-20`) where they differ.

The layout now:

- **Sidebar, fixed.** A left column in every section and at every window width: the Open Deck mark and name at
  the top, then Connect, Macros, Pages and Settings, each with a drawn icon and a label. The selected section is a
  raised keycap with a lime bar on its left edge. At the bottom: one status dot with one word (`Ready`, `Starting`,
  `Needs attention`) and Quit as a quiet power icon with a tooltip. Below 860 logical pixels the sidebar shows icons
  only, with tooltips, and its width eases between the two (`crates/desktop/src/sidebar.rs`, `nav_icons.rs`).
- **Section header.** Each section opens with a Funnel Display title (30 px, tracking minus 0.6) and one plain sentence
  under it. The sentences are in `sections.rs`. The Pages sentence is the Pages intro text.
- **Two columns or one.** Connect and Macros use two scrolling columns when the content beside the sidebar is 700 px
  or wider (`layout.rs`). Otherwise they use one column. Pages and Settings are one centred column (720 and 680 px).
- **Keys and faces.** Buttons and the selected sidebar item are raised keycaps: a 1 px lighter top edge and a 2 px
  soft shadow below (`widgets::keycap`). Quiet buttons keep their outline. Card radius is 16, button and well radius 12.

Findings from the audit and what was done:

- **No identity.** The window had a small mark and a text header. Fixed with the sidebar, the keycap language and the
  section headers. The palette and fonts are the existing Open Deck ones.
- **Tabs moved.** The section switcher sat in the header on Connect and on a bar elsewhere, and in the wide window it
  changed position. Replaced by the fixed sidebar. Ctrl+1 to Ctrl+4 still switch sections.
- **Pills and status chrome.** Removed: the `Running` status pill, the `Development: simulated usage...` pill, the mode
  chip, the `Ready to pair` line, the `Code refreshes every 240s` label, the `PAIRING REQUEST` label and `Waiting for
  your decision` text on the approval card, and the filled count boxes (counts are now plain figures). In development
  mode Settings shows one muted line at its foot.
- **Checks.** The Checks card with its rows is gone. A banner appears on Connect only when a check needs action: one
  plain sentence per problem and at most one button (Fix, or Copy command with the command in a well above it). It is
  hidden when every check passes; the sidebar shows `Ready` then.
- **Jargon.** Removed from what people read: `bind`, `--bind`, `config.toml`, `LAN`, `TCP`, `Wi-Fi/LAN`, `Data dir`,
  the host id and fingerprint tooltip on the brand row, `single-use`, `Pairing link copied to clipboard`, and the
  loopback banner's `Set bind = ...` instruction. The host's own check text is not shown as written; the banner uses
  plain sentences chosen by check id (`checks_banner.rs`).
- **All-caps labels.** Removed from the macro form (Name, Group, Description, Symbol, Colour, Action, Keys, Web address,
  Program, Interpreter, Script), the macro group headers (Calls, Media, Links), `Start from a preset`, `On the phone`
  and the Open Deck brand label. Field labels are in the sans face.
- **Monospace.** Used only for addresses, ports, version, folder paths, commands and the pairing link. Detail labels
  (Device, Address, Access, Folder) are in the sans face.
- **Lime.** Kept for the one main action of a view (Add macro, Save on Pages, Retry, Approve, Fix, Save of a changed PC
  name) and for the selected sidebar item. Copy link is now a quiet button. Switches are cream when on, not lime.
  Focus rings are cream, so they read on every surface.
- **Footer.** The footer and its closing notes are gone. Quit moved to the sidebar. The keep-running setting says what
  closing the window does.
- **Settings.** New switch `Allow browsers to connect` (on by default), with `Applies the next time Open Deck starts.`
  It is stored in `desktop.json` as `web_enabled` and written into the host configuration when the host starts. New
  collapsed `Details for support`: address, port, version and data folder, each with a Copy button.
- **Switch rows.** Switches sat at different x positions because each label column shrank to its text. Switch rows
  now place the switch from the right edge, so the column lines up.
- **Scrolling.** One wheel notch moves 120 points (egui default 40). Animated scrolls move 2400 points per second
  instead of 1000, in 0.06 to 0.22 seconds instead of 0.1 to 0.3 (`scroll.rs`, tested).
- **Pages.** The card repeated the `Pages` title and the intro. The header now carries both.
- **Hover and press.** Sidebar items, buttons and switches have hover and press states. Keyboard focus draws a cream
  ring on sidebar items, buttons and switches.

Not changed in this pass (left for the Connect redesign, Task F4, or later):

- The Connect page still shows the pairing link text and the Copy buttons beside the QR. The large QR, the hidden link
  and the device rows are F4.
- The paired devices card keeps its layout and its `Remove all` flow.
- In `Details for support` the labels and values are centred in their columns. Left alignment is the next
  adjustment; it was not re-captured after the third iteration.
- The macro editor keeps its internal copy beyond the labels listed above. Its presets and hints were not reviewed line
  by line.
- The host's check text is unchanged (`crates/host` is not edited in this pass). Only the banner's copy is new.
- The window minimum is still 880 by 560, so the icon-only sidebar and the narrow layout appear only when a window is
  made narrower than 880 by a window manager that allows it. The 700 px capture used `xdotool` to force the size.
- `web_enabled` in `desktop.json` decides the browser setting on every start. It replaces the `[web] enabled` value
  in `config.toml` for the desktop app (the default is on, as before).

Verified in Xvfb (release binary, Docker `archlinux:latest`, temporary data directories, loopback bind, `--dev`): every
section at 880 by 560, 1280 by 800 and 1920 by 1080 (`.superpowers/sdd/2026-12-20-web-client-fixes-release/shots/f3-*.png`);
Settings with `Details for support` open at 1920 by 1080; the icon-only sidebar and narrow Connect at 700 by 560.

Not verified: keyboard Tab order across the sidebar, the Windows runtime and tray, the starting and error cards after this
pass, the pairing request card with a real phone, and any light palette (all ten themes are dark).

## Mobile pass, 2026-12-20

Scope: the Android app (`android/`). This pass fixed the findings from the owner's phone and then ran the Task 8
checklist and the Task 8b follow-ups. The record is `.superpowers/sdd/2026-12-20-open-deck-host-macros/task-8-findings.md`.

Phone observations. The Task 7c build, which removed the header and moved Settings into the navigation, was looked at on
the owner's OnePlus CPH2649 (1440 by 3168 px at 640 dpi, about 360 by 792 dp) in portrait and landscape. Only these pages
were looked at: Usage, Macros, Media, System and Keyboard. Nothing else was looked at on the phone: not the Settings sheet,
the pairing screens, Touchpad, the empty and error states, or any build after Task 7c. Findings A to H below came from
those views.

Findings from the phone (Task 8):

- **A. Keyboard tab label cut.** The selected label read "KEYBOA...". Labels step down in size and tracking, then use
  short names (Keys and Touch) when they still do not fit. The fit is measured against the real slot width.
  Test: `TabLabelFitTest`.
- **B. Settings scrolled away at 320 dp.** Settings is pinned at the end of the bar at a fixed width, and only the page
  items scroll. Test: `TabBarSizingTest`.
- **C. Usage repeated the provider name.** A group label equal to the provider name, ignoring case and blanks, is hidden.
  Test: `UsageFormatTest`.
- **D. System CPU card gap.** The value and the sparkline sit in one column with a 4 dp gap. The sparkline is 40 dp tall in
  portrait and 64 dp in landscape.
- **E. Media spare height.** 16 dp of air is kept under the volume row first, and the gaps are capped at 12 dp. The rest of
  the spare height sits under the volume row. Test: `MediaLayoutTest`. The artwork at 320 by 568 dp is now 218 dp, not 234 dp.
- **F. Settings page rows.** Raised from 48 dp to 56 dp.
- **G. Dead code.** Removed `tabsFitEqualWeight`, `TAB_EQUAL_MIN_DP`, `ConnectionPill` and their tests.
- **H. Old ASCII macro icons.** Up to four ASCII characters stay inside 80 percent of the key width at 84 to 120 dp. A test
  covers this, and the sizing did not change.

Checklist from the Task 8 brief, and what changed:

- **Touch targets and spacing.** Icon buttons keep a 48 dp outer target, and the connection banner has a 48 dp minimum.
  Usage and the shared card gap moved onto the 4 dp grid in Task 8b. Off-grid values remain in other screens.
- **Press feedback.** The expandable headers, the macro run strip and the banner use the same press scale as the shared
  buttons.
- **Motion.** One motion set (`ui/theme/DeckMotion.kt`) now covers macro keys, media artwork, sliders, the play glyph, the
  tab bar and the nav tint. The default is a critically damped spring of 0.35 s. A lightly bouncy spring is defined for
  flick cases, but no gesture in the app uses it yet. Fades use 160 ms and presses 90 ms. Reduced motion is chosen by
  one helper. The macro keys, the media controls and the tab bar use the set. Other surfaces, such as the sheets, do not.
- **Text scale.** Tab labels shrink, or use a short name, at large font scale. Tracking on large text in rows and headers
  has not been tightened.
- **Empty, loading, error and offline states.** Every page's empty, loading and error state uses `EmptyState`, with the
  copy in one file, `ui/components/StateCopy.kt`, and a unit test covers those strings (`StateCopyTest`).
- **Pairing and connection screens.** The step wording, the scanning hint and the camera copy are in `StateCopy.kt`. Each
  failure reason maps to one of six kinds, and each kind has a one-sentence next step (`ui/pairing/PairingFailure.kt`).
  The scanning state has not been looked at on a phone.
- **Header and tabs.** Icon tabs have labels for accessibility and a selected state that is not colour alone. The Settings
  item is icon only in the bar and the rail, and it keeps its accessible name and selected state.
- **Landscape and tablet layouts.** Usage and System use one column rule (`cardGridColumns`), which counts the rail in
  landscape and never drops below two columns in landscape. A 568 by 320 dp landscape window goes from one column to two.
  Usage and System use a pure rule with unit tests (`PageGridSpecTest`). The Macros grid and the Media layout plan have
  their own pure specs. The landscape and tablet widths of the other pages are not written as specs yet.
- **Contrast.** No new colour pairs were added, so the existing contrast tests cover the Mobile pass.
- **Dead strings and resources.** The unused drag-handle drawable and one prototype subtitle string were removed. A full
  scan for unused strings was not done.

Follow-ups, not done in this pass, with the reason:

- **Media artwork on tall phones.** The artwork is capped by width and by 44 percent of the height, so on a tall portrait
  phone there is spare height under the volume row. The cap needs a device look before it changes.
- **One spring set for sheets.** The sheets and other surfaces do not use `DeckMotion` yet. The change touches shared
  components and needs a device check.
- **Spacing on a strict 4 dp grid.** Usage and the card gap are on the grid. Off-grid values remain in other screens, and
  the findings do not record changes there.
- **Pairing screens on a device.** The scanning state and the failure messages were written from the spec, not seen on a
  phone.
- **Font scale 1.3 and 1.5.** Tab labels fit by their estimate. Rows, headers and Media were not measured on a device.
- **Pure layout specs for the other pages.** Usage and System use a rule with tests, and the Macros grid and the Media plan
  have specs. The other pages still use ad hoc thresholds and are not tested at the six sizes.
- **Resource scan.** Only resources with no references were removed. A full scan for unused strings is still open.
- **Vertical drags on Media sliders.** The sliders are meant to keep a vertical drag from starting a pull to refresh. That
  was reasoned from Compose's pointer order and has not been tried on a phone.

Not verified on a device: every change in this section, apart from the Task 7c views listed above. Reduced motion was
checked only by the animator scale rule in code.

## Previous passes

Everything below this heading is kept as a record. Statements here may be superseded by the design above.

### Polish pass: lime palette (Tasks 1 to 16)

The polish pass introduced the ink, cream and lime palette, the three typefaces, the shell with bottom tabs and a rail, the
key grid for macros, the landscape rules and the Apple-style press feedback. Later changes superseded these statements:

- The header had a `Pages` text button and the app name. Replaced by the page title and the settings gear (Settings sheet).
- The Pages sheet had Up and Down buttons, a description line per page, add and remove controls for macro pages, and a
  `Macro group` page type. All of these were removed. Pages are reordered by dragging, and the macro group pages are gone.
- The tab bar and rail used uppercase text labels. Replaced by icons, with the title only on the selected tab.
- The page headings (`Agent usage`, `System`, `Keyboard`) were removed because the header shows the title.
- Refresh and Check again were text actions. Replaced by refresh icons, and the `Updated ... ago` and `Next check in`
  lines were removed.
- The System page had separate Memory, GPU, CPU temperature and Network tiles and a long list of raw hardware groups.
  Replaced by the grouped System page above, with Disk space and Other sensors.
- A reserved logo slot on the usage cards was planned for provider logos. Provider logos were not used, and the slot was
  removed.
- The desktop window was a single 560 by 840 portrait column with a teal accent. Replaced by the landscape two-column
  layout and the Open Deck palette.
- The desktop window used variable font files, which rendered at the default weight. Replaced by the static instances.

### Prototype pass (teal palette)

Date: 2026-12-19. Scope: the Task 16 pass of the first prototype, for the Android app and the Rust PC host terminal UI.
The palette was the teal design (`#5EEAD4` accent on `#0A0F14`). Everything in this subsection is the earlier design,
kept as a record.

#### Principles used

Source: the `apple-design` skill (clarity, hierarchy, restraint, direct labels, agency, craft, familiarity, flexibility,
responsibility, and delight through craft; response on press, critically damped feedback, no decorative loops,
reduced-motion friendliness, optical typography, accessibility).

The working idea was "quiet precision instrument":

- Near-black backdrop, layered deep blue-black surfaces separated by tone and hairline highlights rather than outlines.
- One signal teal accent for interaction and live state; semantic colours reserved for meaning.
- Large, aligned tabular numerals for live readings; tracked micro labels for structure.
- A small related corner-radius family: outer cards and tiles 22 dp, sheets 28 dp top, dialogs 24 dp, controls and insets
  16 dp, banners 14 dp, keycaps and compact controls 12 dp, badges 8 dp.
- Press feedback starts on press-down (scale 0.97, short tween, no bounce).

#### Android: the design foundation

- **Colour.** Material3 dark roles completed, a `#0A0F14` backdrop and a `#5EEAD4` accent.
- **Type.** All Material3 slots on the platform sans with size-specific tracking. `DeckMicroLabel` (11 sp, semibold, tracked)
  and monospaced numeric styles with tabular figures.
- **Spacing and shapes.** A 20 dp screen gutter, 14 dp card gap, and the radius family above.
- **Components.** Cards, meters, status badges, empty states, connection pill, section headers, insets, banners, buttons,
  keys, the brand glyph, spinner and the press scale modifier.
- **Touch targets.** Every custom control keeps at least 48 dp in both dimensions.

#### Android: screen changes of that pass

| Screen | Change |
|---|---|
| Home | Header with a tracked `DECK` label, ellipsised host name, status and round-trip time on one line, a tonal `Pages` control, and a horizontally scrolling tab selector. |
| Usage | Wider gutters, a plan label above the provider name, large right-aligned used-percent values, 8 dp meters, a danger state for limit reached. |
| System | CPU hero tile with a smoothed 60-sample sparkline, equal Memory and GPU tiles, a CPU temperature row, a Network inset, grouped hardware rows with hairline dividers, storage meters, one host, OS and uptime footer. |
| Macros | Tonal keys with a glyph well, press scale on touch-down, running and disabled states, a latest-run card with a bounded output well. |
| Touchpad | A 28 dp trackpad plane, a segmented Left, Right and Drag tray, a drag lock state with a primary edge. |
| Keyboard | A token field well, 12 dp keycaps in three columns, the offline banner. |
| Pairing | The brand mark, `PAIR YOUR PHONE` eyebrow, the Scan QR action, the paste toggle and the numbered PC steps. |
| QR scanner | Corner brackets over the camera view, scrim behind the hint and the error. |
| Pages sheet | A 28 dp top sheet, a grouped inset list with hairline dividers, switches and the Forget confirm. |

#### Rust PC terminal interface (CLI)

The CLI kept its help text, the pairing panel, the approval prompt and the logs:

- `--help` with plain flag descriptions and three examples.
- A startup panel with aligned metadata, the mode label, the three-step `PAIR A PHONE` block and the raw QR and link.
  Lines wrap by display width. The QR and the link are the only lines allowed to pass 80 columns.
- A compact `NEW PAIRING CODE` panel for refreshed codes.
- Advertised addresses on a loopback bind list only loopback and explicit `--advertise` entries. The loopback
  warning is keyed to the real bind state.
- The approval block lists the device, address and access in plain names, with the trust cue and `[y/N]` default deny.
  Untrusted names and addresses are stripped of control characters and bounded before display.
- Logs go to stderr in compact form, with ANSI only on a terminal.

#### Review findings resolved in that pass

Android: the sparkline tail caused a backward hook (now ends with a forward line); the latest-run card's outer height cap
collapsed the output well (only the output well scrolls now); compact buttons were narrower than 48 dp (all enforce the
minimum); the keyboard grid went from four to three columns so `Backspace` and `Select All` fit at 320 to 360 dp.

CLI: panel lines were not bounded for values over 80 columns (display-width wrapping was added); the loopback warning gave
bad `--advertise` guidance (corrected); prompt fields were sanitised against spoofed lines.

Connection: the Android connect and handshake watchdog, the pairing check of the `host_id` from the QR, and the host WebSocket
upgrade timeout were added in this pass.

#### Desktop window (first desktop pass)

The first desktop window was a single 560 by 840 column (minimum 460 by 660) on a `#0A0F14` backdrop with `#121A22` cards,
`#5EEAD4` teal accent and `#E6EDF3` text. It had a three-bar teal brand tile, the `DECK HOST` label, the status pill, the
mode chip, a QR code on a white tile with a quiet zone, numbered steps, a URI well with Copy link, the pairing request card
with Approve and Deny buttons, the paired devices card, the error card with Retry and Quit, and a footer with Quit Deck Host.
The window was smoke-launched on the author's KDE Wayland desktop in a development mode and a live mode, and the error card
was checked on a busy port.

#### Verification record of that pass

- The Linux portable build of that pass was smoke-launched on the author's desktop with temporary data directories and
  loopback ports, and the AppImage was checked with `APPIMAGE_EXTRACT_AND_RUN=1`. The matrix for that build is in
  [compatibility.md](compatibility.md).
- The Windows executable of that pass was cross-built and checked as a GUI-subsystem PE. It was not run on Windows.
- A real-device smoke run of that pass used the phone over USB with `adb reverse` and a development host. It covered install,
  paste-link pairing with approval, the notification prompt, the Usage, System, Macros, Pages sheet, Touchpad and Keyboard
  pages, a dev macro run, and Forget. It did not cover camera scanning, same-LAN pairing, real input effects, reconnect after
  a host restart, rotation or large font sizes.

#### Not verified in that pass

- Camera QR scanning, same-LAN pairing, real touchpad and keyboard effects on the PC, reconnect after a host restart, rotation,
  large fonts, landscape, the IME, reduced motion, Windows runtime and terminal behaviour, and real provider or LHM credentials.
  These were listed as hardware checks in [smoke-test.md](smoke-test.md).

## Volume thumbwheel, 2026-12-20

The Media volume slider is replaced by a horizontal thumbwheel. A horizontal drag anywhere on the wheel changes the
volume by 0.30 percentage points per dp (about 333 dp for the full range). A tap does nothing. A fast release keeps
coasting and slows to a stop (reduced motion: no coasting), a touch stops it. The ridges are drawn from the volume value,
so they follow the finger and also move when the PC changes the volume. Haptic tick every 2 points, firmer at 0 and 100.
Dragging while muted sends an explicit unmute once per gesture, then the volume writes. The mute button stays. The row is
56 dp tall. The wheel is unit tested (`WheelMathTest`, `MediaLayoutTest`) and has not been seen or felt on a device.

## Desktop pass, round 2, 2026-12-20

Covers the Connect page from F4, the macro editor icons from F5, the update banner and Settings Updates group from R2a,
and the audit fixes of F9b. Captures: Docker archlinux under Xvfb, debug build, temporary data folder, `--dev`, loopback
bind, DISPLAY and WAYLAND_DISPLAY unset outside the container.

Fixes made in this round:

- Connect at 880 x 560 (narrow, stacked): the QR shrinks with the window to a floor of 240 px (was 340), so the Copy buttons
  and the "Pair a browser instead" control are on screen without scrolling. The buttons now sit right under the QR; the
  three steps and the refresh note follow them. Tall windows keep the QR up to 460 px.
- Approval card: the "This replaces the earlier ..." line sits under the device name, so it reads with the device it concerns.
- Device rows: "online now" is now "seen just now" (still a two-minute heuristic: the desktop does not see live connections).
- Settings: "Allow browsers to connect" explains in plain words what it allows and that it takes effect at the next start. The
  PC name helper says what the name is for: "The name phones and browsers show for this PC."
- Details for support: the labels and values are left-aligned in their columns (they were centred by `add_sized`).
- Macros: the list header counts in words ("0 buttons", "1 button"), not a bare number. "macros.toml" is no longer
  named in the editor copy.
- Pages: "Usage windows for your AI providers" is now "Your AI usage limits and how much of each is left".
- Focus: keyboard focus shows a cream ring on macro rows, preset rows and the row icon buttons, the same ring as the
  sidebar, switches and buttons (one shared `widgets::focus_ring`). Sidebar comes first in Tab order, then the page.
- Dependency: the unused `time` crate is removed from `crates/desktop/Cargo.toml` (`Cargo.lock` loses one line).

Checked and left as they were: the sidebar (fixed, Ready word and Quit icon), the Settings switches and theme dropdown,
the Pages list (switches and move buttons), the Macros layout at 1280 x 800.

Not verified: the browser approval card and a replacing pairing on screen (no pending request was seeded; wording is
unit tested); the Details for support alignment in a capture (checked by code); keyboard Tab order by hand; Windows runtime.

## Grouped remote home and sharper radii, 2026-12-21

The phone app and the browser client replace the bottom bar and the landscape rail with a grouped remote
home. The home is one scrolling screen: a header with the PC name, connection state and full screen
button (browser), then four group cards in the order of their first enabled page in the PC layout, and a
Settings row at the bottom. Cards carry live previews and quick actions: Monitor shows CPU and GPU
with bars and opens Usage and System with a segment switcher; Buttons shows the first four macro keys
with favicons or glyphs, confirm dots and the run confirm dialog and opens Macros; Media shows the track
caption and previous, play or pause and next, and opens Media; Input shows Keyboard and Touchpad chips
and opens that group with the chosen segment. A group with no enabled page is hidden, and the existing
empty state shows when every page is off. Two-page groups open with a back chevron, the group title and
a segment switcher; single-page groups open directly to the page title. The page content below is
unchanged, back and the system back button return home, rotation keeps the destination, wide screens
use a two-column home grid, and the home watches the system, macros and media streams only while it is
the active destination. The old shell files (`DeckTabBar`, `DeckRail`, `NavItem`, `TabBarSizing`,
`TabLabelFit`, `RailFit`, `RailScrollHint`, `TabPresence`, `PageIcons`, `SettingsNavItem` and their
tests) are deleted.

The browser client follows the same model: home route `#/`, `core/home-model.js` for the pure groups and
card state, `ui/home.js` for the cards and opened group header, and the old nav module is removed.
Page hash routes (`#/usage` and so on) still open their page with the group back header, Settings stays
at `#/settings`, and the iPhone Add to Home Screen hint stays on the pairing landing.

Sharper radii, per the owner's request: Android `DeckShapes` now uses card and tile 16, sheet top and
trackpad 20, tray 14, dialog 18, control, field, segment and inset 12, banner 10, key 8 and badge 6 dp.
The browser tokens are value-named `--r-8` 8, `--r-12` 12, `--r-16` 16 and `--r-20` 20 px, with every
usage updated and no old token names left. The desktop window keeps its own radii.

Verification: the grouped home, radii and favicon keys are covered by Android JVM tests, Node tests and
the headless Chromium driver (home cards, group header segments, back link, touchpad finger-sized touch
and drags outside the pad). They have not been looked at on a real phone or a real phone browser; the
phone rows are in [smoke-test.md](smoke-test.md), section 21. The desktop window has not been recaptured
for the site icon and pairing copy changes; those are unit tested and the pairing card copy is checked
by the tests only.
