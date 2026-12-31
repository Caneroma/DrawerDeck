# Changelog

All notable changes to DrawerDeck (Open Deck before the rename) are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Version numbers follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section for
a tag into the GitHub release notes, so each release heading must read `## [X.Y.Z] - YYYY-MM-DD`.

## [Unreleased]

## [0.3.2] - 2026-12-31

Buttons that just work.

**Before you update:** 0.3.1 cannot start with the buttons of this version. The first start keeps a copy of them,
`macros.before-0.3.2.toml` in the data folder. To go back, put it in the place of `macros.toml`.

### Added

- **Media page** (was Music): a card for everything that plays on your PC, in the colors of its cover. Swipe to the next one.
- **Open something:** a button for any file, folder, shortcut or script, as a double click does. Scripts can run quietly.
- **Real logos** on the buttons of programs and websites. A look you chose yourself stays.
- **Copy this button**, also with Ctrl+D.
- **Guides, step by step,** for Discord, OBS and GitHub.
- Scripts in Node.js, and a short "What is new" after each update.

### Changed

- Buttons for mic, sound and hold to talk always show what is really on. An icon chosen for them before is not shown any more.
- A press that fails says why.
- New button asks fewer questions.
- The speed test measures longer and says what your line is good for. It can use up to 1.5 GB and tells you before it starts.
- Network and Battery share one row, and the Keyboard page has Backspace in place of Delete.

### Fixed

- Windows: the camera is shown as on only while a program really uses it.
- Windows: a program opened through a shortcut shows that it is running, and `.bat`, `.cmd` and shortcut files open as a double
  click does. Not tried on a real Windows PC yet.
- Linux: a library update closes a hole through which another program on the same PC could cut DrawerDeck off.

Logos and names belong to their owners. DrawerDeck is not connected with them.

## [0.3.1] - 2026-12-28

This is an alpha: things still change from one version to the next. OBS, Docker, Steam and Codex were tried with
stand-ins for these programs, not with the real ones; Discord was tried with the real one on Linux only.

Before you update: 0.3.0 cannot start once a deck has one of the new buttons (OBS, Docker, Steam, Discord, or a new tile
of GitHub, the calendar, AI chats or your scripts). If you may want to go back, keep a copy of `macros.toml` from the data
folder first.

### Added

- Codex: its limits in the AI limits tile and info tile, its chats from the hook's events, and answers
  from the devices that may answer AI chats, off until switched on. Not tested with Codex yet.
- Claude, OpenCode Go, Codex and Antigravity are alike on the phone: each has its own cell in the row and its own colour;
  the offer to answer AI chats covers Claude Code, OpenCode and Codex.
- Buttons from your connections: New button has a part of its own for them, under the general ones. Only what is connected
  stands there.
  - GitHub: pull requests with their checks, reviews, a release (building, waiting for your approval, public or failed), a
    workflow of your choice, issues and mentions, or a project to open. A tap lists what is behind the number; "Open on the
    PC" opens the page there.
  - Google Calendar: the next meeting, or how many are left today.
  - AI chats: how many work and how many wait, or the newest one. Your own scripts: the last alert.
- An alert when a release or a workflow waits for your approval on GitHub.
- PC page: a Network box with down, up and whether the internet answers, and a speed test that runs only when you press Start.
  The test talks to a server of Cloudflare. While the box or an Internet tile is shown, the PC opens a connection to
  1.1.1.1, 1.0.0.1 or 8.8.8.8 every 10 seconds to measure the answer time; nothing is sent over it.
- On air: while a program uses your mic or camera, a line at the top of every page says so. A tap shows which program and can
  mute the mic. The calm clock can show a large "On air" sign.
- OBS: buttons for scenes, recording, going live (asks first), a source, the sound and the mute of a source, and saving the
  last minute, with the running time on the button. It uses OBS' own remote control on this PC; switch it on in Connections.
- Docker: start and stop a container or a whole Compose project. Stopping asks first, and a container that stopped by itself
  is marked.
- Steam: a button for each game you choose, with its picture and the progress of an update.
- Discord (experimental): your voice channel with who is in it and who speaks, buttons for mute, deafen, leave and joining a
  channel, and an alert when somebody mentions you. You choose what the devices may see and do. You register an app of
  your own at Discord once; the window leads you through it in four steps. Not tried on Windows yet.
- Discord: tap a face for that person's volume (0 to 200%) or to mute them only for yourself; tap your own for Input Volume,
  Output Volume and Push to Talk. Each of your own settings can be a button too, also which mic and headset Discord uses. Tried
  with the real Discord on Linux.
- A deck can follow a program: the devices change to it while that program is in front, and back afterwards. After a change by hand
  it waits 5 seconds and then comes by itself. For Windows and KDE Plasma; tried on KDE Plasma, not on Windows yet.
- A deck as a file: save one, and add one from somebody else. Before it is added you see what every button does, and
  a button works only after you allow it.
- Windows: the battery of a PC that has one (state, charge, watts and time left), shown with the power readings. Not tried on a real Windows PC yet.
- Windows: the watts of the processor and of the graphics card, read from LibreHardwareMonitor's "Powers" group. Not tried on a real Windows PC yet.
- Windows: `drawerdeck alert` from your own scripts, while the connection "Your own scripts" is on. Not tried on a real Windows PC yet.
- Discord: the people in the voice channel show their Discord picture, kept on the PC after the first load (a letter
  until it has come).

### Changed

- The phone and tablet show that more decks are beyond the visible ones: arrows at the ends of the row, and a key with the number of hidden decks ("+3") that opens the list.
- An AI program that is switched off under Connections says so on the PC page and on the phone or tablet, instead of "No AI chats are working right now.", and its chat tiles say "Off on the PC".

### Fixed

- A deck that follows Discord comes on Linux: Discord writes its start line in a way DrawerDeck did not read.
- GitHub tiles and alerts work for accounts with many unread notifications.
- Calendar times follow a change of the PC's time zone at once, and meetings that name a known zone without its rules keep that zone.
- On a tablet, the mic's level no longer covers the lamp of its button.
- In Connections, an open row no longer paints over the heading while the list is scrolled.
- Names on narrow buttons of a "one of a few" row no longer run under the lamp.
- Discord: the window lists the voice channels of all your servers, and a join button can be made for any of them.
- "No internet" shows only when no address of the internet check answers: the check asks 1.1.1.1, 1.0.0.1 and 8.8.8.8, so one
  address that a router refuses no longer makes a working connection look dead.

### Security

- Linux: `zbus` 6.9.0, against a fault with which another program on the same PC could cut the app off from the system's
  message bus (RUSTSEC-2026-0724).

## [0.3.0] - 2026-12-27

This is an alpha: things still change from one version to the next.

Before you update: 0.2.1 cannot start once a deck has one of the new kinds of button (hold to talk, an info tile, several
steps). If you may want to go back, keep a copy of `macros.toml` from the data folder first.

### Added

- Connections, a new section in the window. Each row opens in place and says how it stands. Nothing in it reaches a device
  until you switch it on, and you choose which devices get it:
  - Your own scripts: `drawerdeck alert "Backup is done"` shows a line on your devices. Linux only for now.
  - GitHub, through its own tool `gh`: a review waits for you, a build failed, somebody mentions you.
  - A calendar by its private address: "Team call in 10 min".
  - AI chats: a switch for each program, and what to tell you: waits for you, is done, stopped with an error.
- Answer an AI chat from a phone or tablet: allow or deny what Claude Code or OpenCode asks, and answer its questions. Off
  until you switch on "Can answer" for a device under Connections; it counts for every AI program that is on. A device that may
  not answer says how to switch it on, and "Show me on the PC" opens the window at that switch. Allow has to be held, and it
  counts once only. Without an answer the PC asks as before.
- The mic button shows whether your mic hears you: small green lamps follow your voice, and after five seconds without a
  sound the button turns yellow and says "No sound". Only the loudness goes to the device, never the sound. The PC listens
  only while a device shows such a button and the mic is on; to a Bluetooth headset only while another program uses its mic.
- Hold to talk on a deck: the mic is open only while a finger is on the tile. Slide up to keep it open. It closes by itself
  when the connection ends. Its other way, Hold to mute, mutes the mic while you hold it. For the whole PC or one program.
- Info tiles on a deck: disk, an AI limit, reviews and builds from GitHub, the next meeting, days until a date, the time in
  another city, or the last line of your own script.
- A button of several steps: open something, press keys, set the volume, wait, run a script, at most 12. All steps are
  checked before the first one runs. The button shows the step it is at; a tap lists them, with Stop and Try again.
- A ringing timer also stands at the top of Music, Touchpad and PC. A tap stops it.
- Windows: an icon beside the clock, as on Linux. Its menu lists the connected devices, each with Disconnect. A click or
  Enter opens the window; starting DrawerDeck again opens the window of the running copy.

### Fixed

- "OpenCode waits for you" did not come, because the PC read OpenCode's list in the wrong form.
- Windows: with Keep running on, the X only minimized the window. Now it closes the window and the app stays beside the
  clock, as on Linux.
- Windows: reading the AI chats and limits, and running a script, could open an empty console window for a moment.
- While New button was open, the window drew itself again without a pause and kept the processor busy.
- The waiting times under `[usage]` in `config.toml` had no effect in the window app.

## [0.2.1] - 2026-12-26

This is an alpha: things still change from one version to the next.

### Added

- The PC page shows how many watts the processor and the graphics card use, and on a laptop the battery: how full it is,
  how long it lasts, what the whole laptop uses, and how much it still holds compared with a new one. Linux only for now.
- Keep awake, in the Settings of the phone: the screen stays on while DrawerDeck is open and the PC is connected.
- The time stands at the top of every page of the phone and tablet.
- Calm clock: after 5 minutes without a touch the page turns black with a dim clock, the song that plays and a word when an
  AI chat waits for an answer. From 22:00 to 7:00 it shows only the time, very dark. The first touch only wakes the page. It
  can be switched off in Settings.
- AI limits look ahead: "Enough until it resets", or about when a limit runs out.
- Music on a deck: a tile four wide and two high with the cover, the buttons and the position. The music bar is hidden on a
  deck that has it.
- AI limits on a deck: a tile two wide with every limit of Claude, OpenCode Go or Antigravity, how much of it is used and
  when it resets.
- After an update of the PC an open page loads itself again at a quiet moment.
- Linux: the menu of the icon beside the clock lists the connected devices, each with Disconnect.
- Numpad, beside Touchpad and Keyboard: the keys of a real number pad, large, with repeat and a short vibration, also over
  the whole screen. A number is always a number, whatever Num Lock says.
- Timer on a deck: a tile with a name and a time that runs and rings on the PC, the same on every device, also on the calm
  clock. While it rings, its tile flashes and says "Tap to stop", and the same stands first in the row at the top of every
  deck. The PC's message says how to stop it too.
- Alerts: an AI chat that waits for an answer, is done or has failed, and a script button that failed. They stand in the row at
  the top of the phone, at the right on a tablet, and on the calm clock. A device gets only what it may see anyway.
- The row at the top of the phone is swiped sideways, and Edit at its end chooses what stands there and in which order.
- The right side of the tablet's Deck is your own: every section can be switched off and moved.
- Shortcuts: a list of all keys and gestures, in the side menu, with ? or F1. The phone's Settings
  list the gestures.
- Three fingers on the touchpad: all windows, the desktop, the desktop before or after, a middle click. Each can be changed in
  the phone's Settings.

### Changed

- Decks are made of square tiles, four in a row, and look the same on the PC, a tablet and a phone: what you arrange on the
  PC is what every device shows. The switch "Phone | Tablet" is gone. Places of 0.2.0 are taken over, the tablet's first.
- A button can be two tiles wide, or two by two.
- `macros.toml` has `at` and `size` in `[macros.place]`. Before the first change the old file is kept as
  `macros-before-tiles.toml`; version 0.2.0 does not read the new form.
- The PC is read only while a phone or tablet looks at the readings. Disk space and names are read every 30 seconds.

### Fixed

- Linux: a laptop's NVIDIA graphics card can sleep while DrawerDeck runs, also with a phone connected.
- iPhone: opened from the Home Screen, the page fills the whole screen, and there is less empty room under the tabs.
- The calm clock keeps a long song title on one line.
- iPhone: "Keep awake" asks for the screen during a touch, as iOS wants it. After the page was opened it takes one touch.
- Windows: a web app such as YouTube has its name on the Music page, not a row of letters.

## [0.2.0] - 2026-12-25

This is an alpha: things still change from one version to the next.

The app is now called DrawerDeck, and so are its files: `DrawerDeck-x86_64.AppImage`, `DrawerDeck-Setup.exe`,
`drawerdeck_<version>_amd64.deb` and `drawerdeck-<version>-linux-x86_64.tar.gz`. An installed Open Deck is updated in
place and keeps its buttons, settings and devices.

### Added

- The PC window has four sections: Your Decks, Devices, Pages and Settings. Ctrl+1 to Ctrl+4 open them.
- Buttons sit in decks. In Your Decks the decks are tabs: click one to rename, move or delete it, drag it to another
  place, or drop a button on it. Pages chooses which pages the phone shows.
- A new button is made in small steps: what it should do, one question at the most, and "This is your button" with
  name, picture and colour filled in. The button and a sentence that says what it does grow beside the questions. The
  search finds things to do and the programs of the PC. A button is changed with the same pages.
- Without a button the window offers four to start with, and gives one short tip after each of the first four.
- The whole picture library, 1,512 pictures, with a search and groups.
- A program button says "Opening" until the program's first window is there, then "Running".
- Experimental, and may not work in all programs: a button for one program only. Keys can go to one program that is in
  the background (on Linux this needs KDE), the mic can be muted in one program while others still hear you, and a wheel
  or slider can set the volume of one program. The window marks them as experimental.
- Your Decks works with the keyboard alone: arrows, Enter, Esc, Shift or Alt with arrows to move, Page up and Page
  down, Home, End, N and Delete.
- The version and "Check for updates" stand above Quit in the PC window.
- Linux with a tray: with Keep running or Start with the PC on, the X closes the window and an icon stays beside the
  clock, with the number of connected devices, Open and Quit. Start with the PC shows only the icon.
- Linux: starting DrawerDeck while it runs opens the window of the running one.
- A click on the code in Devices, or Enter on it, shows it large. It closes by itself when a device asks to
  connect.
- Devices: Scan code on the connect page reads the code the PC shows, with the phone or tablet camera. A device
  without a camera is told so.
- A device's name ends with a short suffix, so two phones of the same model are two devices. A new pairing with the
  same suffix replaces the old one.
- A pairing request waits two minutes for Allow on the PC. After that it is refused.
- If the PC's address changes, the PC checks within five seconds, announces itself again and makes a new pairing code.
- The phone and tablet pages: Deck, Music, Touchpad and Keyboard, PC, and Settings.
- The PC window shows notices, one at a time: when the PC is not on a network, when only this PC can connect, when
  the firewall may keep phones out, when the touchpad and keyboard need permission on the PC, when the app keeps
  running after the window closes, and when an update is ready.
- Music: a list of players, 10 seconds back and forward for videos, and on Linux with KDE previous and next for
  YouTube videos in Chrome.
- A guide in the phone's Settings for putting DrawerDeck on the home screen.
- Lock beside sleep, restart and turn off on the PC page.
- The music bar on the Deck is a drawer: pull its tab down for more room, up to get it back. The tab is bright while
  something plays.
- Lock and Sleep can be buttons on a deck. Sleep asks first.
- Buttons show their state: a program shows "Running" and "Done", also when it was opened elsewhere; Mic and Sound show
  "On" and "Muted". What the PC cannot read is not claimed.
- "Show on and off" is an option of a button for keys, a script or a program: it shows whether it is on. "Show it once"
  finds out how the PC can tell; otherwise the button remembers the last press.
- A deck is a grid: drag a button to any free place, and gaps stay. A phone has 3 columns and a tablet 4, each with an
  arrangement of its own.
- "Hold the keys while I press": the keys of a button stay down as long as the finger is on it.
- A running script can be stopped: hold its button on the phone, or press Stop in the PC window. What it opened stays open.
- Wheels and sliders on a deck: the volume of the PC or of one program, the level of the mic, the brightness of the
  screen (never below 5 percent), or keys used as a wheel, with one shortcut to the right and another to the left. Each takes two places. What the PC
  does not have is not offered. The mic, one program and the brightness need Linux.
- "Speakers or headset": two to four sound outputs side by side, one tap changes where the sound comes out (Linux).
- AI chats: the phone and the tablet show whether the chats of Claude Code, OpenCode and Antigravity are working, done
  or waiting for an answer, on top of the Deck and on the PC page. A chat that waits or is done vibrates once while the
  page is open. Off at first, one switch in Settings for all devices. What is written in a chat never leaves the PC.
- Settings: Start with the PC, Keep running, Power buttons, AI chats, Touchpad and keyboard, and Updates.

### Changed

- New look for the PC window, the phone and the tablet, with one colour look only.
- The phone's tabs are Deck, Music, Touchpad and PC. Settings opens over them.
- Power buttons (sleep, restart and turn off from a device) have one switch in Settings for all paired devices. The
  switch replaces the separate setting for each device.
- Updates are in Settings, not in their own section.
- A device does not receive what a script printed. It sees whether a run succeeded.

### Fixed

- A program or a website that a button opens stays open: it was closed after 30 seconds, or when DrawerDeck
  quit. While a program is open its button shows "Running" with the time, and "Done" when it is closed; a limit
  written into `macros.toml` still holds for a program.
- A second device can connect right after the first one. The PC shows a new code as soon as one is used.
- A pairing request that nobody answers no longer keeps other devices from connecting, and a request that is
  cancelled on the device disappears on the PC.
- Two iPhones, iPads, Macs or Windows browsers no longer replace each other in the list of devices.
- The PC lets go of the mouse button when the connection ends while Drag is on.
- A button that takes longer than 15 seconds shows how it ended, and a failed button says why.
- A phone or tablet says that the PC is away, and shows its last readings in grey instead of as new.
- Shuffle and repeat are only offered for players that can do it. Videos get 10 seconds back and forward instead.
- Ctrl+C, Ctrl+V and Ctrl+X can be recorded for a button, and a website works without `https://`.
- When the PC cannot ask for the permission for mouse and keyboard, the window shows the line to run by hand.
- A script is no longer ended after 30 seconds, together with what it opened. It has a limit only when one is chosen.
- A phone notices within 9 seconds that the connection is gone, instead of when the browser does.
- An error in the log at every disconnect of a device is gone.
- A phone that stops answering can no longer keep its connection, or a mouse button held, after it was removed.

### Removed

- Colour themes and the choice of theme. A theme stored by an earlier version is ignored without an error.
- The switch that turned the browser client off. The browser client is always on.
- Macro presets, the "Details for support" view and the old Connect, Macros, Pages and Settings sections.
- The PC window no longer shows or fetches website icons. A button shows its picture from the icon font.
- Power controls for each device.

## [0.1.2] - 2026-12-21

### Fixed

- The Linux menu entry and package description now say that Open Deck serves a browser client to phones and tablets.
- The pairing steps printed on the command line now describe the browser flow.

## [0.1.1] - 2026-12-21

Open Deck is a PC app that serves a browser client to phones and tablets over the local network.

- Browser client with usage, system readings, macros with site icons, media, keyboard and touchpad.
- Macro and page editor on the PC.
- Pairing by QR code, with approval on the PC.
- PC power actions (shutdown and suspend), off by default for each device.
- Signed in-app updates, checked against a signed file list.
- Downloads for Linux (AppImage, Debian package, tarball) and Windows (portable program and installer).
- Licensed under MIT OR Apache-2.0.

Known limits: Windows is checked by compile only, and a browser cannot send Wake-on-LAN, so a phone cannot wake the PC.
