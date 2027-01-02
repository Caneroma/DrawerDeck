<p align="center">
  <img src="docs/screenshots/hero.png" alt="DrawerDeck on a PC, a phone and a tablet: a deck for streaming with scenes, recording and a voice channel, and an everyday deck with a volume wheel, a brightness slider and a running timer" width="100%">
</p>

<p align="center">
  <a href="https://github.com/Caneroma/DrawerDeck/releases/latest"><img src="docs/screenshots/badges/download.svg" alt="Download the latest release"></a>
  <img src="docs/screenshots/badges/pc.svg" alt="For Windows 10, Windows 11 and Linux">
  <img src="docs/screenshots/badges/devices.svg" alt="For any phone or tablet with a modern browser">
  <a href="#license"><img src="docs/screenshots/badges/license.svg" alt="License: MIT or Apache-2.0"></a>
  <a href="https://ko-fi.com/rijhanbhatia"><img src="docs/screenshots/badges/ko-fi.svg" alt="Support the project on Ko-fi"></a>
</p>

<p align="center">
  <a href="https://www.producthunt.com/products/drawerdeck-2?utm_source=badge-featured&amp;utm_medium=badge&amp;utm_campaign=badge-drawerdeck-2">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1397326&amp;theme=dark">
      <img src="https://api.producthunt.com/widgets/embed-image/v1/featured.svg?post_id=1397326&amp;theme=light" alt="DrawerDeck on Product Hunt" width="250" height="54">
    </picture>
  </a>
</p>

<h3 align="center">That old phone in your drawer is a control deck for your PC.</h3>

<p align="center">
  Free and open source. No account, no cloud, nothing to install on the phone.<br>
  DrawerDeck is an <b>alpha</b>: it works, and it still changes a lot from one version to the next.<br>
  <a href="https://pecularity.com/apps/drawerdeck"><b>Website</b></a> ·
  <a href="#get-started"><b>Get started</b></a> ·
  <a href="#what-you-can-do"><b>What you can do</b></a> ·
  <a href="#questions"><b>Questions</b></a> ·
  <a href="docs/setup.md"><b>Setup guide</b></a>
</p>

---

## See it work

<p align="center">
  <img src="docs/screenshots/make-a-button.gif" alt="A button is made on the PC by typing calc, appears on the phone at once, and shows Running after a tap" width="100%">
</p>

Type what a button should do, press Enter, and it is on your phone. Tap it there, and your PC does it.

## Get started

**1. Install DrawerDeck on your PC**

Get it from the [latest release](https://github.com/Caneroma/DrawerDeck/releases/latest):

| Your PC | Download | Then |
|---|---|---|
| **Windows 10, 11** | `DrawerDeck-Setup.exe` | Run it. It needs no administrator rights. |
| **Linux** | `DrawerDeck-x86_64.AppImage` | Make it executable and open it. |
| **Debian, Ubuntu, Mint** | `drawerdeck_…_amd64.deb` | `sudo apt install ./drawerdeck_*_amd64.deb` |

There is also a portable `DrawerDeck.exe` and a [Linux archive](docs/setup.md) that installs without root.

**2. Scan the code**

DrawerDeck shows a code. Point your phone's or tablet's camera at it and open the link. Both have to be on the same
network.

**3. Press Allow on the PC**

That's it. Your browser warns you once about the certificate: [here is why](#why-does-my-browser-warn-me).

> [!TIP]
> In the phone's Settings, **Home screen** shows you how to put DrawerDeck beside your apps, so it opens with one tap.

## What you can do

### Make a button for almost anything

<img src="docs/screenshots/pc-new-button.png" alt="The page What should your button do, with a search field and the choices Open something, Sound and mic, Press keys for me, Control this PC and Several steps, and the connections below them" width="100%">

| | |
|---|---|
| **Open something** | Any program, website, file, folder, shortcut or script, as a double click does. A script can also run quietly and say how it ended |
| **Press keys** | Any shortcut, once or for as long as you hold the button |
| **Sound and mic** | Mute, volume, or switch between speakers and headset; the mic button shows whether your mic hears you. The buttons always show what is really on, also when you mute somewhere else |
| **On and off** | Dictation, a recording, a VPN: the button shows whether it is on |
| **Control the PC** | Lock, sleep, brightness |
| **Write a script** | sh, bash, Python, Node.js, PowerShell, cmd or AutoHotkey |
| **Several steps** | Up to 12, one after another: open your editor, wait, set the volume |
| **Hold to talk** | Your mic is open only while your finger is on the button |
| **OBS** | Scenes, recording, going live, sources and sound, with the running time on the button |
| **Docker and Steam** | Start and stop a container or a project, start a game with its picture |
| **Discord** | Your voice channel with the people in it and who speaks, mute, deafen, leave, and join any channel (experimental) |
| **GitHub and Google Calendar** | Pull requests, builds, a release that waits for you, your next meeting |

Not everything is a button. **Wheels** and **sliders** set the volume, your mic's level or the brightness, and a wheel
of your own presses any two shortcuts: zoom in and out, next and previous tab, a bigger or smaller brush.

Buttons tell you what is going on: *Opening*, *Running*, *Done*, *On*, *Muted*. Choose from 1,500 pictures and seven
colors, sort your buttons into decks, and drag them where you want them. A button can be one, two or four tiles large, and
a deck looks the same on every device. Buttons of programs and websites take their real logo and its color by themselves, and a look you choose stays. **Copy this button** (or Ctrl+D) makes a second one. A press that fails says why.

More tiles do something of their own: a **timer** that rings on your PC, your **music** with its cover, your **AI limits**
with the time until they reset, and **info tiles** that show how full a disk is, the days until a date, the time in another
city, whether the internet works, or a line from your own script.

A deck can **follow a program**: your phone changes to it when that program comes to the front, and back afterwards. And
a deck can be **saved as a file** for somebody else. No button from such a file works before you allow it on the PC.

### Works with the programs you use

OBS, Docker, Steam, Discord, GitHub, Google Calendar, Claude Code, Codex, OpenCode, Antigravity and your own scripts. Each has
a row under **Connections** and is off until you switch it on. Its buttons then stand under **New button**. For your chats,
Discord, GitHub, your calendar and your scripts you also choose which devices see them. Discord, OBS and GitHub have a guide that goes step by step; Discord and OBS also show drawings of what to press. How to connect each one is in the
[setup guide](docs/setup.md#the-pc-window-sections-and-notices).

### Everything else on your phone

<img src="docs/screenshots/phone-pages.png" alt="Four phone pages: Media with cover and volume wheel, the numpad, PC readings with battery, network and AI chats, and the deck with the music drawer open" width="100%">

- **Media.** A card for everything that plays on the PC, songs and videos, in the colors of its cover. Swipe to the next one, or tap its logo: that is the one you control. Play, skip, seek and set the volume of whatever plays on your PC. On the deck, the player waits in a drawer
  at the bottom until you pull it up.
- **Touchpad, keyboard and numpad.** Move, click, scroll and drag, or type on your phone and send the text to your PC.
  Three fingers show all windows or change the desktop, and the numpad has large keys for long columns of numbers.
- **PC.** Processor, graphics, memory, disk and network at a glance, a speed test that says what your line is good for and warns about its data (up to 1.5 GB) before it starts, and buttons to lock, sleep, restart or
  turn off.
- **On air.** While a program uses your mic or camera, a line at the top says so, and can mute the mic.
- **AI.** How much of your Claude, OpenCode Go, Codex and Antigravity limits is used and when they reset, and which chat is
  working, done, or waiting for your answer.
- **Alerts.** An AI chat that waits for you, or a script that failed, stands at the top of your deck. Swipe that row for
  your PC's readings, and choose what it shows. GitHub, your calendar, Discord and your own scripts can send alerts too,
  once you switch them on.
- **Answers.** Allow or deny what Claude Code, OpenCode or Codex asks, and answer questions, without going back to your desk.
  It is off until you switch it on, for each device.
- **A calm clock.** With **Keep awake** on, the phone stays on beside your PC, and turns into a dim clock when you leave it
  alone.

### Made for tablets too

<img src="docs/screenshots/tablet-deck.png" alt="A deck on a tablet: scenes, recording and a voice channel on the left, readings, alerts and AI chats on the right" width="100%">

<p align="center">
  <img src="docs/screenshots/tablet-touchpad.png" alt="Touchpad and keyboard side by side on a tablet" width="49%">
  <img src="docs/screenshots/tablet-pc.png" alt="The PC page on a tablet: readings, network, AI chats and AI limits" width="49%">
</p>

## Private by design

- **It stays at home.** Phone and PC talk directly over your own network, encrypted. There is no server in between.
- **You decide who gets in.** Every code works once, and nothing connects until you press Allow on the PC. You can remove
  a device at any time.
- **Your secrets stay on the PC.** A phone sees a button's name, picture and color, never its command, script or keys.
  Your logins are never sent to it. Of your AI chats it sees the title and the state. Only a device you let answer them
  also sees the command, the change or the question that waits.
- **What goes online:** a daily look for updates on GitHub, and a question to the AI services you use, while a device
  shows their limits. For a button that opens a website, the PC asks that website once for its logo; phones never do. GitHub, your calendar and Discord are asked only after you switch them on; the
  pictures of the people in your voice channel come from Discord. While a device shows the
  network box, the PC measures the answer time to 1.1.1.1, 1.0.0.1 or 8.8.8.8; the speed test talks to Cloudflare, and only when you press Start.
- **Safe updates.** An update is installed only after your click, and only when its signature is right.

More in the [security guide](docs/security.md).

## Questions

#### Why does my browser warn me?

The connection is encrypted with a certificate your PC made for itself, so no company vouches for it. Continue only when
you have just scanned the code from your own PC. You see the warning once for each device.

#### Windows warns me before the installer runs

The installer is not signed with a paid certificate, so Windows does not know its publisher. Get it only from the
[releases page](https://github.com/Caneroma/DrawerDeck/releases). Every release lists the checksums of its files.

#### Do I need an app on my phone?

No. It is a web page that comes from your PC. Any phone or tablet will do, also an old one, as long as its
browser is up to date.

#### My phone cannot reach the PC

Check that both are on the same network, and not on a guest Wi-Fi. If your PC has a firewall, allow DrawerDeck (port
47653). The [troubleshooting notes](docs/setup.md#7-troubleshooting) go through the rest.

#### The touchpad does nothing on Linux

Linux asks for your permission once. Press **Allow** in DrawerDeck's window and type your password.

#### Does every button work on every PC?

Nearly. A few depend on what the system offers. The setup guide has [the list](docs/setup.md#what-works-where). Buttons
that work in one program only are marked **Experimental**: they may not work in all programs.

#### What happens when I close the window?

With **Keep running** on, DrawerDeck goes on in the background and your phone stays connected. **Quit** really ends it.

## Learn more

| | |
|---|---|
| [DrawerDeck website](https://pecularity.com/apps/drawerdeck) | The DrawerDeck website, pictures and downloads |
| [Old tablet as stream deck](https://pecularity.com/apps/drawerdeck/old-tablet-as-stream-deck) | Which old tablets and phones work, and how to keep the screen on |
| [Stream deck alternative on Linux](https://pecularity.com/apps/drawerdeck/stream-deck-alternative-linux) | DrawerDeck on Linux |
| [Control OBS from your phone](https://pecularity.com/apps/drawerdeck/control-obs-from-phone) | OBS scenes and recording from the phone |
| [Claude Code on your phone](https://pecularity.com/apps/drawerdeck/claude-code-on-your-phone) | Answering Claude Code from the phone |
| [Setup guide](docs/setup.md) | Installing, connecting, AI limits, troubleshooting |
| [Security](docs/security.md) | What is protected, how, and where the limits are |
| [Compatibility](docs/compatibility.md) | Systems and browsers |
| [Changelog](CHANGELOG.md) | What is new |
| [Development](docs/development.md) | Architecture, tests, decisions |
| [Protocol](docs/protocol.md) | How phone and PC talk |

## Build it yourself

You need Rust 1.100.1, Node 22 for the web tests, and Docker for the Linux packages.

```bash
git clone https://github.com/Caneroma/DrawerDeck.git
cd DrawerDeck
./scripts/check.sh                        # format, lint and all tests
./scripts/build-desktop.sh --no-smoke     # the files for Linux and Windows, in dist/

# or try it with made-up data, in the browser of this PC
cargo run -p deck-host -- --dev --data-dir .deck-dev --bind 127.0.0.1:47653
```

Found a bug, or missing something? [Open an issue](https://github.com/Caneroma/DrawerDeck/issues). Before you change
code, read the [development guide](docs/development.md). Please report security problems [privately](SECURITY.md).

## Support

DrawerDeck is free and made in spare time. If you like it, a star helps others find it, and a
[coffee](https://ko-fi.com/rijhanbhatia) helps it grow.

## License

The code is available under the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you prefer.
Fonts, artwork and libraries keep their own terms: see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). The name
DrawerDeck and its logo are not covered by these licenses.
Logos and names belong to their owners. DrawerDeck is not connected with them.
