#!/usr/bin/env python3
"""Builds the table of time zones the calendar reads without a VTIMEZONE block.

The zones come from the system's tz database (/usr/share/zoneinfo, read with Python's
zoneinfo). Every IANA name is in the table, links too. For each zone: the offset in
force at 1 January 2025, and every change of the offset up to 31 December 2045, as
UTC seconds and the offset after the change. Zones with the same list share it.
Windows' names of the usual zones are added by hand (WINDOWS below), each pointing
to the IANA zone it means.

Writes crates/host/src/connections/calendar/zones.txt:

    # tzdata <version>             the first line: the tz database version
    L <id> <before> <at>:<to> ...  one rule list: offset before, then each change
    N <name> <id>                  one name (lower case), sorted, to its list

    python3 scripts/gen-zones.py           write the file
    python3 scripts/gen-zones.py --check   exit 1 if the file is out of date
"""

import datetime
import pathlib
import sys
import zoneinfo

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT_PATH = ROOT / "crates/host/src/connections/calendar/zones.txt"
ZONEINFO = pathlib.Path("/usr/share/zoneinfo")
UTC = datetime.timezone.utc
FIRST = int(datetime.datetime(2025, 1, 1, tzinfo=UTC).timestamp())
LAST = int(datetime.datetime(2046, 1, 1, tzinfo=UTC).timestamp())
# Samples this far apart find each change; a change is then found to the second.
STEP = 12 * 3600
MAX_BYTES = 150 * 1024
# Not zones of their own: copies of others, and the tables that sit beside them.
SKIP_DIRS = {"posix", "right"}
SKIP_NAMES = {"Factory", "localtime", "posixrules"}

# Windows' names of the usual zones, as Windows writes them in a calendar file.
WINDOWS = {
    "Dateline Standard Time": "Etc/GMT+12",
    "UTC-11": "Etc/GMT+11",
    "Hawaiian Standard Time": "Pacific/Honolulu",
    "Alaskan Standard Time": "America/Anchorage",
    "Pacific Standard Time": "America/Los_Angeles",
    "Pacific Standard Time (Mexico)": "America/Tijuana",
    "US Mountain Standard Time": "America/Phoenix",
    "Mountain Standard Time": "America/Denver",
    "Mountain Standard Time (Mexico)": "America/Chihuahua",
    "Central Standard Time": "America/Chicago",
    "Central America Standard Time": "America/Guatemala",
    "Canada Central Standard Time": "America/Regina",
    "Mexico Standard Time": "America/Mexico_City",
    "Eastern Standard Time": "America/New_York",
    "US Eastern Standard Time": "America/Indianapolis",
    "SA Pacific Standard Time": "America/Bogota",
    "Venezuela Standard Time": "America/Caracas",
    "Atlantic Standard Time": "America/Halifax",
    "SA Western Standard Time": "America/La_Paz",
    "Paraguay Standard Time": "America/Asuncion",
    "Pacific SA Standard Time": "America/Santiago",
    "Newfoundland Standard Time": "America/St_Johns",
    "E. South America Standard Time": "America/Sao_Paulo",
    "Argentina Standard Time": "America/Buenos_Aires",
    "SA Eastern Standard Time": "America/Cayenne",
    "Greenland Standard Time": "America/Godthab",
    "Azores Standard Time": "Atlantic/Azores",
    "Cape Verde Standard Time": "Atlantic/Cape_Verde",
    "UTC": "Etc/UTC",
    "GMT Standard Time": "Europe/London",
    "Greenwich Standard Time": "Atlantic/Reykjavik",
    "W. Europe Standard Time": "Europe/Berlin",
    "Central Europe Standard Time": "Europe/Budapest",
    "Romance Standard Time": "Europe/Paris",
    "Central European Standard Time": "Europe/Warsaw",
    "W. Central Africa Standard Time": "Africa/Lagos",
    "Namibia Standard Time": "Africa/Windhoek",
    "GTB Standard Time": "Europe/Bucharest",
    "Middle East Standard Time": "Asia/Beirut",
    "Egypt Standard Time": "Africa/Cairo",
    "South Africa Standard Time": "Africa/Johannesburg",
    "FLE Standard Time": "Europe/Kyiv",
    "Israel Standard Time": "Asia/Jerusalem",
    "E. Europe Standard Time": "Europe/Chisinau",
    "Turkey Standard Time": "Europe/Istanbul",
    "Libya Standard Time": "Africa/Tripoli",
    "Jordan Standard Time": "Asia/Amman",
    "Arabic Standard Time": "Asia/Baghdad",
    "Kaliningrad Standard Time": "Europe/Kaliningrad",
    "Arab Standard Time": "Asia/Riyadh",
    "Russian Standard Time": "Europe/Moscow",
    "E. Africa Standard Time": "Africa/Nairobi",
    "Iran Standard Time": "Asia/Tehran",
    "Arabian Standard Time": "Asia/Dubai",
    "Azerbaijan Standard Time": "Asia/Baku",
    "Georgian Standard Time": "Asia/Tbilisi",
    "Caucasus Standard Time": "Asia/Yerevan",
    "Afghanistan Standard Time": "Asia/Kabul",
    "West Asia Standard Time": "Asia/Tashkent",
    "Pakistan Standard Time": "Asia/Karachi",
    "India Standard Time": "Asia/Kolkata",
    "Sri Lanka Standard Time": "Asia/Colombo",
    "Nepal Standard Time": "Asia/Kathmandu",
    "Central Asia Standard Time": "Asia/Dhaka",
    "Myanmar Standard Time": "Asia/Yangon",
    "SE Asia Standard Time": "Asia/Bangkok",
    "North Asia Standard Time": "Asia/Krasnoyarsk",
    "China Standard Time": "Asia/Shanghai",
    "Singapore Standard Time": "Asia/Singapore",
    "W. Australia Standard Time": "Australia/Perth",
    "Taipei Standard Time": "Asia/Taipei",
    "Tokyo Standard Time": "Asia/Tokyo",
    "Korea Standard Time": "Asia/Seoul",
    "Yakutsk Standard Time": "Asia/Yakutsk",
    "Cen. Australia Standard Time": "Australia/Adelaide",
    "AUS Central Standard Time": "Australia/Darwin",
    "E. Australia Standard Time": "Australia/Brisbane",
    "AUS Eastern Standard Time": "Australia/Sydney",
    "West Pacific Standard Time": "Pacific/Port_Moresby",
    "Tasmania Standard Time": "Australia/Hobart",
    "Vladivostok Standard Time": "Asia/Vladivostok",
    "Central Pacific Standard Time": "Pacific/Guadalcanal",
    "New Zealand Standard Time": "Pacific/Auckland",
    "Fiji Standard Time": "Pacific/Fiji",
    "Tonga Standard Time": "Pacific/Tongatapu",
    "Samoa Standard Time": "Pacific/Apia",
    "Line Islands Standard Time": "Pacific/Kiritimati",
}


def version():
    """The tz database version, from the first line of tzdata.zi."""
    try:
        first = (ZONEINFO / "tzdata.zi").read_text(encoding="ascii").splitlines()[0]
    except (OSError, IndexError, UnicodeDecodeError):
        return "unknown"
    return first.removeprefix("# version ").strip() or "unknown"


def zone_names():
    """Every IANA zone name the system holds, as its path below the zone folder."""
    found = {}
    for path in sorted(ZONEINFO.rglob("*")):
        if not path.is_file():
            continue
        name = path.relative_to(ZONEINFO).as_posix()
        if name.split("/")[0] in SKIP_DIRS or name in SKIP_NAMES:
            continue
        try:
            zone = zoneinfo.ZoneInfo(name)
        except (ValueError, OSError, zoneinfo.ZoneInfoNotFoundError):
            continue
        key = name.lower()
        if key in found:
            raise SystemExit(f"error: two zones have the name {key}")
        found[key] = (name, zone)
    return found


def offset_at(zone, at):
    """The offset from UTC in seconds at a moment (UTC seconds)."""
    moment = datetime.datetime.fromtimestamp(at, tz=zone)
    return int(moment.utcoffset().total_seconds())


def rules(zone):
    """The offset before FIRST and each change in [FIRST, LAST) as (moment, offset)."""
    before = offset_at(zone, FIRST)
    changes = []
    cur = before
    at = FIRST
    while at < LAST:
        step = min(at + STEP, LAST)
        if offset_at(zone, step) == cur:
            at = step
            continue
        # The offset is `cur` at `at` and not at `step`: bisect to the first second that differs.
        lo, hi = at, step
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if offset_at(zone, mid) == cur:
                lo = mid
            else:
                hi = mid
        cur = offset_at(zone, hi)
        changes.append((hi, cur))
        at = hi
    return before, tuple(changes)


def build():
    found = zone_names()
    lists = {}
    list_of = {}
    for key, (name, zone) in found.items():
        rule = rules(zone)
        if rule not in lists:
            lists[rule] = len(lists)
        list_of[key] = lists[rule]
    for win, iana in WINDOWS.items():
        target = iana.lower()
        if target not in list_of:
            raise SystemExit(f"error: {win} names {iana}, which the system does not hold")
        list_of[win.lower()] = list_of[target]
    ids = {number: rule for rule, number in lists.items()}
    lines = [f"# tzdata {version()}"]
    lines.append("# Offsets of the zones 2025 to 2045 (UTC seconds; offset after each change).")
    for number in sorted(ids):
        before, changes = ids[number]
        parts = [f"L {number} {before}"] + [f"{at}:{to}" for at, to in changes]
        lines.append(" ".join(parts))
    for key in sorted(list_of):
        lines.append(f"N {key} {list_of[key]}")
    text = "\n".join(lines) + "\n"
    if len(text.encode("utf-8")) > MAX_BYTES:
        raise SystemExit("error: the table is over 150 KB")
    return text


def main(argv):
    body = build().encode("utf-8")
    if "--check" in argv:
        if not OUT_PATH.exists() or OUT_PATH.read_bytes() != body:
            print("out of date, run scripts/gen-zones.py")
            return 1
        print(f"up to date: {OUT_PATH.relative_to(ROOT)}")
        return 0
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_bytes(body)
    print(f"wrote {OUT_PATH.relative_to(ROOT)} ({len(body)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
