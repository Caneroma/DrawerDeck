#!/usr/bin/env python3
"""Fake MPRIS media player for the Linux media backend check.

It exports org.mpris.MediaPlayer2 and org.mpris.MediaPlayer2.Player on the
session bus named by DBUS_SESSION_BUS_ADDRESS, with three tracks, a position
that advances while playing, and the methods and properties the Deck backend
uses. Every method call is printed, so the probe output shows what arrived.

Run only inside the container made by run-mpris-check.sh, with dbus-run-session.
Requires python3-dbus-next (Debian 12). It never talks to a real player.
"""

import argparse
import asyncio
import struct
import time
import zlib

from dbus_next import BusType, Variant
from dbus_next.aio import MessageBus
from dbus_next.constants import PropertyAccess
from dbus_next.service import ServiceInterface, dbus_property, method

OBJECT_PATH = "/org/mpris/MediaPlayer2"
TRACKS = [
    {
        "id": "/org/deck/fake/track/1",
        "title": "Fake Track One",
        "artist": ["Fake Artist"],
        "album": "Fake Album",
        "length_us": 215_000_000,
    },
    {
        "id": "/org/deck/fake/track/2",
        "title": "Fake Track Two",
        "artist": ["Fake Artist", "Second Fake"],
        "album": "Fake Album",
        "length_us": 187_000_000,
    },
    {
        "id": "/org/deck/fake/track/3",
        "title": "Fake Track Three",
        "artist": [],
        "album": "",
        "length_us": 242_000_000,
    },
]


def write_cover(path):
    """Write a small solid PNG so the artwork URL points at a real file."""
    width = height = 16
    rows = b"".join(b"\x00" + b"\x3b\x82\xf6" * width for _ in range(height))

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    png += chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")
    with open(path, "wb") as handle:
        handle.write(png)


class PlaybackState:
    def __init__(self):
        self.track = 0
        self.status = "Playing"
        self.base_us = 42_000_000
        self.anchor = time.monotonic()
        self.loop = "None"
        self.shuffle = False

    def length_us(self):
        return TRACKS[self.track]["length_us"]

    def position_us(self):
        elapsed = 0.0
        if self.status == "Playing":
            elapsed = (time.monotonic() - self.anchor) * 1_000_000
        return int(min(self.base_us + elapsed, self.length_us()))

    def set_status(self, status):
        self.base_us = self.position_us()
        self.anchor = time.monotonic()
        self.status = status

    def jump(self, position_us):
        self.base_us = max(0, min(int(position_us), self.length_us()))
        self.anchor = time.monotonic()

    def change_track(self, index):
        self.track = index % len(TRACKS)
        self.base_us = 0
        self.anchor = time.monotonic()


def log_call(name, *args):
    print(f"fake-player: call {name} {list(args)}", flush=True)


class RootInterface(ServiceInterface):
    def __init__(self):
        super().__init__("org.mpris.MediaPlayer2")

    @dbus_property(access=PropertyAccess.READ)
    def Identity(self) -> "s":
        return "Deck Fake Player"

    @dbus_property(access=PropertyAccess.READ)
    def CanQuit(self) -> "b":
        return False

    @dbus_property(access=PropertyAccess.READ)
    def CanRaise(self) -> "b":
        return False

    @dbus_property(access=PropertyAccess.READ)
    def HasTrackList(self) -> "b":
        return False


class PlayerInterface(ServiceInterface):
    def __init__(self, state, cover_url):
        super().__init__("org.mpris.MediaPlayer2.Player")
        self.state = state
        self.cover_url = cover_url

    @dbus_property(access=PropertyAccess.READ)
    def PlaybackStatus(self) -> "s":
        return self.state.status

    @dbus_property(access=PropertyAccess.READ)
    def Metadata(self) -> "a{sv}":
        track = TRACKS[self.state.track]
        metadata = {
            "mpris:trackid": Variant("o", track["id"]),
            "mpris:length": Variant("x", track["length_us"]),
            "xesam:title": Variant("s", track["title"]),
            "xesam:artist": Variant("as", track["artist"]),
            "xesam:album": Variant("s", track["album"]),
        }
        if self.cover_url:
            metadata["mpris:artUrl"] = Variant("s", self.cover_url)
        return metadata

    @dbus_property(access=PropertyAccess.READ)
    def Position(self) -> "x":
        return self.state.position_us()

    @dbus_property()
    def LoopStatus(self) -> "s":
        return self.state.loop

    @LoopStatus.setter
    def LoopStatus(self, value: "s"):
        log_call("Set LoopStatus", value)
        self.state.loop = value

    @dbus_property()
    def Shuffle(self) -> "b":
        return self.state.shuffle

    @Shuffle.setter
    def Shuffle(self, value: "b"):
        log_call("Set Shuffle", value)
        self.state.shuffle = value

    @dbus_property(access=PropertyAccess.READ)
    def CanControl(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def CanPlay(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def CanPause(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def CanSeek(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def CanGoNext(self) -> "b":
        return True

    @dbus_property(access=PropertyAccess.READ)
    def CanGoPrevious(self) -> "b":
        return True

    @method()
    def Play(self):
        log_call("Play")
        self.state.set_status("Playing")

    @method()
    def Pause(self):
        log_call("Pause")
        self.state.set_status("Paused")

    @method()
    def PlayPause(self):
        log_call("PlayPause")
        next_status = "Paused" if self.state.status == "Playing" else "Playing"
        self.state.set_status(next_status)

    @method()
    def Stop(self):
        log_call("Stop")
        self.state.set_status("Stopped")
        self.state.jump(0)

    @method()
    def Next(self):
        log_call("Next")
        self.state.change_track(self.state.track + 1)

    @method()
    def Previous(self):
        log_call("Previous")
        self.state.change_track(self.state.track - 1)

    @method()
    def Seek(self, offset: "x"):
        log_call("Seek", offset)
        self.state.jump(self.state.position_us() + offset)

    @method()
    def SetPosition(self, track_id: "o", position: "x"):
        log_call("SetPosition", track_id, position)
        if track_id == TRACKS[self.state.track]["id"]:
            self.state.jump(position)


async def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bus-name", default="org.mpris.MediaPlayer2.deckfake.instance1")
    parser.add_argument("--ready-file", required=True)
    parser.add_argument("--cover", default="/tmp/deck-fake-cover.png")
    args = parser.parse_args()

    write_cover(args.cover)
    state = PlaybackState()
    bus = await MessageBus(bus_type=BusType.SESSION).connect()
    bus.export(OBJECT_PATH, RootInterface())
    bus.export(OBJECT_PATH, PlayerInterface(state, "file://" + args.cover))
    await bus.request_name(args.bus_name)
    print(f"fake-player: serving {args.bus_name}", flush=True)
    with open(args.ready_file, "w", encoding="utf-8") as handle:
        handle.write("ready\n")
    await asyncio.get_running_loop().create_future()


if __name__ == "__main__":
    asyncio.run(main())
