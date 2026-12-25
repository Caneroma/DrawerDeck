#!/usr/bin/env python3
"""A pretended tray for the icon check, which drives the running app.

It owns org.kde.StatusNotifierWatcher and org.freedesktop.Notifications on the
session bus named by DBUS_SESSION_BUS_ADDRESS, starts the app, reads the icon
and its menu as a panel does, clicks in the menu, takes the tray away and brings
it back, and checks each time whether a window is on the screen.

Run only inside the container made by run-tray-check.sh, with dbus-run-session.
Requires python3-dbus-next (Debian 12), xdotool and wmctrl.
"""

import asyncio
import os
import subprocess
import sys
import time

from dbus_next import BusType, Message, MessageType, Variant
from dbus_next.aio import MessageBus
from dbus_next.constants import PropertyAccess
from dbus_next.service import ServiceInterface, dbus_property, method, signal

APP = "/check/deck-desktop"
DATA = "/tmp/data"
RUN = [APP, "--dev", "--data-dir", DATA, "--bind", "127.0.0.1:47831"]
APP_NAME = "io.github.caneroma.DrawerDeck"
WATCHER = "org.kde.StatusNotifierWatcher"
MENU = "com.canonical.dbusmenu"

failures = []


def check(what, ok, detail=""):
    print(f"{'ok  ' if ok else 'FAIL'} {what}" + (f"  [{detail}]" if detail else ""), flush=True)
    if not ok:
        failures.append(what)


class Watcher(ServiceInterface):
    def __init__(self):
        super().__init__(WATCHER)
        self.items = []

    @method()
    def RegisterStatusNotifierItem(self, service: "s"):
        self.items.append(service)

    @dbus_property(access=PropertyAccess.READ)
    def IsStatusNotifierHostRegistered(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def RegisteredStatusNotifierItems(self) -> "as":
        return self.items

    @signal()
    def StatusNotifierHostRegistered(self):
        pass


class Notifications(ServiceInterface):
    def __init__(self):
        super().__init__("org.freedesktop.Notifications")
        self.shown = []

    @method()
    def Notify(self, app: "s", replaces: "u", icon: "s", summary: "s", body: "s",
               actions: "as", hints: "a{sv}", timeout: "i") -> "u":
        self.shown.append((app, summary, body))
        return len(self.shown)


async def panel():
    """A tray as a panel that has just started: a connection of its own."""
    bus = await MessageBus(bus_type=BusType.SESSION).connect()
    watcher = Watcher()
    bus.export("/StatusNotifierWatcher", watcher)
    await bus.request_name(WATCHER)
    return bus, watcher


async def until(test, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if test():
            return True
        await asyncio.sleep(0.1)
    return bool(test())


def windows():
    found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^DrawerDeck$"],
                           capture_output=True, text=True)
    return len(found.stdout.split())


async def call(bus, destination, path, interface, member, signature="", body=()):
    reply = await asyncio.wait_for(bus.call(Message(
        destination=destination, path=path, interface=interface, member=member,
        signature=signature, body=list(body))), 5)
    if reply.message_type == MessageType.ERROR:
        raise RuntimeError(f"{member}: {reply.error_name} {reply.body}")
    return reply.body


async def properties(bus, item, path, interface):
    (values,) = await call(bus, item, path, "org.freedesktop.DBus.Properties", "GetAll",
                           "s", [interface])
    return {name: value.value for name, value in values.items()}


async def menu(bus, item):
    """The menu's rows as (id, words or "line", can be clicked)."""
    _, (_, _, children) = await call(bus, item, "/MenuBar", MENU, "GetLayout", "iias", [0, -1, []])
    rows = []
    for child in children:
        number, values, _ = child.value
        values = {name: value.value for name, value in values.items()}
        words = "line" if values.get("type") == "separator" else values.get("label")
        rows.append((number, words, values.get("enabled", True)))
    return rows


async def click(bus, item, words):
    number = next(n for n, label, _ in await menu(bus, item) if label == words)
    await call(bus, item, "/MenuBar", MENU, "Event", "isvu",
               [number, "clicked", Variant("i", 0), 0])


def close_window():
    subprocess.run(["wmctrl", "-c", "DrawerDeck"], check=True)


async def main():
    client = await MessageBus(bus_type=BusType.SESSION).connect()
    messages = await MessageBus(bus_type=BusType.SESSION).connect()
    told = Notifications()
    messages.export("/org/freedesktop/Notifications", told)
    await messages.request_name("org.freedesktop.Notifications")
    tray, watcher = await panel()
    log = open("/tmp/app.log", "w")

    app = subprocess.Popen(RUN + ["--minimized"], stdout=log, stderr=log)
    check("a start with the PC registers the icon", await until(lambda: watcher.items, 15))
    item = watcher.items[0]
    await asyncio.sleep(2)
    check("and shows no window", windows() == 0 and app.poll() is None)

    icon = await properties(client, item, "/StatusNotifierItem", "org.kde.StatusNotifierItem")
    sizes = [(width, height) for width, height, data in icon["IconPixmap"]
             if len(data) == width * height * 4]
    check("the icon has pictures from 22 to 64 px", sizes == [(n, n) for n in (22, 24, 32, 48, 64)], sizes)
    check("its tooltip is DrawerDeck", icon["ToolTip"][2] == "DrawerDeck", icon["ToolTip"][2])
    check("a click activates it and its menu is apart",
          icon["ItemIsMenu"] is False and icon["Menu"] == "/MenuBar")
    rows = await menu(client, item)
    check("the menu lists the count, a line, Open and Quit",
          [(words, on) for _, words, on in rows] == [
              ("No device connected", False), ("line", True),
              ("Open DrawerDeck", True), ("Quit", True)], rows)

    await click(client, item, "Open DrawerDeck")
    check("Open DrawerDeck opens the window", await until(lambda: windows() == 1, 10))
    await asyncio.sleep(1.5)
    close_window()
    check("the X takes the window away", await until(lambda: windows() == 0, 5))
    check("and the app goes on", app.poll() is None)
    check("the system says once that it still runs",
          await until(lambda: told.shown, 5)
          and told.shown[0][1:] == ("DrawerDeck is still running", "You find it beside the clock."),
          told.shown)

    await call(client, item, "/StatusNotifierItem", "org.kde.StatusNotifierItem", "Activate", "ii", [0, 0])
    check("a click on the icon opens the window", await until(lambda: windows() == 1, 10))
    await asyncio.sleep(1.5)
    close_window()
    await until(lambda: windows() == 0, 5)
    check("the second X says nothing", len(told.shown) == 1, len(told.shown))

    second = await asyncio.to_thread(subprocess.run, RUN, capture_output=True, timeout=10)
    check("a second start ends quietly",
          second.returncode == 0 and not second.stdout and not second.stderr, second.returncode)
    check("and opens the window of the first", await until(lambda: windows() == 1, 10))
    await asyncio.sleep(1.5)
    close_window()
    await until(lambda: windows() == 0, 5)

    tray.disconnect()
    await asyncio.sleep(3)
    check("a tray that is away for a moment opens no window", windows() == 0)
    tray, watcher = await panel()
    check("the icon registers again with the new tray", await until(lambda: watcher.items, 5))
    await asyncio.sleep(1)
    check("still without a window", windows() == 0)

    gone = time.monotonic()
    tray.disconnect()
    opened = await until(lambda: windows() == 1, 30)
    waited = time.monotonic() - gone
    check("a tray that is gone for good brings the window back after 20 s",
          opened and 19 < waited < 25, f"{waited:.1f} s")
    tray, watcher = await panel()
    check("and the icon registers when a tray comes", await until(lambda: watcher.items, 5))
    item = watcher.items[0]

    start = time.monotonic()
    await click(client, item, "Quit")
    ended = await until(lambda: app.poll() is not None, 5)
    took = time.monotonic() - start
    check("Quit in the menu ends the app within 2 s", ended and took < 2 and app.returncode == 0,
          f"{took:.2f} s, exit {app.returncode}")

    log.close()
    if app.poll() is None:
        app.kill()
    if failures:
        print(f"{len(failures)} check(s) failed", flush=True)
        print(open("/tmp/app.log").read()[-3000:], flush=True)
        sys.exit(1)
    print("all checks passed", flush=True)


if __name__ == "__main__":
    os.environ.setdefault("LIBGL_ALWAYS_SOFTWARE", "1")
    asyncio.run(main())
