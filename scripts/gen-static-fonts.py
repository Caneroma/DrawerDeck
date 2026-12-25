#!/usr/bin/env python3
"""Generates the static font instances the desktop window embeds.

egui cannot select variation axes, so a variable font always renders at its
default instance (weight 300 for Funnel and Rubik). This script pins the weight
axis of each variable font and writes one static TTF per weight to
packaging/fonts/static/<name>-<weight>.ttf:

    funnel-sans-v3-latin.ttf     wght 400, 500, 600   (family "Funnel Sans")
    funnel-display-v3-latin.ttf  wght 500, 600        (family "Funnel Display")
    martian-mono-v6-latin.ttf    wght 400, 500        (family "Martian Mono")
    web/public/fonts/rubik.woff2 wght 400, 500        (family "Rubik")

The Rubik source is the variable font the web client loads, so the static
instances keep every glyph of it. Reading the WOFF2 needs the brotli module.

Martian Mono has no wdth axis, so only wght is pinned there. The variation
tables are dropped and the name records are rewritten for each instance. The
output is deterministic: the timestamps are not recalculated, so re-running the
script rewrites identical bytes. The variable originals stay in place because
the desktop window uses them.

The script also checks that every static instance covers printable ASCII plus
the symbols the window uses (middle dot, degree sign, ellipsis, multiplication
sign), and that it keeps every character of its variable source. It exits
non-zero if one of those checks fails.

    python3 scripts/gen-static-fonts.py           write the static instances
    python3 scripts/gen-static-fonts.py --check   exit 1 if any file is out of date
"""

import io
import os
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
FONTS_DIR = os.path.join(ROOT, "packaging", "fonts")
WEB_FONTS_DIR = os.path.join(ROOT, "web", "public", "fonts")
STATIC_DIR = os.path.join(FONTS_DIR, "static")

# (variable source path, output stem, family name, [(weight, style name), ...])
JOBS = [
    (os.path.join(FONTS_DIR, "funnel-sans-v3-latin.ttf"), "funnel-sans", "Funnel Sans",
     [(400, "Regular"), (500, "Medium"), (600, "SemiBold")]),
    (os.path.join(FONTS_DIR, "funnel-display-v3-latin.ttf"), "funnel-display", "Funnel Display",
     [(500, "Medium"), (600, "SemiBold")]),
    (os.path.join(FONTS_DIR, "martian-mono-v6-latin.ttf"), "martian-mono", "Martian Mono",
     [(400, "Regular"), (500, "Medium")]),
    (os.path.join(WEB_FONTS_DIR, "rubik.woff2"), "rubik", "Rubik",
     [(400, "Regular"), (500, "Medium")]),
]

VARIATION_TABLES = ("fvar", "avar", "gvar", "cvar", "HVAR", "VVAR", "MVAR", "STAT")
# Name IDs 16 and 17 hold the typographic family and style, 25 the variations
# PostScript prefix. They are rewritten or removed for each static instance.
TYPOGRAPHIC_FAMILY = 16
TYPOGRAPHIC_STYLE = 17
VARIATIONS_PREFIX = 25

REQUIRED = [chr(code) for code in range(0x20, 0x7F)] + ["·", "°", "…", "×"]
# The first four bytes of a TrueType (sfnt 1.0) file.
TRUETYPE_TAG = b"\x00\x01\x00\x00"


def set_names(font, family, style, weight):
    names = font["name"]
    for name_id in (1, 2, 3, 4, 6, TYPOGRAPHIC_FAMILY, TYPOGRAPHIC_STYLE, VARIATIONS_PREFIX):
        names.removeNames(nameID=name_id)
    full = f"{family} {style}"
    postscript = f"{family.replace(' ', '')}-{style}"
    records = {
        1: family if style == "Regular" else f"{family} {style}",
        2: "Regular",
        3: f"{postscript};static",
        4: full,
        6: postscript,
        TYPOGRAPHIC_FAMILY: family,
        TYPOGRAPHIC_STYLE: style,
    }
    for name_id, value in records.items():
        names.setName(value, name_id, 3, 1, 0x409)
        names.setName(value, name_id, 1, 0, 0)
    font["OS/2"].usWeightClass = weight


def drop_variation_tables(font):
    for tag in VARIATION_TABLES:
        if tag in font:
            del font[tag]


def static_instance(source_path, weight, family, style):
    font = TTFont(source_path, recalcTimestamp=False)
    static = instancer.instantiateVariableFont(
        font, {"wght": weight}, inplace=False
    )
    static.recalcTimestamp = False
    # A WOFF2 source would otherwise be saved as WOFF2; the desktop window needs plain TrueType.
    static.flavor = None
    drop_variation_tables(static)
    set_names(static, family, style, weight)
    return static


def missing_glyphs(font):
    cmap = font.getBestCmap()
    return [char for char in REQUIRED if ord(char) not in cmap]


def dropped_characters(source_path, font):
    """Characters the variable source maps that the static instance does not."""
    source_cmap = TTFont(source_path, recalcTimestamp=False).getBestCmap()
    static_cmap = font.getBestCmap()
    return [chr(code) for code in sorted(source_cmap) if code not in static_cmap]


def build_all():
    """Yield (output path, font, bytes, problems) for every static instance."""
    for source_path, stem, family, weights in JOBS:
        for weight, style in weights:
            font = static_instance(source_path, weight, family, style)
            buffer = io.BytesIO()
            font.save(buffer)
            problems = []
            if buffer.getvalue()[:4] != TRUETYPE_TAG:
                problems.append("is not a TrueType file")
            missing = missing_glyphs(font)
            if missing:
                problems.append("lacks required glyphs " + "".join(missing))
            dropped = dropped_characters(source_path, font)
            if dropped:
                problems.append("drops source characters " + "".join(dropped))
            out_path = os.path.join(STATIC_DIR, f"{stem}-{weight}.ttf")
            yield out_path, family, style, weight, buffer.getvalue(), problems


def main(argv):
    check = "--check" in argv
    if not check:
        os.makedirs(STATIC_DIR, exist_ok=True)
    failed = False
    for out_path, family, style, weight, data, problems in build_all():
        name = os.path.basename(out_path)
        on_disk = None
        if os.path.exists(out_path):
            with open(out_path, "rb") as handle:
                on_disk = handle.read()
        if check:
            if on_disk != data:
                print(f"{name}: out of date, run scripts/gen-static-fonts.py")
                failed = True
        else:
            with open(out_path, "wb") as handle:
                handle.write(data)
        status = "ok" if not problems else "; ".join(problems)
        print(f"{name}: {family} {style} ({weight}): {status}")
        failed = failed or bool(problems)
    if failed:
        print("error: a static instance is missing glyphs, lacks source characters, "
              "or is out of date", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
