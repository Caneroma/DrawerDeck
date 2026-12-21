#!/usr/bin/env python3
"""Generates the static font instances the desktop window embeds.

egui cannot select variation axes, so a variable font always renders at its
default instance (weight 300 for Funnel). This script pins the weight axis of
each variable font in packaging/fonts/ and writes one static TTF per weight to
packaging/fonts/static/<name>-<weight>.ttf:

    funnel-sans-v3-latin.ttf     wght 400, 500, 600   (family "Funnel Sans")
    funnel-display-v3-latin.ttf  wght 500, 600        (family "Funnel Display")
    martian-mono-v6-latin.ttf    wght 400, 500        (family "Martian Mono")

Martian Mono has no wdth axis, so only wght is pinned there. The variation
tables are dropped and the name records are rewritten for each instance. The
output is deterministic: the timestamps are not recalculated, so re-running the
script rewrites identical bytes. The variable originals stay in place because
the desktop window uses them.

The script also checks that every static instance covers printable ASCII plus
the symbols the window uses (middle dot, degree sign, ellipsis, multiplication
sign), and exits non-zero if one does not.

    python3 scripts/gen-static-fonts.py
"""

import os
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

FONTS_DIR = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "..", "packaging", "fonts"
)
STATIC_DIR = os.path.join(FONTS_DIR, "static")

# (variable source, output stem, family name, [(weight, style name), ...])
JOBS = [
    ("funnel-sans-v3-latin.ttf", "funnel-sans", "Funnel Sans",
     [(400, "Regular"), (500, "Medium"), (600, "SemiBold")]),
    ("funnel-display-v3-latin.ttf", "funnel-display", "Funnel Display",
     [(500, "Medium"), (600, "SemiBold")]),
    ("martian-mono-v6-latin.ttf", "martian-mono", "Martian Mono",
     [(400, "Regular"), (500, "Medium")]),
]

VARIATION_TABLES = ("fvar", "avar", "gvar", "cvar", "HVAR", "VVAR", "MVAR", "STAT")
# Name IDs 16 and 17 hold the typographic family and style, 25 the variations
# PostScript prefix. They are rewritten or removed for each static instance.
TYPOGRAPHIC_FAMILY = 16
TYPOGRAPHIC_STYLE = 17
VARIATIONS_PREFIX = 25

REQUIRED = [chr(code) for code in range(0x20, 0x7F)] + ["·", "°", "…", "×"]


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
    drop_variation_tables(static)
    set_names(static, family, style, weight)
    return static


def missing_glyphs(font):
    cmap = font.getBestCmap()
    return [char for char in REQUIRED if ord(char) not in cmap]


def main():
    os.makedirs(STATIC_DIR, exist_ok=True)
    failed = False
    for source, stem, family, weights in JOBS:
        source_path = os.path.join(FONTS_DIR, source)
        for weight, style in weights:
            font = static_instance(source_path, weight, family, style)
            out_path = os.path.join(STATIC_DIR, f"{stem}-{weight}.ttf")
            font.save(out_path)
            missing = missing_glyphs(font)
            status = "ok" if not missing else "MISSING " + "".join(missing)
            print(f"{os.path.basename(out_path)}: {family} {style} ({weight}): {status}")
            failed = failed or bool(missing)
    if failed:
        print("error: a static instance lacks required glyphs", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
