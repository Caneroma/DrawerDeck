# Deck UI review

## Current pass: product polish

This section records the design of the polish pass. The Android app and the desktop window share
one palette, the same three typefaces and the same shell rules. The earlier teal design is kept
under "Previous pass (prototype)" at the end of this file.

### Palette

The values below are the Deck theme, the default. They are the tokens in
`android/.../ui/theme/Palettes.kt` (the `Deck` palette) and `crates/desktop/src/theme.rs`. On Android
every token is theme driven: `Color.kt` exposes each name as a getter that reads the active
`DeckPalette`, so the other themes in "Colour themes" below change the same names without call-site changes.

| Role | Hex | Desktop accessor | Used for |
|---|---|---|---|
| Ink | `#0B0C0A` | `bg()` | Screen background, launcher icon tile |
| Well | `#0D0E0B` | `well()` | Inset wells, the pairing link well |
| Surface | `#151613` | `surface()` | Cards, bars, sheets |
| Raised | `#1C1D19` | `raised()` | Raised controls and keys |
| Highest | `#262721` | `highest()` | Pressed and selected surfaces |
| Text cream | `#F3F1E8` | `text()` | Primary text |
| Soft text | `#D5D3C8` | `body()` | Body text |
| Muted | `#A3A599` | `muted()` | Secondary labels |
| Faint | `#8A8C80` | not a desktop constant | Tertiary labels (Android `DeckFaintMuted`) |
| Accent lime | `#DAFA9C` | `accent()` | "Act here" and "live" only. The text on lime is `#0B0C0A`. |
| Hairline | cream at 10 percent | `line()` | Separators |
| Strong hairline | cream at 20 percent (Android), 18 percent (desktop) | `line_strong()` | Stronger separators |
| Success | `#4ADE80` | `success()` | Connected and OK states |
| Warning | `#FBBF24` | `warning()` | Warnings and approval requests |
| Danger | `#F87171` | `danger()` | Deny, Remove, errors |
| Info | `#60A5FA` | Android `DeckInfo` | Informational states |
| Scrim | `#CC0B0C0A` and `#B30B0C0A` | Android `DeckScrim`, `DeckSheetScrim` | Behind sheets and dialogs |

The lime accent is also used on the selected tab in the phone's tab bar and on its indicator. That is
outside the "act here" and "live" rule in the design brief. It is kept for now and listed under open
decisions below.

Contrast was measured by `ContrastTest` (Android JVM tests) with WCAG relative luminance when the
tokens were set. Every pair in the test passes 4.5:1. The measured ratios are:

- Cream text on ink, surface and raised: 17.32, 16.05 and 14.98.
- Muted text on ink, surface and raised: 7.84, 7.27 and 6.78.
- Faint text on ink, surface and raised: 5.74, 5.31 and 4.96. This is the tightest pair.
- Lime on ink and surface: 16.93 and 15.69. Ink text on lime: 16.93.
- Semantic colours on surface: success 10.42, warning 10.88, danger 6.57, info 7.14.

Corner radii. The design brief names the family 12, 16, 22 and 28. The code uses these values:
12 (`md`), 22 (cards and tiles), 28 (sheet top corners and the touchpad). Four values are outside
the family: the Android tray is 20, the Android dialog is 24, the desktop card is 18 and the desktop
chip is 13. They are kept as built and listed under open decisions.

Press feedback. Pressed controls scale to 0.97 with a 90 ms ease-out tween and no bounce. On Android
this is `Modifier.pressScale`. On the desktop the pill buttons scale to 0.97 while the pointer is down.

### Colour themes (Android)

Every theme is dark. A theme is a `DeckPalette` in `ui/theme/Palettes.kt`: background, surface, raised,
highest, well, text, muted, faint, accent, accent dim, on-accent, the four semantic tones and the
outline alpha. Hairline (text at 10 percent), strong hairline (20 percent), outline (text at
`outlineAlpha`, 40 percent unless the contrast rule needs more), camera scrim (background at 80 percent)
and sheet scrim (background at 70 percent) are derived from those fields.

The picker is one full width card per theme, one per row, so every name is shown in full. Each card is
52 dp tall and paints the theme's own background, outline and text colour. It has the name on the left
and three 12 dp swatches (accent, surface, text) and a check mark on the right. The selected card has a
2 dp border in the current accent. Each card is a `Role.RadioButton` with the theme name as its description.
`PalettesTest` keeps every name at 22 characters or fewer.

`DeckPaletteState.current` holds the active palette. The root in `MainActivity` writes it from the
saved `themeId` in a `SideEffect` above `DeckTheme`. `DeckTheme` builds the Material colour scheme
from it. The picker in the settings sheet applies a theme as soon as it is tapped and saves it through
`InputSettingsStore`. The saved id is also copied to the `deck_theme_cache` shared preferences file, so
the first frame after a cold start already uses the saved theme.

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

Contrast rules, checked for every theme by `ContrastTest`:

- Text, muted and faint reach 4.5:1 on background, surface and raised.
- Accent reaches 4.5:1 on background and surface. On-accent reaches 4.5:1 on accent.
- Success, warning, danger and info reach 4.5:1 on surface. Danger also reaches 4.5:1 on raised.
- Neutral text reaches 4.5:1 on the pressed fill (highest).
- Accent text and icons (`DeckAccentLabel`) reach 4.5:1 on background, surface and raised. Fills, meters,
  indicators and borders keep the accent itself (`DeckPrimary`) and only need 3:1.
- Outline reaches 3:1 on background, surface and raised.
- Highest is at least 1.1:1 against raised, so a pressed fill is visible.

Official values for background, text and accent are kept. Where a rule failed, only muted, faint,
surface steps and semantic tones moved, plus the outline alpha for themes where 40 percent cannot reach
3:1. The `Deck` palette equals the values in the table above exactly, and `PalettesTest` checks this.
`DeckAccentLabel` is derived. It equals the accent when that passes 4.5:1 on every fill. Otherwise it
moves toward the cream text in 5 percent steps until it passes. Only GitHub Dark Dimmed (`#84ACDC`),
Dracula (`#C9A7F8`) and Nord (`#92C5D4`) differ from their accent. The accent itself is unchanged.

### Colour themes (desktop)

The desktop window offers the same ten themes as the phone, with the same ids, names and values.
`crates/desktop/src/palettes.rs` holds them. `Palettes.kt` is the source of truth. A unit test parses
that Kotlin file and fails when an id, name, colour, secondary colour or outline alpha differs.

The theme is chosen on the Settings card, in a Theme dropdown. Each entry shows three swatches (accent,
surface, text). Picking a theme applies it at once and saves it as `theme_id` in `desktop.json`. An
unknown id loads as Deck. `theme::apply_palette` swaps the current palette and re-applies the egui
visuals. Fonts are installed once at start.

The brand key mark keeps its fixed colours in every theme, so the logo and the window icon do not change.

Quiet buttons (`Tone::Quiet`, `Tone::QuietDanger`) are rounded rectangles, 12 px radius and at least
32 px tall. They have a raised fill and a 1 px outline at the theme's outline alpha. The label is the
text colour, or danger for QuietDanger. Hover uses the highest fill, press uses one step lighter, and a
disabled button is drawn at 45 percent alpha. `palettes::tests` checks the contrast rules for every theme.
Two transient fills are below 4.5:1 in some themes and are not covered by the rules: the pressed quiet
fill (4.07 in GitHub Dark Dimmed, 4.10 in One Dark) and the danger wash of QuietDanger hover (about 3.9
in several dark themes, the same wash the desktop already used).

### Type

- Funnel Display: display and headline text.
- Funnel Sans: titles, body text and labels.
- Martian Mono: micro labels, numeric values, tab labels and the pairing link.

The three files are bundled in `packaging/fonts/` with their OFL texts. On Android they are in
`res/font/` and set to weights 400, 500 and 600 through font variations. The Funnel Sans file
defaults to a light weight, so the weight is always set in code.

The desktop window cannot select variation axes, so it embeds static instances instead.
`scripts/gen-static-fonts.py` (fontTools) writes them to `packaging/fonts/static/` with the OFL texts
beside them: Funnel Sans 400, 500 and 600, Funnel Display 500 and 600, and Martian Mono 400 and 500.
Each static family keeps egui's own fonts as fallbacks. The desktop families are `Proportional`
(Funnel Sans 400), `sans-medium`, `sans-semibold`, `display` (Funnel Display 600, host name and large
headings), `display-medium` (card titles and button labels), `Monospace` (Martian Mono 400) and
`mono-medium`. Re-run the script after changing a variable file.

Micro labels use positive tracking. Tab labels are Martian Mono 10 sp with 0.3 sp tracking.

### Phone shell

Portrait (width at most height):

- Header, 56 dp: the title of the active page (titleLarge, one line, ellipsised; `Deck` when no page is
  visible), the connection label (`Connected`, `Connecting`, `Reconnecting`, `Pairing`, `Offline` or
  `Failed`) with its dot, the round-trip time in Mono when the connection is ready, and a settings gear
  in a 48 dp outlined circle. The host name is not in the header; it is in the settings sheet.
- Content, filling the remaining height.
- Bottom tab bar on a 1 dp hairline edge. The default tabs are Usage, Macros, System, Touchpad and
  Keyboard. Every tab shows an icon (see Icon tabs). When the count times 56 dp fits the width, every
  tab takes the same width. Otherwise the bar scrolls horizontally with 64 dp tabs and centres the
  selected tab. The tab bar is hidden while the keyboard (IME) is open.

Landscape (width greater than height):

- Left rail, 88 dp wide, with the page icons in 48 dp rows and a 2 dp indicator on the left edge. The
  rail has no settings item.
- A status strip above the content, 36 dp high, or 28 dp when the height is below 480 dp. It holds the
  page title, the connection label, the round-trip time and a 36 dp settings gear.

Layout decisions are in pure functions with unit tests: `DeckLayout` (`isLandscape`,
`isCompactHeight`), `tabsFitEqualWeight`, `tabScrollTarget`, `columnsFor` and
`touchpadArrangement`.

### Settings sheet and page rows

The settings gear opens one bottom sheet, scrollable and capped at 560 dp wide in landscape. Its
sections, in order, each with a micro-label heading:

- Title: `Settings`, then a muted line with the PC name and the short connection label.
- `PAGES`: one inset list of 52 dp rows. Each row has a drag handle (a 2 by 3 dot icon in a 48 dp
  target), the page icon, the page title and a visibility switch. Hidden pages show at 60 percent
  alpha. A hairline separates rows. The list ends with a `Reset layout` button, which asks first.
- `CONTROLS`: `Mouse pointer speed` (0.5x to 2.5x in 0.1 steps), `Natural scroll`,
  `Haptic feedback` and `Keep screen on while Deck is open`.
- A placeholder slot for the colour theme section.
- `THIS PC`: the PC name and `Forget this PC`, which asks first.
- Footer: `Deck` and the version name in Mono.

Reordering: drag by the handle at once, or long-press the title. The dragged row lifts (scale 1.03,
8 dp shadow) and follows the finger. The other rows slide one row height with a critically damped
spring (stiffness 400). The new order is saved once, on release. Each slot change gives a light tick
when haptics are on. Reduced motion (animator duration scale 0) uses snaps and no lift. Every row also
offers `Move up` and `Move down` as accessibility actions. The last visible page cannot be hidden.

The drag state is `PageDragState` and the maths is `moveItem`, `targetIndex` and `slotOffsetPx` in
`ReorderMath.kt`, with JVM tests. Custom macro pages were removed. A stored layout that still has
`MACRO_GROUP` entries loads without them, and keeps the order of the other pages.

### Icon tabs

Tabs and rail items use a 24 dp outline icon per page type instead of an uppercase label. The icons
are vector drawables in `res/drawable/ic_tab_*.xml`, tinted lime when selected and muted otherwise.

- Selected: the icon in lime, the page title under it in Martian Mono 10 sp, lime, on one line. The
  title slot is 12 dp high on every tab, so the icon does not move when the selection changes.
- Unselected: the icon only.
- Each tab has the page title as its content description, the `Tab` role and `selected` state. The
  selected tab also shows its title and the lime indicator, so colour is not the only cue.
- The fit rule: every tab takes an equal share when the count times 56 dp fits the bar. Otherwise the
  bar scrolls with 64 dp tabs. The rail is 88 dp wide with 12 dp inner padding, and a title longer
  than the rail is ellipsised to one line.
- Nothing here animates beyond the existing colour fade on press and selection.

### Macro key grid

Macros are a grid of square keys, sized by `macroGridSpec`:

- Gutters are 16 dp on each side and the gap between keys is 10 dp.
- Each key is between 84 and 120 dp square. The column count follows the width and stays between 3
  and 8.
- The icon glyph is 24 sp for up to two characters, 18 sp for three and 14 sp for longer text, so
  it stays on one line.
- A run strip below the grid shows the state of the last run. It reads "Running. Output appears when
  it finishes." while the macro runs, and "No output." when the output is empty. A Details control
  shows the output tail.
- A tap is accepted only when the connection is ready and the macro is not already running. An
  accepted tap gives a haptic tick when haptics are on.

### Low emphasis actions

Quiet actions (Refresh, Check again, Cancel, Forget, Reset layout, Details) share one look: a raised fill,
a 1 dp `DeckOutline` border (cream at 40 percent alpha) and a label, at 44 dp visible height with a
48 dp touch target. `DeckButtonTone` picks the colours. `Neutral` is cream text (the default),
`Accent` is lime text for the next step (Refresh, Check again, Paste pairing link), and `Danger` is
red text for removal (Forget, Remove, Reset). Pressed fills `DeckSurfaceHighest` and scales to 0.97.
Disabled labels sit at 45 percent alpha and the outline at half its alpha. `compact` gives the 36 dp
visible height used inside cards and sheet rows. `DeckActionPill` is the same look without a touch
handler, for rows that are already the tap target (the macro run strip). Refresh buttons take a
minimum width from the widest countdown label, so the label does not change the button width.

Contrast rule: the outline is a non-text control edge, so it must reach 3:1 against the ink
background, the surface and the raised surface. At 34 percent it reached 2.83:1 on the background,
so the alpha is 40 percent (3.48, 3.52 and 3.49). Labels must reach 4.5:1 on the raised fill: lime
14.64, danger 6.13 and cream on the pressed fill 13.31. `ContrastTest` enforces these pairs.

### Usage page

- Refresh is an icon everywhere (`DeckIconButton`, Accent tone): one at the top right of each card
  header after the state badge, one in the header for `Refresh all providers`, and one on each
  not-available row named `Check again`. The icon is 40 dp (36 dp compact) with the gear's raised
  fill and outline, inside a 48 dp touch target.
- While the lock runs the icon is disabled at 45 percent alpha and its accessible name reads
  `Refresh, available in 42s`, with the state `Locked`. A tap turns the icon once in 600 ms, unless the
  system animator scale is 0. The rate limit notice is still a snackbar.
- Cards no longer show `Updated ... ago` or `Next check in` lines. The state badge (Live, Stale, Sign in
  needed) and the warning banner carry the status.
- Each card header reserves a 28 dp logo slot at the start for a later change. It draws nothing yet.

### Landscape rules

- Touchpad, landscape: the pad takes the remaining width. A 112 dp column on the right holds Left,
  Right and Drag as segments, each at least 56 dp high. Portrait: the pad sits above the button tray
  and takes the remaining height. The hint line at the top of the pad fades after the first touch.
- Keyboard, landscape: two equal scrolling panes. The left pane holds the title, the text field, the
  offline banner, Send and Backspace. The right pane holds Media, Special keys and Shortcuts.
  Portrait: one scrolling column with the same groups in the same order.
- Key grids on the keyboard use 3 columns below 480 dp of width, 4 columns from 480 to 719 dp and 6
  columns from 720 dp. The width is the width of the grid's own pane.
- Usage cards are in columns at least 300 dp wide, so landscape phones show two columns.
- System cards are in columns at least 300 dp wide. Portrait phones show one column and phone
  landscape (about 660 dp of content) shows two.

### System page

- Essentials come first: CPU (load with the sparkline, and the package or Tctl temperature), GPU
  (only when the host reports GPU data), Memory, Disk space (the summary of the disks, and the hottest
  drive temperature) and Network (down and up rates). The footer shows host name, OS and uptime.
- Disk space is one card. Its header shows the hottest drive temperature. The body shows the used
  share of the primary volumes as a large percent, the line `used of total` in muted text, and one
  meter (lime, amber from 85 percent, red from 95 percent). The totals add the primary volumes only.
- Mounts are tidied first: pseudo and transient mounts (`/tmp`, `/run`, `/snap`, `/dev`, `/sys`,
  `/proc`, docker and container stores, AppImage `/.mount_` paths) and volumes under 1 GiB are hidden.
  Volumes with the same total and used bytes are one filesystem and show once, under the shortest
  mount path, with a `+N more mounts` note.
- The Volumes drop-down under the summary is collapsed by default and shows the mount count. Expanded,
  it lists each primary volume with its meter, then an `Also mounted` list with the hidden and merged
  mounts, which have no meters. The drop-down is hidden when one volume is the only mount. With no
  primary volume but some hidden mounts, the card says `No disks reported` and still shows the drop-down.
  With no disks at all the card is not shown and drive sensors stay in Other sensors.
- The Volumes header and the Other sensors header share one expandable header. Each has its own saved
  expanded state.
- Each sensor is assigned to a hardware section by `classifySensor`, which reads the lower-cased
  group and label text. Fans go to CPU or GPU when their label says so, and to Cooling otherwise.
- Every other sensor sits in one collapsed "Other sensors" card with its count. Expanded, it lists the
  sensors in sub-groups named CPU, GPU, Memory, Storage, Network, Cooling and Board and power. Every
  sensor and disk appears in exactly one place: a disk in the Disk space card, a sensor in a section
  card or in Other sensors.
- Temperature colours: below 70 C is cream, 70 C up to 85 C is amber (`DeckWarning`), and 85 C or more
  is red (`DeckDanger`). NaN, infinite and negative readings count as normal. Lime is never used for a
  temperature.
- Wide screens: cards flow into two or three columns. CPU and GPU sit side by side in the first row,
  each taking a column. Without a GPU, the CPU card spans the full row while fewer than three cards are
  shown. The Other card and the footer always span the full width.
- The grouping and the colour bands are covered by JVM tests. The layout has not been checked on a
  phone or an emulator.

### Media page

- Shows what the PC is playing: artwork (a square tile, 22 dp radius, hairline border, music glyph
  while loading or when there is none), the title (two lines), artist and album (one line each), a
  seek bar with the position and total in Martian Mono, and the controls. Artwork is decoded off the
  main thread, downsampled to 512 px, and kept in an LRU of 8 bitmaps.
- Controls: previous, a 64 dp lime play or pause (56 dp on compact screens), next; then back 10 s,
  forward 10 s, and shuffle and repeat when the player supports them. Shuffle and repeat are lime when
  on, and repeat cycles off, all, track. Then mute and a volume slider with the percentage, or `Vol -`
  and `Vol +` when the PC cannot report its volume.
- The position moves on the phone while playing: the snapshot position plus the time since the snapshot
  arrived on the phone, capped at the duration. Duration 0 reads `Live`.
- Drags preview the value and send on release (seek), or at most every 80 ms plus the final value
  (volume). Play, pause and mute update at once and yield to the next snapshot.
- Several players show a chip row above the artwork; the active chip has a lime outline.
- States: `Looking for media on this PC` while loading, the host's reason when media is unavailable,
  `Nothing playing` with no player, and the last track dimmed when a player is stopped.
- Wide screens put the artwork on the left and the controls on the right. The album line is hidden
  under 400 dp of height.
- Visually checked only in the icon contact sheet; the layout is not verified on a phone yet.

### Desktop window

- The window starts at 1120x700 and its minimum size is 880x560. From 860 px wide it uses two columns
  (see the wide layout below). Below 860 px it falls back to one centred column, at most 680 dp wide,
  with 16 dp margins, with the cards stacked in the order pairing request (when one is waiting),
  Checks, pairing, paired devices and settings.
- Cards are 18 dp radius with a hairline border.

#### Wide layout (two columns)

- Left column, scrolling on its own: the brand header with the status pill, host name, status row and
  mode chip, then the Checks card, the Settings card and the paired devices card.
- Right column, scrolling on its own: the pairing request card when one is waiting (amber edge, same
  buttons, scrolled into view), then the Pair a phone card. The QR code is the largest element. It is
  sized to the largest whole-module square that fits the column, at most 12 px per module, on a white
  tile with a 4-module quiet zone. From 560 px of column width the three steps and the link well sit
  beside the QR; below that they sit under it.
- Footer across the full width: the closing or background note on the left and Quit Deck Host on the
  right. The starting and error cards are centred, 640 px wide at most.
- Column widths: the left column is 40 percent of the row, kept between 340 and 460 px, with a 20 px
  gap and 20 px outer padding. The pure rules live in `crates/desktop/src/layout.rs` and are unit tested.
- Pill buttons. Primary buttons are lime (Approve, Copy link, Fix and Retry). Quiet buttons are outlined.
  Danger buttons are outlined in red (Deny and the confirm step of Remove).
- Mode chip, in the sans face so it fits in one line.

### Verified, and not verified

Verified on one OnePlus CPH2649 (Android 16), portrait and landscape, in two checks:

- First device review, build `f07933b`: the shell, Usage, the System hero and the landscape
  keyboard looked right. The review found these defects, which Task 5b fixed: the tab bar clipped the
  KEYBOARD label, the rail labels touched the edge, the System CPU temperature tile was garbled and
  the network values were ellipsised, the landscape hero was too tall, the touchpad kept a navy
  gradient, and Usage showed one column in landscape.
- Second check, after Task 5b: the five-tab portrait bar fits, the System tiles render, and the
  touchpad uses the ink palette.

Not verified on a device:

- The Task 5b landscape rail width (112 dp), and the usage column count in landscape after the
  card width change.
- The macro key grid and the run strip.
- The MEDIA group on the keyboard page.
- The settings sheet, including the mouse pointer speed slider, the switches and the page drag.
  The drag uses an immediate drag on the handle and a long press on the title. Whether the sheet's
  own scroll and drag-to-dismiss yield to it on a real phone is not verified.
- The usage Not available rows, the Wait label and the refresh lock.
- The discovery label in the connection pill.
- Keyboard behaviour with the IME open in landscape, and rotation with drag lock held.
- Font scale 1.3 and phones narrower than 360 dp.

Desktop:

- Captured under Xvfb in an Arch container (Task 10): the default 560 px width, the minimum 460 px
  width, the all-OK "Ready to pair" state, the pairing area and a live-mode Action row. The first
  capture at 460 px overflowed by about 17 px because the mode chip used the monospace face. The chip
  now wraps and uses the sans face.
- Not captured: the settings card and the paired devices card with Remove. The Fix flow was not run
  on a real polkit prompt.
- Task 18 captures under Xvfb in an Arch container, dev mode with a loopback bind: 1120x700 (default),
  880x560 (minimum), 1600x900, 560x840 (narrow fallback) and the wide error card. The pending pairing
  request card in the wide layout was not captured; no simulated request was made.
- Not verified: rendering on a real desktop session, DPI scaling, and Windows.

Reduced motion was not reviewed in this pass. Do not claim it is handled until it is checked.

### Open decisions

1. The lime accent on the selected tab. The brief reserves lime for "act here" and "live". Moving the
   selected tab to cream would fit the brief.
2. Radii outside the 12, 16, 22, 28 family: tray 20, dialog 24 (Android), card 18 and chip 13
   (desktop). Either align them to the family or record them as the chosen values.
3. Hairline strengths: the brief says 10 to 14 percent. The code uses 10 percent for hairlines and
   18 to 20 percent for strong hairlines.
4. Reduced motion on the phone and the desktop: review and test before the claim is made.

## Previous pass (prototype)

Everything below this heading describes the first prototype: the teal palette (`#5EEAD4`), the
earlier tab bar, the earlier Rust terminal interface and the first desktop window. It is kept as a
record. Where the current pass changed a value, the current section above is the reference. The
original title of this file was "Deck UI review (Apple-design polish pass)".


Date: 2026-12-19
Scope: Task 16 final presentation pass for the Android app and the Rust PC host terminal UI.
Commits: Android `9801248` + `d8592e9`; Rust PC CLI `9821fed` + `b735638` + `ff51846`.

### Gate

Task 16 ran only after Tasks 1-15 were complete, reviewed, and the full controller check
passed on commit `4e75e8d`: `./scripts/check.sh` exited 0 with Rust fmt, clippy, workspace
tests, the Windows GNU host target check (mingw 16.2.0), Android JVM tests, and a debug APK.

### Principles used

Source: the `apple-design` skill (clarity, hierarchy, restraint, direct labels, agency,
craft, familiarity, flexibility, responsibility, and delight through craft; response on press,
critically damped feedback, no decorative loops, reduced-motion friendliness, optical
typography, accessibility).

The working idea for Deck is **"quiet precision instrument"**:

- Near-black backdrop, layered deep blue-black surfaces separated by tone and hairline
  highlights rather than outlines everywhere.
- One signal teal accent for interaction and live state; semantic colors reserved for
  meaning (success, warning, danger, info).
- Large, aligned tabular numerals for live readings; tracked micro labels for structure;
  tight leading and negative tracking on display/title text; comfortable body leading.
- A small, related corner-radius family instead of random mixed radii: outer cards/tiles
  22dp, sheets 28dp top, dialogs 24dp, controls/fields/insets 16dp, banners 14dp, keycaps/
  compact controls 12dp, badges 8dp.
- Press feedback starts on press-down (scale 0.97, short ~90ms tween, no bounce); page
  content still renders through a plain `when` so watch subscriptions and Touchpad drag-lock
  disposal are never overlapped by a cross-fade.
- No glassmorphism/gradient mesh, no pill-heavy chrome, no fake data, no new dependencies,
  fonts, or assets.

### Android: before/after

Before the pass the UI was functional but read like Material scaffolding: only 9 of 15
Material typography slots were set with no tracking strategy, several color roles fell back
to baseline defaults, corner radii were literals across 8-20dp, and every screen leaned on
one-size bordered cards plus default `Button`/`OutlinedButton`/`TextButton` controls.

#### Design foundation

- **Color (`ui/theme/Color.kt`, `Theme.kt`)**: completed all Material3 dark color roles
  (inverse roles, errorContainer, surface containers/bright/dim, scrim, outline variants,
  surfaceTint) while keeping the spec's `#0A0F14` backdrop, layered surfaces, and `#5EEAD4`
  accent. Added hairline/scrim/well tokens; removed unused soft tokens during the review fix.
- **Type (`ui/theme/Type.kt`)**: all 15 Material3 slots on platform sans with size-specific
  tracking: -1.2sp at displayLarge tapering to -0.25sp at titleLarge, body near zero, labels
  positive. Added `DeckMicroLabel` (11sp SemiBold, +1.2sp) and monospaced hero/value styles
  with `fontFeatureSettings = "tnum"`; kept `DeckMonoNumeric` and `DeckMonoSmall`.
- **Spacing/shapes (`ui/theme/Dimensions.kt`)**: `DeckSpacing` (2/4/8/12/16/20/24/32dp;
  20dp screen gutter, 14dp card gap) and `DeckShapes` (card/tile 22, sheet 28 top, trackpad
  28, dialog 24, tray 20, control/field/inset 16, banner 14, key 12, badge 8). Tokens are
  wired across screens; remaining corner literals are only 2dp accent bars, 4dp meter ends,
  and the brand mark.
- **Components (`ui/components/DeckComponents.kt`)**: restyled `DeckCard`, `Meter` (8dp
  animated fill), `StatusBadge` (dot + label), `EmptyState`, `ConnectionPill` (dot + label),
  `SectionHeader`. Added `DeckInset`, `DeckMicroLabel`, `DeckInfoBanner`, `DeckPrimaryButton`,
  `DeckSecondaryButton`, `DeckQuietButton`, `DeckMiniButton`, `DeckKey`, `DeckMark` (Canvas
  brand glyph), `DeckSpinner`, shared text-field colors, and `Modifier.pressScale`.
- **Touch targets and feedback**: every custom button/key/segment/tab/scanner action uses
  `defaultMinSize` to keep at least 48dp in both dimensions; `pressScale` uses
  `MutableInteractionSource` + `collectIsPressedAsState` + `animateFloatAsState` (90ms tween,
  no overshoot); color tweens are 90-160ms. No infinite decorative animation exists.

#### Screen changes

| Screen | After |
|---|---|
| DeckHome | Composed header with tracked `DECK` micro label, prominent ellipsized host name, status dot/label + monospaced RTT in one meta line, tonal `Pages` control; horizontally scrollable tonal tab selector with animated selected background; custom snackbar styling; no full-width divider. Watch, pages-store, sheet, and forget logic unchanged. |
| Usage | Wider 20dp gutters; plan eyebrow above provider name; quiet status dot/label; freshness + 48dp quiet Refresh; semantic accent-bar banners; tracked group labels; large right-aligned tabular used-percent values; 8dp meters; intentional danger for limit reached. Clock, copy, Ready gating, and stale-data behavior unchanged. |
| System | CPU is a hero tile with 36sp value and integrated smoothed 60-sample sparkline (midpoint quadratic smoothing ends with a forward `lineTo`, fixing the review-found tail hook); equal-height Memory/GPU tiles and a horizontal CPU temp tile; Network in a recessed inset; hardware sensors grouped in insets with hairline row dividers; storage rows with meters; single host/OS/uptime footer (removed duplicate header line). All data/fallback logic unchanged. |
| Macros | Macro tiles are 22dp tonal keys with host-accent wash/edge, 12dp glyph well, tracked group micro label, semibold label, muted description, press scale, clear running/disabled state, and quiet Confirm/Run hints. Confirm dialog styled. Latest-run card sizes naturally (outer 190dp cap removed after review; grid keeps its own scroll weight) with a bounded scrolling output well (84dp max), native-sized card, status dot/label, error, and no stale output while running. Confirm/busy/debounce behavior unchanged. |
| Touchpad | Gesture/pointerInput/drag-lock code unchanged. Presentation: quiet guidance, semantic offline banner, 28dp tonal trackpad plane with subtle two-step vertical tone, hairline edge, primary 1.5dp edge + soft wash + "Drag lock active" while locked; bottom controls are a single 20dp tonal segmented tray with hairline separators and three 56dp segments (Left, Right, Drag/Drag on) with press feedback. |
| Keyboard | Added "Keyboard" heading; 16dp token field well with custom colors (same OutlinedTextField IME Send/buffer behavior); semantic offline banner; Send/Backspace as system buttons; special keys and shortcuts as 12dp tactile keycaps in 3-column grids (Down from 4 columns in review so "Backspace" and "Select All" fit at 320-360dp), 48dp+ targets, same labels/events. |
| Pairing | Custom `DeckMark`, tracked `PAIR YOUR PHONE` eyebrow, tight 36sp "Deck" headline, preserved supporting copy; calm busy inset with compact spinner + status + Cancel; danger banner for errors; 56dp primary Scan QR CTA; quiet paste-link toggle; 16dp well field + Pair action; numbered 01/02 PC steps inset. All states/strings/parsing unchanged. |
| QR scanner | CameraX + ML Kit + permission code unchanged. Viewfinder uses custom corner brackets (no full outline) at a responsive aspect ratio, top bar/hint/error/action sit on `DeckScrim` for contrast over any camera scene; hint/error/action column is vertically scrollable for short/landscape viewports; permission states restyled with 48dp+ controls. |
| Pages sheet | 28dp top sheet with system surface, quiet handle, explicit scrim, stronger title + copy; page rows are one grouped inset list with hairline dividers; primary-colored switches, 48dp Up/Down/Remove tonal controls, last-visible caption, fixed `Page title` + `Optional` field, radio column with `selectableGroup()`, quiet danger Forget, 52dp primary Done. Draft/commit/gating and Forgetting confirm behavior unchanged. |
| MainActivity | Explicit dark transparent system bars (`SystemBarStyle.dark(Color.TRANSPARENT)`) for the fixed dark theme; no pairing/service logic changes. |

### Rust PC client terminal UI: before/after

The PC host is a CLI; its UI is help text, the pairing panel, the approval prompt, and logs.

- **`--help`**: product-focused description ("Connect the Deck Android app to this PC over
  your local network."), plain-language flag descriptions (all flags/behavior preserved),
  and three real examples. The dev example's "loopback only" label is now truthful (see
  loopback fix below).
- **Startup panel**: tracked `D E C K   H O S T` wordmark, one-line purpose, aligned
  metadata (Host name, Host id, Mode, Addresses, Data dir, Config, Macros, SHA-256
  fingerprint), clear mode labels (`Development: simulated usage, sensors, and input` vs
  `Live: real providers and PC sensors`), a three-step `PAIR A PHONE` block, single-use and
  trust reminders, and a loopback-only note when the actual bind IP is loopback. The raw
  terminal QR and single-line `Pairing link: deck://pair?...` remain intact and are the only
  lines allowed to exceed 80 display columns. Every other metadata line wraps by display
  width (CJK/emoji counted as 2, combining marks 0) and never truncates connection or
  verification data.
- **Refreshed code panel**: distinct compact `NEW PAIRING CODE` layout (QR, pairing link,
  refresh cadence, single-use reminder) instead of repeating the full startup metadata.
- **Loopback truthfulness fix**: advertised address selection now uses the actual bound IP:
  a loopback bind (including dev modes) does not discover or list LAN/Docker addresses, only
  explicit configured `--advertise` entries plus the loopback address. The warning is keyed
  to the real bind state (so it still shows if explicit addresses are present) and says a
  real phone needs a restart with `--bind 0.0.0.0:47653`; `--advertise` only adds another
  reachable address. Non-loopback binds do not show the loopback warning. This corrected a
  panel claim that previously listed unreachable LAN addresses in dev loopback mode.
- **Pairing request/approval**: transitions from one dense line to a calm `PAIRING REQUEST`
  block with `Device`, `Address`, `Requested access` using human labels (Usage limits, PC
  metrics, Macros (view), Macros (run), Mouse & keyboard), the cue "Only approve if you just
  scanned or pasted a pairing code from this PC." (covers the paste flow), and
  `Approve this phone? [y/N] `. Untrusted device names/addresses are stripped of control
  characters/newlines, whitespace-collapsed, and length-bounded before display so they cannot
  fabricate extra prompt lines. Approval semantics are unchanged: stdin mutex, blocking
  read, trimmed lower-case `y`/`yes` only, default deny.
- **Logging**: runtime `tracing` output now goes to stderr in compact form without target
  noise or timestamps, `RUST_LOG` still applies, ANSI is enabled only when stderr is a TTY,
  and the redundant startup info line was demoted to debug so the panel is not preceded by
  log noise. Existing security/audit events are unchanged and never include tokens,
  credentials, typed text, or macro output.
- **Generated templates**: `config.toml` and `macros.toml` template comments explain
  sections, defaults, overrides, append semantics of `--advertise`, and direct-argv execution;
  all keys/defaults/values are unchanged. The commented macro example is Windows-valid
  (`cmd` + `["/C", "echo hello"]`).

### Review findings resolved

Android (fresh Apple-design review): sparkline tail quadratic to previous sample caused a
backward hook (now ends with a forward line); latest-run card's outer 190dp cap collapsed the
output well with errors/large fonts (cap removed, only output well scrolls); `DeckMiniButton`
`"Up"` was narrower than 48dp (all custom compact controls now enforce 48dp minimum); dead
tokens removed/wired, `DeckInset` doc fixed, keyboard grid changed 4→3 columns, scanner bottom
controls scrollable. Scoped re-review: all addressed, no new Critical/Important breakage.

PC CLI (fresh review): panel lines were not truly bounded for >80-column values and the wrap
test did not enter the wrap path (display-width wrapping + >80/CJK/emoji tests added);
loopback warning gave bad `--advertise` guidance and disappeared with explicit addresses
(bind-state tracking + corrected copy/tests added). Minor items fixed: paste-inclusive trust
cue, accurate config-template flag comments, Windows-valid commented macro example, and
prompt-field sanitization with spoofing tests. Controller also caught and fixed unreachable
LAN/Docker addresses being advertised on loopback binds. Scoped re-review: all addressed, no
new Critical/Important breakage (one minor note: a few BMP emoji/symbol ranges are still
counted as width 1).

### Final review fix wave

The final whole-branch review found one Important client issue and four bounded Minor items,
all fixed in the follow-up commit:

- **Android connect/handshake watchdog:** `DeckConnection` now arms a per-attempt watchdog
  (~10 s default, constructor-configurable for tests) from socket launch through TLS/WebSocket
  setup (including before `onOpen`), `AwaitingHello`, `AwaitingPairResponse`, and
  `AwaitingAuthResult`. On expiry it cancels the socket and routes through the existing
  pairing next-candidate/failure or paired reconnect/backoff paths; deadlines are cancelled
  on phase progress, `PairPending` (pairing then waits unbounded for host approval),
  `Ready`, stop/connect/startPairing, and terminal failures. `DeckConnectionWatchdogTest`
  proves these paths under virtual time with a fake OkHttp client/WebSocket, including no
  late timeout after Ready/stop and QR `host_id` binding.
- **Pairing QR `host_id` binding:** pairing now rejects a valid-looking `ServerHello` whose
  `host_id` differs from the QR payload's `host` with the generic invalid-handshake failure;
  paired-auth behavior is unchanged.
- **Host WebSocket upgrade timeout:** `accept_async_with_config` is wrapped in a 5 s timeout
  (same order as TLS accept), mapping expiry to a WebSocket handshake timeout error; a
  duplex-stream unit test injects a 25 ms timeout instead of adding suite lag.
- **OpenCode auth messages:** env-sourced key errors name the configured env variable;
  fixed/static test keys use generic configured-key wording without echoing the key.
- **Docs hygiene:** fixed `LibreHardwareMonitor` typo in `docs/security.md` and ignored
  `.superpowers/` in the root `.gitignore`.
- Controller-deferred Minor findings (router cross-forwarder watch ordering/client
  older-timestamp guard, draining queued connection events on stop/stale-event checks, and
  client-side keyboard text >4096 bytes) were intentionally left unchanged as follow-ups.

### Verification evidence

- **Portable Linux packaging wave (Task 21, 2026-12-19):** packaging/scripts/docs only: no
  Rust/Android/UI/protocol changes, so the Task 20 visual verification above still applies.
  `./scripts/build-desktop.sh` exited 0 and built the Linux desktop binary inside Debian 11
  via Docker (`packaging/linux/Dockerfile.build`, glibc 2.31, Rust 1.100.1) plus the Windows
  GNU cross release: `dist/linux/deck-host` 19,136,056 bytes, SHA-256
  `69d880ac116bed12cf14f1de6f9ab029d5b38bc02df4b097cc2ec351472887aa` (stripped x86-64 PIE,
  highest needed symbol `GLIBC_2.30`, within the `GLIBC_2.31` limit; the previous host build
  needed `GLIBC_2.43`), `ldd`/NEEDED only `libdl`, `libgcc_s`, `libpthread`, `libm`, `libc`
  (X11, Wayland, GL/EGL load from the target system via dlopen at runtime);
  `dist/linux/Deck Host-x86_64.AppImage` 8,473,080 bytes, SHA-256
  `79712e210f026ed466c72fda0615de7e5a6b5f0be5cbe0eedb786f4a33146226`, `.sha256` sidecar
  verified with `sha256sum -c`; AppImage validation extracted it with `--appimage-extract`
  (AppRun, `usr/bin/deck-host`, `deck-host.desktop`, `deck-host.svg`, `.DirIcon`, hicolor icon
  present; payload identical to `dist/linux/deck-host`) and ran the extracted `AppRun --help`
  from a path containing spaces. Launch smoke on this KDE Wayland desktop (temporary data
  dirs, loopback ports 47656–47658; `~/.local/share/deck` untouched): both the portable
  binary and the AppImage (`APPIMAGE_EXTRACT_AND_RUN=1`) listened on their port and stayed
  alive (manual `timeout 6s` runs exited 124; script smoke stopped them cleanly), with only
  the known non-fatal `xkbcommon` en_IN Compose warnings on stderr. Docker image build took
  90s, the first container build 107s (cargo 1m45s), and the final incremental full build 6s.
  `dist/linux/Deck Host.desktop` content is unchanged and passes `desktop-file-validate`
  (Exec/Icon point at `dist/linux/deck-host` / `deck-host.svg`); `dist/windows/Deck Host.exe`
  and `deck-host.exe` are unchanged (39,217,295 bytes, SHA-256
  `014e5d5aace10e64af12e03e06b41c69e8e6bbb5a314bfeb310c62e2874f1f8f`, PE32+ Subsystem
  `00000002 (Windows GUI)`). Not verified: launching on each distro in the compatibility
  matrix (Ubuntu 20.04/22.04/24.04, Debian 11/12/13, Mint 21+, RHEL/Rocky/Alma 9+, Fedora,
  Arch/Manjaro, openSUSE Leap 15.5+), a FUSE-mounted AppImage launch, non-x86_64, headless or
  no-OpenGL hosts, and musl-only distros; that range is inferred from the `GLIBC_2.30`
  symbol ceiling and linked sonames, not executed there.
- **Desktop app wave (Task 20, 2026-12-19):** full `./scripts/check.sh` after adding
  `crates/desktop` (`deck-desktop` GUI host), packaging/scripts, and docs updates: **PASSED**
  (exit 0). Rust fmt/clippy pass; Rust workspace tests: **177 passed** (prior 152 + 25 new
  pure unit tests in `crates/desktop`: scope label mapping, approval sanitization, QR
  matrix/finder patterns/runs/layout for a ~312-char URI, refresh interval, advertised-address
  selection with loopback vs LAN discovery, CLI arg parsing, `GuiApprover` decisions/dropped
  replies, macros template permissions, and a full `HostRuntime` bind-failure → retry → Ready
  → stop → port-rebind test); Windows target checks:
  `cargo check -p deck-host --target x86_64-pc-windows-gnu` and
  `cargo check -p deck-desktop --target x86_64-pc-windows-gnu` both passed with mingw
  16.2.0; Android JVM tests (`:app:testDebugUnitTest`): 130 passed (unchanged); Android debug
  APK (`:app:assembleDebug`): built at `android/app/build/outputs/apk/debug/app-debug.apk`
  (36,128,916 bytes, SHA-256
  `2cb6c31890e05a82d474b637bfef3bc8da2c22df2037d08b86f2a9b441a17aef`, unchanged).
  `./scripts/build-desktop.sh` built Linux release (`dist/linux/deck-host`, 26,489,192 bytes,
  SHA-256 `d88f03dd660ce7594566e59c9009f42bb6a6a3e8fbdfcf3101c584bf84941c36`), generated the
  `.desktop` launcher (absolute `Exec`/`Icon`, `Terminal=false`) and icon SVG, passed
  `desktop-file-validate`, and cross-built the Windows GNU release
  `dist/windows/Deck Host.exe` (39,217,295 bytes, SHA-256
  `014e5d5aace10e64af12e03e06b41c69e8e6bbb5a314bfeb310c62e2874f1f8f`, PE32+ `Subsystem
  00000002 (Windows GUI)`, imports only standard Windows system DLLs). Linux release GUI
  smoke (temporary data dirs, loopback ports only; see addendum): window opened and rendered
  the running state in both `--dev` (127.0.0.1:47654) and live mode (127.0.0.1:47655, config
  + macros templates created 0600), host listened on the configured port, no stdout, exit 124
  from `timeout`; a port-busy launch rendered the error card. Windows runtime and real-phone
  pairing through the window were **not** run here.
- Final full `./scripts/check.sh` (earlier, after the Linux `/dev/uinput` input backend): **PASSED** (exit 0). Rust fmt/clippy pass; Rust workspace tests: 152 passed
  (10 net new: 12 pure unit tests in `input/linux.rs` for key/modifier/button mapping,
  scroll direction, chord ordering, and US-layout ASCII text encoding/rejection, while the
  two non-Windows platform-sink tests are now gated to non-Windows/non-Linux platforms so
  tests never open `/dev/uinput`; the prior 142 included the hwmon/nvidia-smi sensor tests,
  and 8 OpenCode Go credential auto-discovery tests); Windows GNU host target check
  (`cargo check -p deck-host --target x86_64-pc-windows-gnu`, mingw 16.2.0, including
  bundled SQLite via `rusqlite`; `evdev` is target-Linux only and cfg-excluded): passed;
  Android JVM tests (`:app:testDebugUnitTest`): 130 passed (unchanged); Android debug APK
  (`:app:assembleDebug`): built at `android/app/build/outputs/apk/debug/app-debug.apk`
  (36,128,916 bytes, SHA-256
  `2cb6c31890e05a82d474b637bfef3bc8da2c22df2037d08b86f2a9b441a17aef`, unchanged). The full
  check log was captured and the script exited 0. No on-device, Windows-runtime, Windows
  LHM/hardware, live laptop sensor-display, or live Linux `/dev/uinput` virtual-device
  injection verification was part of that automated wave; the caveats below still apply.
  Linux hwmon/nvidia-smi behavior is covered by fake sysfs and fixture command tests only,
  Linux uinput behavior by pure mapping/encoder tests only, and real OpenCode Go payload
  validation still depends on the user's credentials and network.
- CLI smoke: `cargo run -q -p deck-host -- --help`; dev loopback smoke (plain and with
  `--advertise`) confirms panel output, raw QR/link, and the loopback warning; exit 124 from
  `timeout` is expected. Unit tests cover wrapping, wide Unicode, long values, mode labels,
  refresh panel, loopback/non-loopback warnings, approval request formatting, answer
  parsing, and prompt-field sanitization.
- No behavior, protocol, API, dependency, Gradle/version, or toolchain changes were made in
  the Android polish; the CLI changes are presentation plus the controller-approved
  loopback-advertised-address truthfulness correction. No tests were weakened.

### Real-device smoke addendum (2026-12-19)

After the final checks, a OnePlus CPH2649 (Android 16, SDK 36) was connected by USB and the
current debug APK was installed with `adb install -r`. A temporary `deck-host --dev` was run on
the Linux laptop with `adb reverse tcp:47653 tcp:47653`, so the phone reached `127.0.0.1:47653`
over USB. Verified on the physical device with screenshots/UI dumps, host logs, and service
state:

- APK install and cold launch; pairing onboarding rendered cleanly; paste-link flow plus host
  approval prompt (device/address/human-readable scopes/trust cue/[y/N]) and approval.
- Notification permission prompt, paired Home, live `Connected · 4 ms`, foreground
  `DeckForegroundService` reporting `isForeground=true` with `deck_connection` channel.
- Live Usage cards (simulated Claude/OpenCode Go/Antigravity values), System page (CPU hero +
  sparkline, Memory/GPU/CPU temp/Network/Hardware), Macros page tiles with a real dev macro
  run showing `LATEST RUN / Succeeded / [stdout] hello`, Pages sheet grouped list + scroll +
  Done, Touchpad page plane/segmented tray, Keyboard page 3-column keycaps with full labels.
- Pages -> Forget this PC -> confirm returned to onboarding and the foreground service stopped.
- The temporary host, FIFO approver, temp data, and `adb reverse` rule were removed; the app
  remains installed and reset to onboarding for manual testing.

Not covered by that smoke run: camera/ML Kit QR scanning (pairing used the paste-link flow),
same-LAN pairing (USB `adb reverse` was used), actual touchpad/keyboard effect on the PC
(that run used `--dev` mock input; Linux real mode now injects via `/dev/uinput` when
writable and still needs live smoke verification), reconnect after host
loss/restart, rotation/large-font/landscape visual checks, real provider/LHM/Keystore-verified
credentials, and any Windows runtime/terminal behavior. Those remain hardware checks below.

### Desktop app (Task 20 addendum, 2026-12-19)

`crates/desktop` adds a one-click native window around the existing `deck-host` server (no
Android, protocol, core server, or CLI behavior changes). Look and feel follows the same
"quiet precision instrument" system as the Android app and CLI:

- **Window:** "Deck Host", 560x840 logical (min 460x660, resizable, scrollable), near-black
  `#0A0F14` backdrop, `#121A22` cards with `#1C2833` hairlines and 18px radii, `#1B2630` raised
  controls, `#5EEAD4` teal accent, `#E6EDF3` text, `#8B9AA8` muted text, semantic
  green/amber/red. No font or image assets are bundled; the brand mark and app icon are drawn
  in code.
- **Header:** teal 3-bar brand tile, tracked `DECK HOST` micro label, "Connect your phone to
  this PC", status pill (green `Running` / amber `Starting` / red `Stopped`), large host name,
  status row with green dot + `Running` + primary address in monospace (`+N more` when
  multiple addresses), and a mode chip (`Live: real providers and PC sensors` with teal dot,
  or `Development: simulated usage, sensors, and input` with amber dot). Hovering `DECK
  HOST` reveals host id and SHA-256 fingerprint.
- **Starting:** calm card with a small teal spinner, "Starting Deck Host…", and the data dir.
- **Pairing card:** "Pair a phone" heading with `Code refreshes every Ns`, amber loopback
  warning when bound to loopback (tells the user to set `bind = "0.0.0.0:47653"` in
  `config.toml` or launch with `--bind 0.0.0.0:47653` and restart), or the LAN/firewall hint
  in live non-loopback mode; a centered crisp QR code (white rounded tile, ≥4-module quiet
  zone, black modules on integer cell sizes, ~292-324 px at default width), three numbered
  teal-circle steps, a darker selectable monospace URI well, a **Copy link** button with
  brief `Copied` feedback, and the rotation/single-use note. A long URI (~300+ chars) wraps
  in the well and still keeps 4 px modules at the minimum window width.
- **Pairing request card:** appears at the top of the content (above the pairing card) with
  an amber 1.5px border, tracked amber `PAIRING REQUEST` label, "Waiting for your decision",
  title "Pairing request", Device / Address / Access rows (access listed with teal dots in
  human-readable names), an amber-tinted trust-cue inset ("Only approve if you just scanned
  or pasted a pairing code from this PC."), and large equal-width **Approve** (teal fill,
  dark ink) and **Deny** (dark red fill, red text) buttons; extra queued requests show "N more
  requests are waiting." Buttons use scoped state visuals so hover/press feedback stays
  intact. When a card arrives the GUI requests an immediate repaint and scrolls the card
  into view even if the user had scrolled down.
- **Paired devices card:** "Paired devices" heading with a count badge, a transient green
  "Paired <name>" line after an approval, empty state "No phones paired yet.", subtle red
  error line if `devices.json` cannot be read, and rows with a green dot, sanitized device
  name, and right-aligned monospace `Paired YYYY-MM-DD` (UTC). Read-only; no keys shown.
- **Error card:** red `Stopped` pill, "Not running", red-tinted card "Couldn't start Deck
  Host", subtitle "Deck Host is not running. Fix the problem below, then choose Retry.",
  selectable exact error text in a dark well, and **Retry** (teal) / **Quit** buttons.
- **Footer:** **Quit Deck Host** button under the cards. Closing the window minimises it and
  shows "Deck Host keeps running in the background. Quit from here to stop it." once per run;
  with background running turned off in Settings, the footer says closing stops the host.

Local visual verification (KDE Wayland, 125%/1.2 scale, temporary data dirs and loopback
ports only; screenshots kept out of the repo):

- Release build, `--dev` with config bind `127.0.0.1:47654`: rendered the Running state,
  Development mode chip, amber loopback banner, crisp QR, three steps, URI well, Copy link,
  refresh note, paired devices card (with a synthetic `devices.json` in the temp dir), and
  footer; host listened on 47654.
- Release build, live mode with `--bind 127.0.0.1:47655`: rendered `Live: real providers and
  PC sensors`; config/macros templates and identity created with owner-only permissions.
- Port-busy launch (debug build, TCP 47654 occupied): rendered the error card with
  "Couldn't listen on 127.0.0.1:47654: Address already in use (os error 98)" and Retry/Quit.
- Pairing request card: rendered with a temporary debug-only injected pending approval (and a
  synthetic `devices.json`) to verify layout, colors, access list, and trust cue; the
  injection was removed before commit and is not part of the shipped app. The real
  `GuiApprover` channel and decision behavior are covered by unit tests, and the real server
  invokes it through the unchanged pairing gate; a phone-driven click-through was not done
  here.

Not verified here: Windows runtime/window rendering of `dist/windows/Deck Host.exe` (only the
GNU cross-build and PE subsystem check ran), real mouse clicks on Approve/Deny/Copy link/Retry
or the window close button, OS clipboard integration beyond the egui clipboard command, a real
phone scanning the window QR and pairing through the card, and pairwise behavior on multi-monitor
or fractional-scaling setups other than the one KDE session used for the smoke run. The
portable Debian 11 build (Task 21) uses the same GUI code and was only smoke-launched on this
KDE Wayland desktop, not on the other distributions in its compatibility matrix; a
FUSE-mounted AppImage launch was not exercised (`APPIMAGE_EXTRACT_AND_RUN=1` was used).

### Not verified here (needs real hardware)

- **Desktop app on Windows and real-phone pairing through the window:** the Linux release
  binary was smoke-launched to a running window on KDE Wayland; the Windows PE was
  cross-built only. Real-phone QR scan from the window, clicking Approve/Deny/Copy link/Retry,
  closing via the window button, and Windows rendering/firewall/provider behavior remain
  hardware checks (`docs/smoke-test.md` section 17).
- **Broader Android visual/device QA:** the initial 1440x3168 Android 16 USB smoke baseline
  above passed, but large-font wrapping, landscape/rotation, 320-360dp small-screen layouts,
  edge-to-edge in all orientations, contrast over live camera frames, camera QR scanning, IME
  behavior, touch-feedback feel, reconnect, and reduced-motion behavior are still unverified on
  device.
- **Real terminal QA:** Windows Terminal/conhost rendering, actual 80-column wrapping, ANSI
  color behavior on a TTY, QR scan reliability at real font sizes, live approval prompt
  interaction, and the 240s refreshed-code panel are not smoke-tested end-to-end. Raw QR blocks
  and pairing URIs naturally exceed 80 columns.
- **Native Windows MSVC build/runtime** and real provider/LHM/SendInput/hardware behavior
  remain unverified; the Windows GNU target check is a type-check, not a runtime test. Live
  Linux `/dev/uinput` virtual-device input is covered by pure mapping/encoder unit tests
  only and needs on-device smoke verification.
- Manual hardware steps are listed in [smoke-test.md](smoke-test.md), including the Task 16
  visual checklist.
