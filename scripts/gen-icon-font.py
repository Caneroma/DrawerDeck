#!/usr/bin/env python3
"""Builds the DrawerDeck picture font and the Rust table of its names.

The pictures are Phosphor Icons 2.1.1 (MIT), read from packaging/icons/phosphor-2.1.1.json
(made by scripts/gen-icon-library.py; the licence is packaging/icons/LICENSE-phosphor.txt).

Writes two files:

    packaging/fonts/drawerdeck-icons.ttf   one glyph per name
    crates/desktop/src/look/icons.rs       NAMES (sorted), glyph(name) and LIBRARY

The font holds every filled picture (its name is the library name) and the outline
version of each name in `outlines_in_font` (a name ending in `:o`), which the PC
window draws for a switch that is off. Names are sorted by code point. The first name
is drawn by U+E000, the next by U+E001, and so on, so the same names always give the
same characters. Each picture's 256 by 256 box fills the em square (1000 units), every
glyph has the same advance width, and the curves are converted to TrueType quadratics
with an error of at most 0.5 units. Paths keep their winding, and the font is filled
with the non-zero rule, as the SVG originals are.

LIBRARY lists every filled name with its categories and search words, in name order.

    python3 scripts/gen-icon-font.py           write both files
    python3 scripts/gen-icon-font.py --check   exit 1 if either file is out of date
"""

import datetime
import io
import json
import pathlib
import re
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path
from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIBRARY_PATH = ROOT / "packaging" / "icons" / "phosphor-2.1.1.json"
FONT_PATH = ROOT / "packaging" / "fonts" / "drawerdeck-icons.ttf"
RUST_PATH = ROOT / "crates" / "desktop" / "src" / "look" / "icons.rs"

FIRST_CODE = 0xE000
BOX = 256
UNITS = 1000
SCALE = UNITS / BOX
MAX_ERROR = 0.5
# Fixed so that the font file is the same on every run.
FONT_TIME = datetime.datetime(2026, 12, 19, tzinfo=datetime.timezone.utc)
# TrueType timestamps count seconds from 1904-01-01.
MAC_EPOCH_OFFSET = 2082844800

PATH_DATA = re.compile(r"[MmLlHhVvCcSsQqTtAaZz0-9.,+\- eE]+")
NAME = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")


def load_library(path=LIBRARY_PATH):
    """The data file, checked: version, sorted names, path data only, outlines of known names."""
    data = json.loads(path.read_text(encoding="utf-8"))
    if data.get("version") != "2.1.1":
        raise SystemExit(f"error: {path.name} is not Phosphor 2.1.1")
    icons = data["icons"]
    names = [row[0] for row in icons]
    if names != sorted(names) or len(set(names)) != len(names):
        raise SystemExit("error: the names are not sorted and unique")
    for name, fill, outline, categories, words in icons:
        if not NAME.fullmatch(name) or not fill or not outline:
            raise SystemExit(f"error: {name} has no filled or no outline picture")
        for d in fill + outline:
            if not PATH_DATA.fullmatch(d):
                raise SystemExit(f"error: {name} holds path data that is not path data")
    known = set(names)
    for key in data["outlines_in_font"]:
        if not key.endswith(":o") or key[:-2] not in known:
            raise SystemExit(f"error: {key} is not an outline of a picture")
    return data


def picture_paths(data):
    """{name: (filled paths, outline paths)} for every filled name."""
    return {row[0]: (row[1], row[2]) for row in data["icons"]}


def font_names(data):
    """Every name the font draws, sorted: all filled names and the outlines it holds."""
    return sorted([row[0] for row in data["icons"]] + list(data["outlines_in_font"]))


def glyph_char(names, name):
    """The character that draws `name`, or None when the font does not have it."""
    try:
        return chr(FIRST_CODE + names.index(name))
    except ValueError:
        return None


def glyph_for(paths):
    """Outline of one picture (a list of path data), in font units, with the box turned upright."""
    pen = TTGlyphPen(None)
    curves = Cu2QuPen(pen, MAX_ERROR, reverse_direction=False)
    # SVG y grows downwards and the em grows upwards: flip, then scale.
    upright = TransformPen(curves, (SCALE, 0, 0, -SCALE, 0, UNITS))
    for data in paths:
        parse_path(data, upright)
    return pen.glyph()


def glyph_name(code):
    return f"uni{code:04X}"


def paths_of(name, pictures):
    base = name[:-2] if name.endswith(":o") else name
    fill, outline = pictures[base]
    return outline if name.endswith(":o") else fill


def build_font(names, data):
    pictures = picture_paths(data)
    codes = [FIRST_CODE + index for index in range(len(names))]
    order = [".notdef"] + [glyph_name(code) for code in codes]
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    for code, name in zip(codes, names):
        glyphs[glyph_name(code)] = glyph_for(paths_of(name, pictures))
    builder = FontBuilder(UNITS, isTTF=True)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap({code: glyph_name(code) for code in codes})
    builder.setupGlyf(glyphs)
    metrics = {}
    for gname, glyph in glyphs.items():
        glyph.recalcBounds(None)
        left = glyph.xMin if glyph.numberOfContours else 0
        metrics[gname] = (UNITS, left)
    builder.setupHorizontalMetrics(metrics)
    builder.setupHorizontalHeader(ascent=UNITS, descent=0, lineGap=0)
    builder.setupNameTable({
        "familyName": "DrawerDeck Icons",
        "styleName": "Regular",
        "uniqueFontIdentifier": "DrawerDeckIcons-Regular",
        "fullName": "DrawerDeck Icons Regular",
        "version": "Version 1.000",
        "psName": "DrawerDeckIcons-Regular",
        "copyright": "Phosphor Icons 2.1.1, MIT licence (packaging/icons/LICENSE-phosphor.txt)",
    })
    builder.setupOS2(
        sTypoAscender=UNITS, sTypoDescender=0, sTypoLineGap=0,
        usWinAscent=UNITS, usWinDescent=0,
        fsSelection=0x40,
    )
    builder.setupPost()
    font = builder.font
    font.recalcTimestamp = False
    stamp = int((FONT_TIME.timestamp() + MAC_EPOCH_OFFSET))
    font["head"].created = stamp
    font["head"].modified = stamp
    buffer = io.BytesIO()
    font.save(buffer)
    return buffer.getvalue()


def rust_source(names, data):
    lines = [
        "// Generated by scripts/gen-icon-font.py. Do not edit.",
        "//",
        "// NAMES is sorted. NAMES[i] is drawn by the character U+E000 + i in",
        "// packaging/fonts/drawerdeck-icons.ttf.",
        "",
        "#[rustfmt::skip]",
        "/// Every name the picture font draws, sorted. A name ending in `:o` is the outline version.",
        "pub const NAMES: &[&str] = &[",
    ]
    lines += [f'    "{name}",' for name in names]
    lines += [
        "];",
        "",
        "#[rustfmt::skip]",
        "/// Every filled picture of the library, sorted by name: its name, its categories and its",
        "/// search words, each list separated by spaces.",
        "pub const LIBRARY: &[(&str, &str, &str)] = &[",
    ]
    for row in data["icons"]:
        name, categories, words = row[0], " ".join(row[3]), " ".join(row[4])
        lines.append(f'    ("{name}", "{categories}", "{words}"),')
    lines += [
        "];",
        "",
        "/// The character that draws `name` in the icon font, or `None` for an unknown name.",
        "pub fn glyph(name: &str) -> Option<char> {",
        "    let index = NAMES.binary_search(&name).ok()?;",
        "    char::from_u32(0xE000 + index as u32)",
        "}",
        "",
    ]
    return "\n".join(lines)


def check_font(data_bytes, names):
    """Read the built font back and confirm every name maps to its character."""
    font = TTFont(io.BytesIO(data_bytes))
    cmap = font.getBestCmap()
    for index, name in enumerate(names):
        code = FIRST_CODE + index
        if cmap.get(code) != glyph_name(code):
            raise SystemExit(f"error: U+{code:04X} is not mapped for {name}")
    if len(font.getGlyphOrder()) != len(names) + 1:
        raise SystemExit("error: the glyph count does not match the names")


def main(argv):
    check = "--check" in argv
    data = load_library()
    names = font_names(data)
    font_data = build_font(names, data)
    check_font(font_data, names)
    rust_text = rust_source(names, data)
    outputs = [(FONT_PATH, font_data), (RUST_PATH, rust_text.encode("utf-8"))]
    if check:
        stale = [path.name for path, body in outputs
                 if not path.exists() or path.read_bytes() != body]
        if stale:
            print("out of date, run scripts/gen-icon-font.py: " + ", ".join(stale))
            return 1
        print(f"up to date: {len(names)} names, {len(data['icons'])} library pictures")
        return 0
    for path, body in outputs:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(body)
    print(f"wrote {len(names)} glyphs to {FONT_PATH.relative_to(ROOT)} "
          f"({len(font_data)} bytes) and {RUST_PATH.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
