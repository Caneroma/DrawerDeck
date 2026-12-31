# DrawerDeck release checklist (real devices)

Go through this list on real devices before every release. The automated tests and the browser check
(`scripts/verify-web.sh`) cover the code; they do not replace it. Tick a box only when you have seen the step yourself.
Write the date, the PC system, the phone or tablet and its browser, and the build (its file name and SHA-256) beside the
list, and any failure next to the step that failed.

Use a build from the current commit. Use a PC you own, and a phone or tablet on the same Wi-Fi.

## 1. Install and start the PC app

- [ ] **Linux, AppImage:** `chmod +x DrawerDeck-x86_64.AppImage`, then run it. The DrawerDeck window opens.
- [ ] **Linux, Debian or Ubuntu package:** `sudo apt install ./drawerdeck_<version>_amd64.deb` installs and the menu
      entry says DrawerDeck.
- [ ] **Linux, tarball:** `./install.sh` installs without root into `~/.local`; `./uninstall.sh` removes it.
- [ ] **Windows, installer:** `DrawerDeck-Setup.exe` installs for your user only, with no administrator prompt, and
      the Start Menu entry starts the window.
- [ ] **Windows, portable:** `DrawerDeck.exe` opens the same window.
- [ ] The window has five sections in the sidebar: Your Decks, Devices, Pages, Connections and Settings. Ctrl+1 to
      Ctrl+5 open them in that order.

## 2. The PC window

- [ ] **Your Decks:** the decks show as tabs, with the buttons of the open deck. Make a button with **New button**:
      give it a name and a picture, and choose what it does (Program, Website, Keys or Script). **Try it** runs it on
      this PC and says what happened.
- [ ] A program is written as one line, with its arguments after the name. Ask first makes the phone ask before the
      button runs.
- [ ] **Decks:** make one with **New deck**, type its name and press Enter; drag a tab to another place; drag a
      button to another place and onto another deck's tab; delete a deck and press **Undo**. The phone shows the same
      decks and order.
- [ ] **Keyboard:** without the mouse, make a deck and three buttons, move one with Shift and an arrow, delete one
      with Delete, and press **Undo** (down from the last row, then Enter). Esc in a name field keeps the old name.
      The white frame always shows where you are.
- [ ] **Devices:** click the code: it opens large and the phone's camera reads it. Esc closes it.
- [ ] **Pages:** turn Media, Touchpad and PC off, and the phone's tabs go with them. Turn them on again.
- [ ] **Shortcuts:** the row above Quit, **?** and F1 open the list of keys and gestures; Esc closes it.
- [ ] **Version:** above Quit, **Check for updates** says the same as **Check now** in Settings.
- [ ] **Settings:** Start with the PC, Keep running, Power buttons, Touchpad and keyboard, and Updates are all there.
      Each change is kept after you close and open the window.
- [ ] **Notices:** when the PC is off the network (unplug Wi-Fi and cable), the window says so; it goes when you
      reconnect. The notices show one at a time.

## 3. Pairing a phone or tablet

- [ ] **Devices:** the code and the steps show under "Add a device". **Copy link** puts the link on the clipboard.
- [ ] **Scan the code** with the phone camera (Android Chrome, or Safari on iPhone and iPad). The browser warns
      about the certificate once; continue. The connect page says "Now press Allow on your PC".
- [ ] Press **Allow** in the PC window. The phone opens the Deck. The device is listed under "Your devices" with its
      name and a short suffix in brackets.
- [ ] Do not press anything in the PC window for two minutes: the request is refused, and the phone says
      "Your PC did not allow it".
- [ ] Pair a second phone of the same model: it gets its own suffix, so the two are two devices.
- [ ] Open the link again after it was used: the connect page says "This code no longer works".
- [ ] A device removed in the PC window opens the connect page with "This device was removed".
- [ ] **Scan code** on a computer without a camera shows "No camera found."

## 4. The phone or tablet pages

Check each page held upright on a phone, and turned sideways.

- [ ] **Deck:** the row at the top swipes sideways, snaps to its cells, and does not change the deck. **Edit** at its end
      switches a cell off and moves another. On a tablet, **Edit** below the right side does the same with the sections.
- [ ] A deck looks the same in the PC window, on the phone and on the tablet. A button made two tiles wide is so on all three.
- [ ] **Open something:** a script with **Run it quietly** opens no window; its button shows Running, then Done or Failed. A file
      that is gone says why.
- [ ] **Copy this button:** in the column, or Ctrl+D, makes a second button. A program's button takes its real logo and colour;
      a look you chose stays; **Use its logo** brings the logo back.
- [ ] **Logos of websites:** a website's button takes its logo (the window asks the site once; a phone never does). A look
      you chose stays. A website without a logo keeps the app's own picture.
- [ ] **Deck, buttons:** press a button: it shows Sent, Running, then Done or Failed. A button that asks first shows "Run <name>?" before it runs.
- [ ] A program's printed text does not reach the phone: the button shows its state only.
- [ ] **Media:** the title, artist and picture of what the PC plays show, with play, pause, previous, next, seek,
      shuffle, repeat and mute. The volume wheel changes the PC's volume when you drag it or press the arrow keys.
- [ ] **Media, two sources:** start music and a video: two cards show, each with its logo under it. Swipe or tap a logo to
      choose which one all devices control.
- [ ] **Touchpad:** move with one finger, tap to click, two fingers to scroll, and Drag holds the left button until
      you press Drag again or leave the page.
- [ ] **Three fingers:** up shows all windows, down the desktop, left and right change the desktop, a tap is a middle click. A
      label says what will happen before the fingers lift. Settings, **Three fingers**, changes one of them.
- [ ] **Numpad:** type a column of numbers into a spreadsheet, with Num Lock on and with Num Lock off. Hold Delete last: it
      repeats and stops at once when the finger lifts.
- [ ] **Timer:** set one to 1 minute on the phone. The tablet shows the same time. The PC rings and shows a message, the tile
      flashes with "Tap to stop", the row of another deck shows it too, and one tap ends the sound.
- [ ] **Alerts:** let an AI chat ask you something: the phone says that it waits, first in the row. A script button that ends
      with an error gives an alert without what the script said.
- [ ] **Keyboard:** type in "Type here, then send", press Send, and the text appears on the PC. The keys and the
      shortcuts send.
- [ ] **PC:** the readings (Processor, Graphics, Memory and Disk) and the AI limits show, with "Resets in" times.
- [ ] **PC, power buttons:** with the Power buttons switch on in the PC window, Lock, Sleep, Restart and Turn off
      appear. Sleep, Restart and Turn off ask first; Lock does not. Run them only on a PC you can afford to restart.
      With the switch off, the power keys are not shown.
- [ ] **Settings** opens over the tabs. It shows Full screen, Home screen (Add, where the browser allows it), Pointer
      speed, the PC's name and **Disconnect**. Disconnect asks "Disconnect from <PC>?" and says that you need the code
      on the PC to connect again.
- [ ] Keep awake is on in Settings: the screen stays on for longer than the device's own limit while the page is open and
      the PC is connected. Switched off, the screen goes dark as usual.
- [ ] Calm clock: after 5 minutes without a touch the page is black with a dim clock. The first touch only wakes it and
      presses no button. From 22:00 to 7:00 only the time shows.
- [ ] Laptop: the PC page shows the battery, and on battery power what the whole laptop uses. A desktop shows no battery.
- [ ] Laptop with an NVIDIA card: with DrawerDeck running and nothing using the card, it falls asleep after about a minute
      (`cat /sys/bus/pci/devices/<card>/power/runtime_status` says `suspended`), also while a phone shows the readings.

## 4a. Connections, answers and the new buttons

- [ ] **Connections:** everything new is off. GitHub signs in through its own tool; a review or a failed build gives an alert
      on the devices chosen, and on no other.
- [ ] **Google Calendar:** paste the private address: the next meeting is announced ten minutes before it starts, at the
      right time of day. The address is not shown on any device. A repeated meeting and one from another time zone
      stand at the right time too; change the PC's time zone while DrawerDeck runs: the times follow.
- [ ] **Your own scripts**, on Linux and on Windows: `drawerdeck alert "Backup is done"` shows the line on the devices chosen.
- [ ] **Connections open in place:** each row opens and closes with a click anywhere on it, one at a time, and is in view as a whole.
      The line under each name is true. In a small window nothing is hidden behind another part.
- [ ] A device without "Can answer": a tap on "Claude waits for your answer" says how to switch it on. "Show me on the PC" opens the
      window at the framed switch, also when it was closed to the icon beside the clock.
- [ ] **Answer Claude Code:** under Connections, Claude Code, switch on "Can answer" for one device. Let a chat ask for a command: that device shows the whole
      command, another one only that a chat waits. Let go of Allow too early: nothing is sent. Hold it: the chat goes on.
      Deny another one. Answer a question with choices. Leave one alone: the PC asks as before.
- [ ] **Answer OpenCode and Codex:** the same. "Can answer" counts for all of them; each only while it is on. In Codex, trust the
      hook once with `/hooks`; its entries are gone from `hooks.json` after switching off.
- [ ] Cut the phone's Wi-Fi right after Allow and turn it on again: the page never says that nothing was sent, and then shows
      what became of the answer.
- [ ] Switch answering off while a request is open: it leaves the device. Claude Code's settings file is as it was before.
- [ ] **Hold to talk:** in a call the others hear you only while the finger is on the button. Slide up to keep it open. Turn
      the phone's Wi-Fi off while you talk: the mic closes. With Hold to mute it is the other way round.
- [ ] **The mic's lamps:** open a deck with a mic button and speak: the lamps follow your voice. Say nothing for some seconds:
      the button turns yellow, "No sound" (a mic with much noise of its own may keep one lamp lit). Mute it: the lamps are
      dark. Go to Media: the PC's sign that the mic is in use goes out.
- [ ] The same with a Bluetooth headset: without a call there are no lamps and the music keeps its good sound; in a call the
      lamps move; after the call the good sound comes back while the deck is still open.
- [ ] **Sound and mic:** mute the mic or the sound in another program: the buttons show the change, with one look everywhere.
- [ ] **Several steps:** open a program, wait 3 seconds, set the volume. The button counts its steps; a tap lists them, with
      Stop. A step that cannot run is said before the first one starts.
- [ ] **Info tiles:** the disk shows the same as the system; the time of another city is right; a warning lights the lamp.
- [ ] **Ringing timer:** let it ring while Media, Touchpad or PC is open: a yellow key stands in the header, and a tap on it
      stops the sound. Nothing else in the header moves.

## 4b. Other programs, network, On air and decks

Each program first off, then on, under Connections. Its buttons stand under New button only while it is on.

- [ ] **OBS:** type the port and the password. Scenes change and the lit one is right, also when you change it in OBS. Record shows
      its time. Go live asks first. The sound wheel and the mute follow OBS. Save the last minute says Saved. Close OBS: the
      tiles are dim, the first one offers Open OBS. A wrong password is said in the row.
- [ ] **Docker:** a container and a project start and stop, stopping asks first; one that stops by itself is marked. Without the
      right to use Docker the row says so.
- [ ] **Steam:** the list has your games with their pictures; a press starts one, and the button says that it plays.
- [ ] **Guides:** Discord (8 steps), OBS (4 steps) and GitHub (2 steps) show their steps in order; Discord and OBS with drawings.
- [ ] **Discord:** set it up with the steps in the window. Mute, deafen, join and leave work, and the tile follows what you do
      in Discord. Who speaks has a green ring. A mention gives an alert without its words. A device that is not in the list
      says "Off on this device". Close Discord and open it again: the tile comes back. The people show their pictures, also after
      a restart; a changed picture follows within half a minute. New button lists the voice channels of all your servers.
- [ ] **A connection without its setup** (Discord, GitHub, calendar): switched on, its row opens by itself with the steps.
- [ ] **More decks than fit:** an arrow at the edge and "+1" on the key beside the names, on phone and tablet.
- [ ] **An AI program switched off** under Connections: phone and tablet say so, not "No AI chats are working".
- [ ] **GitHub and calendar tiles:** the numbers are the ones on the web; a tap lists what is behind them; "Open on the PC" opens the page.
- [ ] **Speed test:** before Start, a warning says what the test uses (up to 1.5 GB; on a connection that counts its data,
      it stops at 100 MB). The result says what the line is good for.
- [ ] **Network:** pull the PC's cable or turn its Wi-Fi off and on: the box says that the internet does not answer, then that it
      does. On a network that blocks 1.1.1.1 it still says that the internet works. The speed test runs only after Start, can be stopped, and its result is near that of another speed test.
- [ ] **On air:** join a call: the line stands on every page and names the program; "Mute my mic" mutes. After the call it goes. The same with the camera.
- [ ] **A deck that follows a program** (Windows, KDE Plasma): bring the program to the front: the deck comes on the phone, and the one from before
      afterwards. Change the deck by hand: nothing moves for 5 seconds, then it comes by itself. Switch Follow my PC off on one device: that one stays.
- [ ] **A deck as a file:** save one, add it on another PC: every button waits for Allow and does nothing before. No sign-in is in the file.
- [ ] **AI programs:** each one that is on this PC has its limits in the row at the top, the side column, the PC page and as a tile, in
      its own colour.
- [ ] **Windows:** the battery of a laptop, and the watts from LibreHardwareMonitor, stand on the PC page.

## 5. The PC goes away and comes back

- [ ] Leave the phone on the Deck. Close the PC app completely (Quit in the sidebar). About 20 seconds later the page
      shows the box "Your PC does not answer", over the Deck.
- [ ] **Connect again** opens the connect page. Start the PC app again: the page comes back without a new code, and
      the box goes.
- [ ] Turn off the Wi-Fi on the PC and then on again: the window shows the notice, and the phone reconnects.
- [ ] Keep running: close the window with Keep running on. The phone stays connected. Open the window again.

## 5a. The icon beside the clock (Windows; Linux with a tray: KDE Plasma on Wayland and on X11, Xfce, GNOME with AppIndicator)

On Windows the same list applies, with these differences: the icon sits in the notification area (Windows may keep it
under the arrow until it is dragged out); a left click or Enter opens the window and a right click or the menu key opens
the menu; the taskbar entry of the window goes with the window; restarting `explorer.exe` from Task Manager brings the icon
back; Quit leaves no icon behind.

- [ ] With Keep running on, the X removes the window from the screen and from the taskbar; an icon stands beside the
      clock; the phone stays connected and its buttons work. The first time only, the system says "DrawerDeck is still
      running".
- [ ] Minimise only minimises.
- [ ] A click on the icon, and **Open DrawerDeck** in its menu, open the window in the same section. With the window
      minimised or behind another, they bring it to the front (on Wayland a new window takes its place).
- [ ] KDE: set focus stealing prevention to Medium (System Settings, Window Management, Window Behaviour) and repeat
      the line above, a second start and a new device asking. The window still comes to the front.
- [ ] The menu lists the connected devices, each with **Disconnect**, which ends the connection of that device only.
- [ ] The menu's first line follows the devices that connect and leave. **Quit** ends the app and the phone says that
      the PC is away.
- [ ] Turn Keep running and Start with the PC off: the X quits.
- [ ] Sign out and in with Start with the PC on: no window, only the icon.
- [ ] Start DrawerDeck from the menu while it runs: the window opens, and no second copy stays.
- [ ] With the window closed, restart the panel (Plasma: `systemctl --user restart plasma-plasmashell`): the icon comes
      back and no window opens.
- [ ] With the window closed, let a new device ask to connect: the window opens in Devices with the request.
- [ ] On plain GNOME (no tray): the X minimises, and the notice in the window says so.

## 6. Address and network

- [ ] Move the PC to another Wi-Fi network. Within about five seconds the window shows a new code. A paired phone
      that has lost the PC shows the box, and connecting again with the new code works.
- [ ] A phone on a different network cannot reach the PC (it shows the box).
- [ ] When Windows asks about the firewall, allow DrawerDeck on private networks. The window shows a notice when the
      firewall may keep phones out.

## 7. Updates

- [ ] Settings, Updates: the window shows the version and checks for a new one. A build without the signing key says
      so and downloads nothing.
- [ ] A newer release shows a banner; nothing installs until you click. On Linux the AppImage keeps the old file as
      a backup. On Windows the installer opens only after a second click.
- [ ] After an update, **What is new** shows the news of the new version.

## 8. Platforms

Tick the combinations you have tested. Each one needs sections 1 to 6, with 4a, 4b and 5a.

- [ ] Linux PC, Android phone (Chrome)
- [ ] Linux PC, iPhone (Safari)
- [ ] Linux PC, iPad (Safari), landscape and portrait
- [ ] Windows PC, Android tablet (Chrome)
- [ ] Windows PC, iPhone (Safari)
- [ ] Windows PC, iPad (Safari)
- [ ] Windows: the same checks as Linux, with media control, the touchpad and the keyboard on the PC
- [ ] Windows: a `.bat` file as an Open button runs (quietly, with **Run it quietly**), and a `.lnk` shortcut opens as a double click does.
- [ ] Windows: a file dropped on the window becomes a button.
- [ ] Windows: on a PC without a camera, On air shows no camera line.

## Record

| Date | PC system and version | Phone or tablet and browser | Sections done | Failures and notes |
|---|---|---|---|---|
|  |  |  |  |  |
