# Open Deck Host Macros Implementation Plan

Spec: `docs/superpowers/specs/2026-12-20-open-deck-host-macros-design.md`. Branch `feat/product-polish`.

## Global Constraints

- Read `AGENTS.md` first. Frozen toolchains (Rust 1.100.1 edition 2024, JDK 17 at `/home/cane/.jdks/temurin-17`, Android SDK 36, Gradle 9.3.1, AGP 8.12.0, Kotlin 2.1.20, Compose BOM 2025.06.01). Never run `sdkmanager`, never edit Gradle version files or `gradle/wrapper`, never touch global caches.
- No new Rust crate and no new Gradle dependency anywhere in this plan. Do not hand-edit `Cargo.lock`. If you believe you need one, stop with status BLOCKED.
- Rust commands: first `export PATH="$HOME/.cargo/bin:$PATH"`. Task gate: `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test -p <the crates you changed>`. The full workspace gate runs in Tasks 4, 8 and 10 only. When shared code changed also run `cargo check -p deck-host --target x86_64-pc-windows-gnu && cargo check -p deck-desktop --target x86_64-pc-windows-gnu`.
- Android gate (tasks that touch `android/`): `export ANDROID_HOME="$HOME/Android/Sdk" JAVA_HOME=/home/cane/.jdks/temurin-17 && cd android && ./gradlew :app:testDebugUnitTest :app:assembleDebug --no-daemon`. Existing tests keep passing; never weaken or delete a test to make it pass.
- Wire protocol v1 is frozen except for the single additive change in Task 1b (a new stream and messages, no existing field or number changes). No other task edits `protocol/deck/v1/deck.proto`.
- Security invariants in `AGENTS.md` stay true. Phone-facing `Macro` metadata never carries keys, url, command, args, cwd or env. Macros never run through an implicit shell. Never log macro commands, URLs or output.
- Do not touch the user's running app or data: no use of port 47653, no reads or writes under `~/.local/share/deck`, `~/Applications`, `~/Downloads`. Tests use temp dirs. Never open a window on the user's desktop: unset `DISPLAY` and `WAYLAND_DISPLAY` for any run, and run GUI binaries only inside Docker (Xvfb or headless weston, see `packaging/verify/`). Never use pkexec, sudo, real uinput or real media players.
- Visual identity: ink `#0B0C0A`, surface `#151613`, raised `#1C1D19`, highest `#262721`, well `#0D0E0B`, cream `#F3F1E8`, soft `#D5D3C8`, muted `#A3A599`, faint `#8A8C80`, lime `#DAFA9C` (on-accent ink) only for "act here" and "live". The Android app and the desktop window have 10 palettes; use the theme tokens, never hard-coded colours. Radii 12, 16, 22, 28. Press feedback on pointer down (scale 0.97, about 90 ms, no bounce). Respect reduced motion.
- UI copy: plain, specific sentences. No exclamation marks, no em dashes, no words like seamless, supercharge, elevate. No comments that narrate the task. Docs and UI never mention store publishing.
- Name in text people read: the PC app and the Android app are both "Open Deck". Do not rename identifiers, URIs, file names, install paths, crate names or the package name.
- Keep each file focused (aim under 400 lines). Add new files for new logic.
- Layout and sizing decisions live in pure functions with unit tests. The phone cannot be driven by you; do not claim on-device verification in docs or reports.
- Commit message format: `<area>: <summary>`, ending with the line `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

### Task 1: Host core (usage start-up, editable macros, PC name)

Three independent changes in `crates/host`, each with failing tests first.

1. Usage start-up. `crates/host/src/usage/mod.rs::initial_provider` restores a cached provider entry and honours its `next_refresh_at_ms`. A cached entry in state Error, Unavailable or AuthRequired that has no windows must not be honoured: publish it as `Stale` with message `Waiting for first refresh` and `next_refresh_at_ms = now` so the provider is asked again at once. Entries with windows (Stale with data) and Ok entries keep today's behaviour. Add tests (a cached Error entry whose message came from an older build is retried at once; a cached Stale entry with windows keeps its penalty). Also confirm with a test that `agy` 1.4.0 style output (`Error: unexpected argument "usage".`, exit non-zero) maps to `UsageFetchError::Unavailable`.
2. Editable macros. Make the registry replaceable at run time.
   - `MacroRegistry`: add `to_toml(&self) -> String` (header comment, then one `[[macros]]` table per definition, only non-default fields written, round-trips through `from_toml`), and make the validation entry point public (`MacroRegistry::from_definitions(Vec<MacroDefinition>) -> Result<Self, MacroError>` checking every rule `from_toml` checks, including duplicate ids).
   - `MacroService`: keep the registry behind a lock (`RwLock` or `ArcSwap`-free equivalent using std only) and add `definitions() -> Vec<MacroDefinition>`, `replace_registry(MacroRegistry)` which publishes a new `MacroList` on the existing watch channel (keep current `runs`), and make `run` read the live registry. A macro that is removed while running keeps running to its end.
   - New `crates/host/src/macros/store.rs`: `MacroStore { path, service }` with `list()`, `upsert(MacroDefinition)` (insert at end or replace in place by id), `remove(id)`, `reorder(ids: &[String])`, `duplicate(id)` (new unique id from the label, label gets ` copy`), `reload_from_file()`. Every mutating call validates the full new set, writes `macros.toml` atomically (write temp file in the same directory, then rename), keeps the previous file as `macros.toml.bak` (one backup, overwritten), then calls `replace_registry`. On any error nothing changes on disk or in memory and a `MacroError::InvalidConfig` with a short message is returned. Add `MacroStore::new_id(label)` producing a valid unique id (lowercase letters, digits, hyphen).
   - `STARTER_TEMPLATE` in `starter.rs` becomes a comment-only header (no `[[macros]]` tables) explaining that macros are made in Open Deck on this PC and that hand edits take effect on the next start. Update every test, example and doc string that expects the six media macros (`crates/desktop/src/host.rs` test, `crates/host/tests`, `examples/macros.example.toml` keeps its examples but its header text must say Open Deck).
   - Tests: round trip, validation failure leaves disk and catalog unchanged, atomic write plus `.bak`, reorder, duplicate id uniqueness, watchers receive the new catalog after `upsert`, `run` of a freshly added macro works, no secrets in metadata.
3. PC name. In `crates/host/src/identity.rs` the default host name becomes `Open Deck` (also in `config.rs` comments, `discovery.rs` default and example config). `load_or_create` migrates a stored name that is exactly `Deck Host` or `Open Deck Host` to `Open Deck` and persists it. Add `Identity::set_host_name(data_dir, name)` (trimmed, 1 to 40 characters, no control characters) persisting to the identity file without touching the key or certificate. Tests for default, migration, rename, invalid names.

Files: `crates/host/src/usage/mod.rs`, `crates/host/src/macros/{registry,service,store,starter,mod}.rs`, `crates/host/src/identity.rs`, `crates/host/src/{config,discovery}.rs`, tests, `examples/`.

### Task 1b: Script macros and PC-owned page layout (host and wire)

The PC app is the one configuration place for every phone and tablet. Two additions in `crates/host` and the protocol, with failing tests first.

1. Script macros. New `MacroKind::Script` (`kind = "script"`). Fields: `interpreter` (one of `sh`, `bash`, `python`, `powershell`, `cmd`, `autohotkey`) and `script` (text, 1 to 16384 bytes, UTF-8, may be multi-line). Rules:
   - Never an implicit shell: the host writes the script to an owner-only temp file (`0600`/`0700` on Unix, user temp dir on Windows) named `<run id>.<ext>` (ext by interpreter: sh, sh, py, ps1, bat, ahk), runs an explicit argv, then deletes the file in all cases (success, failure, timeout, kill).
   - Argv per interpreter: `sh` -> `["sh", file]`; `bash` -> `["bash", file]`; `python` -> `["python3", file]` on Unix and `["python", file]` on Windows; `powershell` -> `["powershell","-NoProfile","-ExecutionPolicy","Bypass","-File",file]` on Windows and `["pwsh","-NoProfile","-File",file]` elsewhere; `cmd` -> `["cmd","/D","/C",file]` (Windows only); `autohotkey` -> first found of `AutoHotkey64.exe`, `AutoHotkey.exe`, `autohotkey` (Windows only). An interpreter that does not exist on this OS or PC returns a short error, `Interpreter not found on this PC`, in the run result; it never panics.
   - Same timeout, concurrency, process-tree kill and 8 KiB output tail as command macros. Script text, output and file paths are never logged and never sent in `Macro` metadata.
   - `MacroDefinition` gets the two fields with serde defaults; `to_toml` writes them (multi-line script as a TOML multi-line literal or escaped string that round-trips exactly); validation rejects an unknown interpreter, an empty script, and a script over the limit; `command`/`args` rules do not apply to this kind. Add `pub fn available_interpreters() -> Vec<(Interpreter, bool)>` for the editor (true when found on this PC).
   - Tests: argv per interpreter (pure function), temp file created owner-only and deleted after success, failure and timeout, round trip, validation, missing interpreter, metadata carries no script.
2. PC-owned page layout. Add to `deck.proto` (additive only): `STREAM_CONFIG = 5` in the stream enum, and
   `message PageConfig { string id = 1; bool enabled = 2; }`, `message HostConfig { uint64 revision = 1; repeated PageConfig pages = 2; }`, and an `Event` body `HostConfig host_config = N` using the next free field number, mirroring how `MacroList` is carried. Page ids: `usage`, `system`, `macros`, `media`, `keyboard`, `touchpad`; order in the list is the order shown. A paired device needs no extra scope to watch `STREAM_CONFIG` (it carries no secrets); keep every other scope check as is. Same watch semantics as the other streams (Ack then current value, duplicate Watch replaces, Unwatch stops).
   - New `crates/host/src/layout.rs`: `LayoutStore { path (data_dir/layout.toml), tx }` with `current() -> HostConfig`, `set_pages(Vec<PageConfig>)` (validates ids against the six known ids, no duplicates, unknown ids dropped, missing known ids appended enabled, at least one page enabled), writes atomically, bumps `revision`, publishes. Default when no file: all six enabled in the order usage, system, macros, media, keyboard, touchpad. A broken file is ignored with the default and a warning without contents.
   - Router: `Stream::Config` forwards `HostConfig` like `forward_macros`. Desktop host wiring (`crates/desktop/src/host.rs`, `crates/host/src/main.rs`) creates the store and passes it to the router; update every constructor call and test helper.
   - Update `docs/protocol.md` (new stream, messages, page ids, no scope) and `protocol/` docs comments. Update `crates/protocol` tests if any enumerate streams. Rebuild must keep the Android build generating from the same proto (the Android task consumes it later; run no Android gate here, but run `cargo test -p deck-protocol`).
   - Tests: default layout, set_pages normalisation, revision bump, persistence round trip, loopback TLS integration test that a watching device receives the initial config and then the update, no-scope access.

3. Host icon rule. `validate_definition` rejects an `icon` longer than 4 characters (count `chars()`), message `icon must be at most 4 characters`; update any fixture that breaks. The desktop model already enforces the same limit.

Files: `protocol/deck/v1/deck.proto`, `crates/protocol`, `crates/host/src/{macros/*,layout.rs,router.rs,lib.rs,main.rs}`, `crates/desktop/src/host.rs`, tests, `docs/protocol.md`.

### Task 2: Desktop macro editor model (logic only)

New module `crates/desktop/src/macros/` with `mod.rs`, `model.rs`, `hotkey.rs`, `presets.rs`. No egui drawing in this task except what `hotkey.rs` needs for key mapping.

- `model.rs`: `MacroForm` (all fields as editable strings and bools: label, group, description, icon, colour, confirm, kind, hotkey chord as `Vec<String>`, url, program, arguments as one string per line, timeout) with `from_definition`, `to_definition(existing_ids)` and `validate() -> Vec<FieldError {field, message}>` using the host validator (call `MacroRegistry::from_definitions` on a one-item set plus the existing definitions, and map errors to fields). Messages are plain sentences ("Give the button a name", "Web links must start with http:// or https://").
- Colour swatches: a fixed list of 8 swatch hex values (include `#DAFA9C`, `#5EEAD4`, `#60A5FA`, `#FBBF24`, `#F87171`, `#C4B5FD`, `#F9A8D4`, `#A3A599`) and `parse_hex`.
- `hotkey.rs`: map `egui::Key` and `egui::Modifiers` to the host's accepted key and modifier names (use the host's accepted-name list; add a unit test that every name this module can produce is accepted by the host validator) and a `capture(events) -> Option<Vec<String>>` that returns the chord when a non-modifier key is pressed. Names for media keys (play_pause, next_track, prev_track, volume_up, volume_down, mute) are offered as a separate list because keyboards rarely have them.
- `presets.rs`: `Preset { id, title, group, icon, colour, kind data }` list: Play / Pause, Next track, Previous track, Volume up, Volume down, Mute, Open a website (blank url), Lock screen is NOT included (not portable). `Preset::to_form(existing_ids)`.
- `icons`: constant list of about 40 preset symbols (emoji and short symbols) in rows, each 1 to 4 characters; unit test that every entry is within the host icon length rule.
- Unit tests for every function. No panics on empty input.

Files: `crates/desktop/src/macros/*.rs`, `crates/desktop/src/main.rs` (module declaration only).

### Task 2b: Editor model for scripts and pages

Extend `crates/desktop/src/macros/` (Task 2) and add `crates/desktop/src/pages_model.rs`:
- `MacroForm` gains `script` kind: interpreter (with availability from `available_interpreters`), script text, and the same validation messages style. Presets get script examples that fit the OS (Linux: open a folder with `xdg-open`, Windows: PowerShell `Start-Process`, an AutoHotkey snippet that sends a key chord), shown only for interpreters found on this PC.
- `PagesModel`: working copy of the page layout (six entries with titles and one-line descriptions), `toggle`, `move_up`, `move_down`, `is_dirty`, `to_pages()`, a rule that at least one page stays on, built from and applied through the host `LayoutStore`.
- Unit tests for each.

Files: `crates/desktop/src/macros/*`, `crates/desktop/src/pages_model.rs`, tests.

### Task 3: Desktop macro editor view and navigation

Wire the editor into the window. Read `docs/ui-review.md` and `crates/desktop/src/{app,layout,widgets,theme}.rs` first.

- The running host exposes the `MacroStore` to the GUI (`crates/desktop/src/host.rs` builds it from the same `MacroService` it gives the router; the GUI calls it from the UI thread; the calls are quick file operations).
- Navigation: a segmented control in the header with four sections: Connect (today's content), Macros, Pages, Settings (today's settings and devices cards move here only if the existing layout cannot stay as is; prefer leaving Connect exactly as it is and moving nothing except what is needed). Keyboard shortcuts Ctrl+1/2/3/4. The Pages section lists the six pages as compact rows (icon, name, one-line description, switch, move up and down) with a sentence at the top: every phone and tablet paired with this PC shows these pages in this order. Save applies it live (via `LayoutStore`) and shows how many phones are watching if known. The selected section is remembered in `desktop.json` additively.
- Macros section, wide window (>= 860): left list (grouped by group name, compact rows: swatch, symbol, label, kind chip), right editor form. Narrow: list first, tapping a row opens the form full width with a Back button. List header: "Add macro" primary button with a menu (Blank macro, then each preset), "Reload from file". Row actions: move up, move down (also drag if cheap, otherwise buttons only), duplicate, delete (inline two-step confirm, no modal). Empty state: one clear sentence, the Add macro button, and the preset list as one-click rows.
- Form: Name, Group (dropdown of existing groups plus "New group..." text), Description, Icon (current symbol plus a popover grid from the icon list and a free text box limited to 4 characters), Colour (swatches plus hex box), Ask before running (toggle), Action kind selector (Key combination, Open web link, Run a program, Script). Key combination: a "Record" button that captures the next chord, shows it as chips, a media keys dropdown, and a Clear button. Web link: one field. Run a program: Program, Arguments (one per line), Working folder (optional), Time limit in seconds. Script: interpreter dropdown (not found on this PC are disabled with the reason), a monospace multi-line editor with at least 12 visible lines and a character counter against 16384, and a note that the script runs on this PC only and is never sent to phones. A live preview tile of how the button looks on the phone (symbol, name, colour). Save and Revert buttons; Save is disabled while errors exist; errors show under the field. Saving shows a small "Saved. Phones updated." status line for 3 seconds. A "Test on this PC" button runs the macro through the service (disabled while unsaved or running).
- Everything uses the existing theme tokens and widget helpers; 10 palettes must stay readable (extend the palette contrast tests if the editor introduces new token pairs).
- Layout decisions (breakpoints, column widths) are pure functions in `layout.rs` or a new `macros/layout.rs` with unit tests.
- Verify in Docker with Xvfb using the existing harness: a screenshot of the Macros section in wide and narrow sizes, empty state and a filled state with at least 6 macros (use a temp data dir). View the screenshots yourself and fix what looks wrong. Save final screenshots under `.superpowers/sdd/2026-12-20-open-deck-host-macros/shots/`.

Files: `crates/desktop/src/macros/view*.rs`, `crates/desktop/src/{app,host,layout,widgets,settings}.rs`, tests.

### Task 4a: Desktop design pass (crates/desktop only)

Apple-style rectification of the desktop window. Principles: clear hierarchy, one primary action per card, an 8-point spacing grid, hover and press feedback, keyboard focus rings, short plain labels, calm status language, no dead space at 880x560, 1280x800 and 1920x1080.

- Audit every screen (Starting, Running wide and narrow, Error, Checks, Devices with zero, one and many devices, pending approval, Macros, Pages, Settings) in Docker Xvfb screenshots at those three sizes. Record findings and fixes in `docs/ui-review.md` under a new heading "Desktop pass, 2026-12-20". (You are the only task editing that file now.)
- Known findings to fix: (a) Macros, Pages and Settings keep the large Connect header and status block, wasting a third of the window; give them the full window with a compact header (mark, PC name, status pill, switcher on one row) and keep the big status block for Connect only; Save buttons must be visible without scrolling at 1280x800. (b) Shortcuts must follow switcher order: Ctrl+1 Connect, Ctrl+2 Macros, Ctrl+3 Pages, Ctrl+4 Settings. (c) Page rows in Pages use ASCII characters as symbols; draw six simple vector icons with the egui painter (usage gauge, system chip, macros grid, media play, keyboard, touchpad) in the theme text colour. (d) Emoji symbols draw as empty boxes on the PC; load a monochrome emoji fallback font (egui's bundled emoji font if the window's font setup dropped it, otherwise a font with an OFL licence already in `packaging/fonts/`; no new downloads, no new crates) so any symbol the owner types shows. (e) Presets in the Macros Add menu add the macro straight away and open it for editing; keep that. (f) Revert disabled when clean is fine.
- Required polish: consistent card padding and title style; the accent only for the one main action of a view; destructive actions quiet until hovered and need a second step; status pills use an icon plus text, not colour alone; keyboard focus ring on every control; text meets 4.5:1 in all 10 palettes (extend the existing palette tests for new token pairs).
- Settings: add "PC name" (text field, Save) using `deck_host::identity::Identity::set_host_name`; helper text "Phones see this name. It applies the next time the app starts." Do not restart the host.
- Text rename inside `crates/desktop` (what people read only): window title `Open Deck`, `Open Deck Host` becomes `Open Deck`, `Deck Host` becomes `Open Deck` (stopped and starting labels, `BACKGROUND_NOTE` "Open Deck keeps running in the background. Quit from here to stop it.", `STOPS_ON_CLOSE_NOTE`, the quit button "Quit Open Deck", notifications, autostart entry display name). Identifiers, paths, file names, crate and binary names stay. Update tests that assert old strings.
- Run `cargo fmt --all -- --check`, clippy workspace, `cargo test --workspace`, and the two Windows target checks once at the end.

Files: `crates/desktop/src/*.rs`, `crates/desktop/src/macros/*`, `docs/ui-review.md`.

### Task 4b: Open Deck naming outside the desktop crate (packaging, CLI, scripts)

Text people read only; do not touch `crates/desktop/` (Task 4a owns it) and do not edit `docs/`, `README.md` (Task 9 rewrites them).
- `packaging/windows/deck-host.rc` (`ProductName`, `FileDescription` become `Open Deck`; `OriginalFilename` stays `DeckHost.exe`), `installer.nsi` (display name, Start Menu folder, uninstall entry, messages: `Open Deck`; install dir and registry keys unchanged so existing installs upgrade in place), `deck-host.manifest` description.
- `packaging/linux/` desktop entry `Name=Open Deck`, `Comment`, AppRun and installer script messages, `build-deb.sh` package description (package name `deck-host` unchanged).
- `crates/host/src/cli.rs` help and messages, `crates/host/src/{discovery,identity,config}.rs` leftovers, `examples/*.toml` comments, `scripts/*.sh` echo messages, `packaging/verify/*` messages and window title expectations (the desktop window title becomes `Open Deck`; update any script that looks for `Open Deck Host` or `Deck Host` text).
- Review every hit of `grep -rniE "deck host|open deck host"` outside `crates/desktop/`, `docs/` and `README.md`; leave identifiers, paths, file names, URIs, `deck-host` binary names, the mDNS service type and TXT keys alone. Update tests that assert old strings. Run fmt, clippy, `cargo test -p deck-host`, and the two Windows target checks.

Files: `packaging/`, `crates/host/src/`, `examples/`, `scripts/`.

### Task 5: Android Macros page for host-owned macros

Read `ui/pages/macros/*`. The phone shows whatever the connected PC publishes.

- Empty state (zero macros): title "No macros on this PC yet", body "Make buttons in Open Deck on your PC. They show up here right away.", no button. A different state while the catalog is still loading.
- Icons: render `Macro.icon` as text (emoji or symbol, up to 4 characters) centred in the key, sized from the key size; fall back to the first letter of the label when empty. Remove any special handling that assumed ASCII glyphs like `>||`.
- Group sections keep host order within a group; groups appear in order of first appearance; a macro with an empty group goes under no heading at the top. Collapsible group headers are not needed.
- Key sizes adapt: pure function `MacroGridSpec.columns(widthDp, heightDp)` for phone portrait (3 columns), phone landscape (5 or 6), tablet (>= 600dp wide: 4 to 6 columns) with target size at least 64dp; unit tests for widths 320, 360, 411, 600, 840, 1024 in both orientations.
- Live update: when the catalog changes while the page is open, keys animate in and out with a short fade (respect reduced motion) and a running macro keeps its run strip.
- Remove the media-specific wording anywhere on this page. Keep run feedback, confirm sheet and haptics.
- Tests: format helpers, grid spec, empty state selection, icon fallback.

Files: `android/app/src/main/java/com/rijhan/deck/ui/pages/macros/*`, tests under `android/app/src/test/`.

### Task 5b: Android follows the PC's page layout

The connected PC decides which pages exist and their order (`STREAM_CONFIG`, `HostConfig`, see Task 1b and `docs/protocol.md`). Phone-only choices stay on the phone: colour theme, pointer speed, natural scroll, haptics, keep awake.

- Watch `STREAM_CONFIG` as soon as the connection is authenticated (it is not tied to a page); handle Ack then updates; clear on disconnect.
- Page list = PC layout (order and enabled flags), mapped to the app's six pages; unknown ids ignored; if the PC sends none or an older PC does not know the stream (error or no event within 3 seconds), fall back to the default order with all pages on.
- Cache the last PC layout per paired PC (DataStore, additive key) so the tabs are right at launch and while offline; the live value replaces it.
- If the selected page is switched off by the PC, move to the first enabled page without a flash; the tab bar animates the change (respect reduced motion).
- Settings sheet: the Pages section (drag rows, toggles) is replaced by a read-only list of the PC's pages with one sentence, "Pages are set in Open Deck on your PC.", and no reorder or toggle controls. Delete the now-unused reorder code and tests only if nothing else uses them; otherwise leave them.
- Pure function `PageLayout.resolve(hostConfig, cached, defaults)` with unit tests (order, disabled, unknown id, empty, duplicate id, all disabled falls back to defaults).
- Update `docs/smoke-test.md` with a step: turn Media off on the PC, see the tab disappear on the phone within a second.

Files: `core/` (stream handling, cache), `ui/shell/*`, `ui/settings/*`, `ui/DeckHome.kt`, tests.

### Task 6: Android Media page on one screen, player dropdown

Read `ui/pages/media/*` and `docs/ui-review.md`. The page must never scroll at phone sizes.

- Layout is computed by a pure function `MediaLayout.plan(widthDp, heightDp, isLandscape, hasSecondaryControls, hasMultiplePlayers)` returning sizes: artwork edge, gaps, transport button sizes, whether the volume row is inline. Portrait: player dropdown row at the top (compact, a pill with player name and chevron, hidden when only one player and replaced by plain text), artwork square sized from the remaining height (never more than 44 percent of the height and never more than the width minus 48dp, minimum 120dp), title and artist (one line each, marquee off, ellipsis), scrubber with elapsed and remaining times, transport row (previous, big play or pause, next, with shuffle and repeat toggles at the edges when the player supports them), volume row (mute icon button, slider, percentage). Landscape: artwork left, everything else right, vertically centred. Tablet widths scale up but keep the same structure. Must fit without a scroll at these sizes (portrait x landscape): 320x568, 360x640, 411x891, 1440x3168 at 640dpi (the user's phone, about 360x792dp), 600x960, and landscape swaps. Unit test the plan for all of them: total height used is at most the available height.
- Players: replace the chip row with a dropdown (Compose `ExposedDropdownMenuBox` or a custom popup anchored to the pill) listing each player with its name and a small playing indicator; selecting switches the shown session; remember the choice for the session as today.
- Make the controls friendlier: larger touch targets (at least 48dp, play at least 72dp), clear press feedback, play and pause morph, scrubber thumb grows while dragging with a time bubble, seek commit on release, 10 second back and forward only if the player supports seeking and the page has room (landscape and tablet), disabled controls dimmed with an accessible reason, labels and state descriptions for TalkBack, haptic tick on commit.
- Artwork: rounded 22dp, placeholder music glyph on the surface colour when none, soft shadow, crossfade on track change (respect reduced motion). The dominant look must work in all 10 palettes.
- Keep every existing behaviour (volume writes, mute, seek, error toasts, unavailable and empty states) and keep tests passing; add tests for the plan function and the dropdown model (players list to menu entries).

Files: `ui/pages/media/*`, `components/` only if a shared piece is needed, tests.

### Task 7: Android theme dropdown and Settings polish

Read `ui/settings/*`.

- Appearance: replace the list of theme cards with one row "Colour theme" showing the current theme name and a small swatch strip; tapping opens a dropdown (popup anchored to the row, or a bottom sheet if the popup would clip) listing the 10 themes, each with its name and a four-colour swatch (background, surface, text, accent) and a check on the selected one. Selecting applies the theme live as today (no confirm). Pure function for the entries and selection, unit tested; accessible names include the theme name.
- Settings sheet polish: group headings, consistent row height (min 56dp), toggle rows are fully tappable, section order: Appearance, Controls, Pages (read-only, from Task 5b), About. Add an About section: Open Deck version, the paired PC name (read-only), "Forget this PC" if the app already has the action (do not add new behaviour if it does not).

Files: `ui/settings/*`, `ui/theme/` only to expose swatch colours, tests.

### Task 7b: Pull down to refresh on every page, remove "Refresh all"

The header refresh icon that refreshes all providers (`UsageHeaderAction.kt`, `onRefreshAll`) goes away. Pages refresh by pulling down from the top instead.

- Use Material 3 `PullToRefreshBox` (already in the frozen Compose BOM; no new dependency). One shared wrapper in `ui/components/` gives every page the same indicator, tuned to the brand: indicator on the surface colour with the accent arc, a spring settle (no bounce unless the pull was released with speed), a light haptic tick when the pull crosses the threshold and a second soft tick when the refresh finishes. Reduced motion: no stretch, the indicator just fades in.
- Pages: Usage (refreshes every provider that is not in the Not available state, one request each, through the existing `DeckController.refreshUsageProviders`; respects the 60 second manual cooldown by finishing the gesture at once and showing the existing cooldown message instead of spinning), System, Macros and Media (re-watch the page's stream so the PC sends the current state again). Settings sheet, Keyboard and Touchpad do not get it, because pulling there conflicts with the page's own gestures.
- The spinner ends when fresh data arrives or after 4 seconds at most, whichever is first; offline shows the existing offline state and ends at once. Pure function `RefreshPolicy.decide(page, lastRefreshAt, now, cooldownUntil)` returns Start, Skip(reason) and the timeout, unit tested.
- Keep the per-provider refresh icon on each Usage card. Remove `refreshAllTargets` usage from the header, the "Refresh all providers" strings and the unused refresh-all lock, with their tests rewritten rather than deleted when the behaviour still exists under pull to refresh.
- The page content must stay scrollable and the gesture must not fire while scrolling down the content or while dragging inside a slider (Media volume and scrubber).
- Update `docs/smoke-test.md` with a pull to refresh step per page.

Files: `ui/components/`, `ui/pages/{usage,system,macros,media}/*`, `ui/DeckHome.kt`, `ui/shell/*` (header), `core/control/*`, tests.

### Task 7c: Remove the phone's top bar, give the pages the space

The bottom bar already names the page, so the header row (page title, Settings gear, refresh) goes. Pages start at the top of the screen, below the status bar inset only.

- Delete the header row in portrait and landscape. Keep a visually hidden heading per page for TalkBack (`semantics { heading() }` with the page name).
- Settings moves into the navigation itself: portrait bottom bar gets Settings as the last item (gear icon, label for accessibility, opens the existing Settings sheet and does not become a page, selected state only while the sheet is open); landscape rail has the gear at the bottom of the rail, separated from the page items. The bar shows at most the enabled PC pages plus Settings; at 320dp with six pages plus Settings the icons must still be 48dp targets (compute in a pure function and unit test widths 320, 360, 411, 600).
- Connection state used to live in the header. Replace it with: a small dot on the Settings icon (green connected, amber reconnecting, red offline, never colour alone: the Settings sheet About section also states it in words and names the PC), and a slim banner that slides in at the top of the content only while offline or reconnecting (does not shift page content: overlay with a scrim-free translucent surface, auto-hides when connected, tap opens Settings).
- Any per-page header action that still exists (check Usage, Macros, System, Media, Keyboard, Touchpad) moves into the page body where it is needed or is removed if redundant; Usage keeps per-provider refresh icons.
- Pages that padded for the header (Usage, System, Macros, Media layout plans, Keyboard, Touchpad) get their top padding re-based on the status bar inset plus 8dp; the Media layout plan and Macros grid use the extra height; update their unit tests for the new available height.
- Edge to edge: content draws under a transparent status bar with correct inset padding, light/dark status bar icons follow the theme (all 10 palettes are dark, keep icons light).
- Tests: tab bar item sizing function, connection indicator state mapping, any changed layout plan tests. Update `docs/smoke-test.md` where it mentions the header.

Files: `ui/shell/*`, `ui/DeckHome.kt`, `ui/settings/SettingsSheet.kt` (open trigger only), pages' top padding, tests.

### Task 11a: PC name defaults to the computer's real name (host)

In `crates/host/src/identity.rs` (it already has a testable `default_host_name_from(env)` seam):
- Default host name = the machine's name: Windows `COMPUTERNAME`; Unix first non-empty of `/proc/sys/kernel/hostname`, `/etc/hostname`, env `HOSTNAME`, `HOST`; trimmed, control characters removed, cut to 40 characters; an empty result or `localhost` falls back to `Open Deck`. No new crate (read env and files only; the file reads go behind the existing seam so tests never read the real machine).
- `load_or_create` migrates a stored name that is exactly `Deck Host`, `Open Deck Host` or `Open Deck` to the computer's name (or stays `Open Deck` when no name is found) and persists it. Any other stored name (the owner renamed it) is kept. `set_host_name` still lets the owner change it in the PC window.
- The name is what phones show and what the LAN advertisement and pairing QR carry; check `discovery.rs` still produces a valid service instance name for names with spaces or dots, cut to the 63 byte DNS label limit; add a test.
- Update `examples/config.example.toml` and the comment in `crates/host/src/config.rs` (default is now the computer's name).
- Tests: seam with each env source and fallback, sanitising, migration of the three legacy names and a custom name kept, persistence, discovery label length.

Files: `crates/host/src/{identity,discovery,config}.rs`, `examples/config.example.toml`, tests.

### Task 11b: Phone refreshes the PC name on every connect (Android)

The phone shows `pairedHost.hostName`, stored when pairing. After the PC is renamed the phone keeps the old name. On each successful handshake (the hello the host sends, `hello.hostName` in `core/net/DeckConnection.kt`), if the host name is not blank and differs from the stored one, update the stored paired host (same id and fingerprint, only the name) and let the UI state follow. Pure function `PairedHostNames.refreshed(stored, announced)` unit tested (blank announced keeps stored, whitespace trimmed, same name no write). Never change the fingerprint or id here. Add a controller test that the stored name updates and the About row shows the new name.

Files: `core/net/DeckConnection.kt`, `core/` store for the paired host, tests.

### Task 8: Android design pass (whole app)

Apple-style rectification of the Android app. Work from this checklist and record every finding and fix in `.superpowers/sdd/2026-12-20-open-deck-host-macros/task-8-findings.md` (Task 9 merges it into `docs/ui-review.md` under "Mobile pass, 2026-12-20"; do not edit `docs/ui-review.md` yourself).

Findings from looking at the real phone (OnePlus, 1440x3168, 640dpi) with the Task 7c build, to fix first:
- A. The selected tab label for Keyboard is cut to "KEYBOA…". Every selected label must show in full at 320, 360 and 411dp (shorten the tracking and size for the label, or use the short label "Keys"; pick one, unit test the label fits using the text measurer-free width estimate already used by TabBarSizing).
- B. At 320dp with six pages the Settings item scrolls out of view. Pin Settings at the end of the bar: only the page items scroll, Settings never does; update TabBarSizing and its tests.
- C. Usage cards repeat the provider name: "Claude" title then a "CLAUDE" group label, "OpenCode Go" then "OPENCODE GO". Hide the group label when it equals the provider name ignoring case.
- D. System: the CPU card has a large empty gap between the big percentage and the sparkline and the sparkline sits on the card bottom; tighten the card so the sparkline follows the value with a fixed gap and a sensible height.
- E. Media: lots of spare space between the artist line and the scrubber while the volume row sits close to the tab bar; redistribute the spare height (the plan gives all spare space to the gaps; keep artwork large, add a little space under the volume row first).
- F. Settings Pages rows are 48dp, raise to 56dp.
- G. Remove dead code left by earlier tasks: `tabsFitEqualWeight`, `TAB_EQUAL_MIN_DP`, `ConnectionPill` and their tests if nothing calls them.
- H. Macros keys with old ASCII glyphs (">||", ">>") are the owner's old data and not a bug; make sure an icon of up to 4 ASCII characters still renders centred and legible.

1. Touch targets at least 48dp everywhere; spacing on a 4dp grid; one primary action per screen; screen titles short.
2. Press feedback on pointer down for every tappable surface using one shared modifier; no ripple-only buttons left.
3. Motion: one spring set (critically damped by default, bounce only after a flick), sheets interruptible, shared enter and exit direction, reduced-motion path that cross-fades.
4. Text: all sizes in `sp` through the type scale; large font scale (1.3 and 1.5) must not clip in tabs, header, rows, Settings and Media; tracking tighter on large text.
5. Empty, loading, error and offline states for each page (Usage, System, Macros, Media, Keyboard, Touchpad) use the same component and the same tone; every error says what to do next.
6. Connection and pairing screens: clear steps, QR scan state, failure messages, reconnect banner that does not shift content.
7. Header and tabs: icon tabs have labels for accessibility (content descriptions) and show a selected state that is not colour alone; header title and Settings gear stay aligned in landscape and on tablets.
8. Landscape and tablet: every page has a documented layout at 320x568, 360x640, 411x891, 600x960, 840x1280 and swapped; add or extend pure layout specs with unit tests where a page lacks one.
9. Contrast: extend the existing WCAG tests to cover any new token pairs.
10. Remove dead strings and unused resources found along the way.

Fix everything that is cheap and safe. Anything larger goes in `docs/ui-review.md` as a follow-up list with a one-line reason. Do not change behaviour, scopes or the wire format.

Files: `android/app/src/main/java/com/rijhan/deck/ui/**`, `docs/ui-review.md`, tests.

### Task 12: Media volume thumbwheel

Replace the Media page volume slider with a horizontal textured thumbwheel (like the wheel on headphone cables). The mute button stays at its left; the percentage stays readable. The seek scrubber stays a slider.

- Behaviour: relative drag. A horizontal drag anywhere on the wheel changes volume by `dragDp * 0.18` percentage points (about 330dp of drag for the full range), no need to land on a thumb. Release with speed continues with momentum using Apple's projection form (decelerationRate 0.998, `project(v) = (v/1000) * d / (1 - d)` in dp, converted to percentage points with the same ratio), stopping at 0 or 100 (clamped; the ridges stop, with a short rubber-band of at most 12dp of ridge travel that springs back, critically damped). Touching the wheel while it coasts stops it at once and takes over (interruptible). Tap does nothing (no jump). Reduced motion: no momentum, no rubber band.
- Look: a rounded pill (28dp radius) 56dp tall, filled with the surface-raised token, vertical ridges every 8dp drawn with Canvas; ridge colour is the cream token at low alpha; ridge alpha and thickness fall off toward both ends and a soft horizontal gradient overlay at the ends gives a cylinder feel; a fixed accent marker (2dp line, rounded) at the centre; the ridge scroll offset is derived from the volume value (`offsetDp = value / 0.18`) so the ridges move exactly with the finger and external volume changes move them too. Percentage text on the right (same style as today). Muted: wheel dimmed to 40 percent alpha and ridges frozen, dragging while muted unmutes through the same call the slider used. All colours from theme tokens; check all 10 palettes with the contrast tests for any text/marker pair.
- Feel: a light haptic tick each 2 percentage points crossed (rate limited to at most one per 40 ms), a firmer tick on reaching 0 or 100; press feedback on touch down (the pill scales to 1.02 with the spring from `DeckMotion` if it exists in the repo, otherwise a short tween; no bounce).
- Writes: reuse the existing volume write path of the slider. Send at most about 15 updates per second while dragging and always the final value on release or when the momentum stops; ignore host volume updates for the wheel position while the finger is down or coasting, then follow them again.
- Accessibility: `progressBarRangeInfo` 0 to 100, `setProgress`, custom actions Increase and Decrease by 5, content description "Volume, 49 percent", state description includes muted.
- Layout: the volume row is now 56dp tall (was 48dp): update `MediaLayout` constants and plans, keep the no-scroll guarantee at every size already tested (320x568, 360x640, 411x891, 360x792, 600x960 and landscape swaps), and update the tests with the new heights without weakening any assertion; in landscape with the inline volume the wheel needs at least 120dp of width, the plan falls back to a separate row when it does not fit.
- Pure logic in `ui/pages/media/WheelMath.kt` with unit tests: drag to delta mapping, clamping, momentum projection and stop position, ridge offset from value, haptic step crossing detection (including fast jumps crossing several steps and direction change), update rate limiter, rubber band resistance function.
- Composable in a new file `ui/pages/media/VolumeWheel.kt`; do not grow `MediaSliders.kt`; keep the scrubber code there.
- A drag on the wheel must not trigger pull to refresh or tab swipes (consume horizontal drags and block the vertical overscroll while the finger is on the wheel).

Files: `ui/pages/media/{WheelMath,VolumeWheel,MediaLayout,MediaTrack,MediaSliders}.kt` and their tests. Do not edit `MediaMotion.kt` (another task changes it).

### Task 8b: Android design pass, the larger items

Follow-ups from Task 8 (`.superpowers/sdd/2026-12-20-open-deck-host-macros/task-8-findings.md`, the numbered checklist items marked Follow-up). Do them in this order and stop an item cleanly if it grows past a few files, noting it in the findings file.

1. One motion set: add `ui/theme/DeckMotion.kt` (critically damped spring by default with response about 0.35s, a lightly bouncy spring only for flick or throw cases, a short tween for fades, and a `reducedMotion` aware helper) and adopt it in the macro key fade, media motion and tab bar; no behaviour change besides timing consistency. Unit test the spec values and the reduced-motion choice.
2. One state component: every page's empty, loading, error and offline state uses `EmptyState` from `ui/components/DeckComponents.kt` with the same structure (short title, one sentence on what to do next, optional action). Write the copy in plain sentences, no exclamation marks, never blame the user; keep a single `StateCopy.kt` with all strings so tone is reviewable in one file; test that every string is non-empty, has no exclamation mark or em dash.
3. Pairing and connection screens (`ui/pairing/`, connection failure messages): clear step wording ("Open Open Deck on your PC, then scan the code"), a scanning state, a failure message per failure kind that says what to do next. Strings go to `StateCopy.kt`; no flow change.
4. Settings tab item: icon only (no text label) in the bottom bar and the rail, keeping its accessibility description and state; update `TabLabelFit`/`TabBarSizing` and tests.
5. Pure layout specs with tests at 320x568, 360x640, 411x891, 600x960, 840x1280 and swapped for Usage and System (column counts, which cards pair up in landscape), used by the pages instead of ad hoc `columnsFor` thresholds, without changing what the user sees at the phone sizes already checked (portrait one column; landscape CPU beside GPU).
6. Spacing: replace off-grid values (10dp, odd half steps) in Usage, System, Macros and Settings with the nearest 4dp token; no structural layout change.
7. Remove unused drawables and strings found by searching the resources; only delete what has zero references.

Files: `ui/theme/`, `ui/components/`, `ui/pages/*`, `ui/pairing/`, `ui/shell/`, `docs` not touched (findings go to `task-8-findings.md`), tests.

### Task 9: Docs and README for the new concept

Docs only (no code). Files: `README.md`, `docs/{setup,development,security,protocol,smoke-test,ui-review,brand,compatibility}.md`, `AGENTS.md`, `examples/macros.example.toml` header comment.

- Concept: Open Deck on the PC is the one configuration place (macros including scripts, and the page layout); phones and tablets pull from the PC they are connected to, live; the phone keeps only its own look and input settings (theme, pointer speed, natural scroll, haptics, keep awake). Macros are made in the Macros section of the PC window (kinds: key combination, web link, program, script), saved to `macros.toml` with a `.bak` of the previous file, hand editing still works and takes effect at next start or with "Reload from file", saving drops hand-written comments. Scripts: interpreters sh, bash, python, PowerShell, cmd, AutoHotkey; script text stays on the PC, runs from an owner-only temp file through an explicit interpreter argv, never sent to phones, never logged.
- PC name: defaults to the computer's own name, can be changed in the PC window Settings, is visible on the local network (pairing QR and discovery); the phone refreshes it on every connect.
- `docs/protocol.md`: confirm the `STREAM_CONFIG`, `HostConfig`, `PageConfig` text from the host task is accurate and mentions that older PCs without the stream make the phone use all pages in the default order after 3 seconds; macro `icon` is a short symbol up to 4 characters.
- `docs/security.md`: script macros threat model (who can run what: only paired devices with the macros-run scope, scripts authored on the PC only, temp file handling, no output logging), the page-layout stream needing no scope and why.
- `docs/smoke-test.md`: replace stale section 12 bullets (page reorder, visibility switches, Reset layout) and every "Refresh all" or media-starter-macro mention with current steps: make a macro on the PC and see it on the phone within a second, edit it, reorder, delete, empty state, script macro, Pages section turns a tab off on the phone, Media page fits one screen at portrait and landscape, theme dropdown, pull to refresh per page, no top bar and Settings in the nav, PC name shown in About. Mark every item as pending hardware verification.
- `docs/ui-review.md`: add "Mobile pass, 2026-12-20" built from `.superpowers/sdd/2026-12-20-open-deck-host-macros/task-8-findings.md` (all findings, fixes, follow-ups, plus the phone observations: Task 7c build seen on the OnePlus in portrait and landscape for Usage, Macros, Media, System and Keyboard, nothing else); fix the stale Media and "Refresh all" text at the lines the Task 7b report names (docs/ui-review.md:144 and 240, docs/setup.md:673).
- `AGENTS.md`: layout section lists `crates/host/src/{layout.rs,macros/store.rs,macros/script.rs,macros/writer.rs}`, `crates/desktop/src/macros/` and `pages_model.rs`; the product name is Open Deck; add to the approved dependency exceptions: `egui` 0.38.1 as a direct dependency of `deck-desktop` with the `monochrome_emoji_fonts` feature (same version already resolved, one `Cargo.lock` line); merge the two overlapping dependency-exception bullets into one; the protocol line says wire v1 is frozen except additive `STREAM_MEDIA` and `STREAM_CONFIG`.
- `README.md`: new feature list and screenshots placeholder text only (do not add images), honest verification status unchanged except for what is now true; no claim of device or Windows verification.
- Replace remaining user-facing "Deck Host" and "Open Deck Host" wording in these docs with "Open Deck" (keep file names, paths, `deck-host` binary and package names).
- No mention of store publishing. No em dashes. No exclamation marks.

### Task 10a: Final desktop build and verification (Rust side, runs while Android work continues)

Run in this order, report real output, and change code only to fix what these runs find (each fix gets its own commit and a re-run of the failed step):
1. `export PATH="$HOME/.cargo/bin:$PATH"; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`, then `cargo check -p deck-host --target x86_64-pc-windows-gnu && cargo check -p deck-desktop --target x86_64-pc-windows-gnu`.
2. `./scripts/build-desktop.sh --no-smoke`, then `./scripts/verify-linux-matrix.sh` and `./scripts/verify-windows-wine.sh`, `packaging/verify/run-mpris-check.sh`.
3. Docker Xvfb screenshots of the built AppImage (Connect, Macros wide and narrow, Pages, Settings) saved under `.superpowers/sdd/2026-12-20-open-deck-host-macros/shots/final-*.png`; view each and report problems.
4. Check the artifacts: AppImage extraction shows the Open Deck icons and `Name=Open Deck`, `desktop-file-validate` passes, the `.deb` contents, sha256 and sizes of every artifact in `dist/`.
5. Update the verification tables in `docs/compatibility.md` and `README.md` with the new hashes, sizes and results (dated), mark what was not run, and commit with explicit paths.
Do not install anything on the user's machine and do not touch `~/Applications`, `~/Downloads` or `~/.local/share/deck`. Do not run Gradle or any Android build (another task is using it).

### Task 10b: Final Android verification

After Task 12 is merged: `./scripts/check.sh` (full Rust and Android tests, clippy, fmt, Windows target checks), then confirm `android/app/build/outputs/apk/debug/app-debug.apk` is fresh and record its size and sha256 in `docs/compatibility.md`.

