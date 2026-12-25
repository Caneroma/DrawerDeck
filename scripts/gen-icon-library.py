#!/usr/bin/env python3
"""Writes packaging/icons/phosphor-2.1.1.json: the picture library of DrawerDeck.

The pictures are Phosphor Icons 2.1.1 (MIT, packaging/icons/LICENSE-phosphor.txt).
The source is a checkout or unpacked copy of https://github.com/phosphor-icons/core
at version 2.1.1. This script reads, from that source directory:

    assets/fill/<name>-fill.svg    the filled picture of each name
    assets/regular/<name>.svg      the outline version of each name
    src/icons.ts, src/types.ts     the categories and the search words of each name

Two sets already in the repository win over the source, so that every picture
the app draws today keeps its drawing: web/public/js/look/icons.js (the phone's
pictures) and packaging/icons/page-pictures.txt (the pictures the PC window
draws). Where they disagree with the source, they are the ones kept.

Only `<svg>` files whose only content is `<path d="...">` elements are accepted.
Anything else in a downloaded file stops the script with an error.

    python3 scripts/gen-icon-library.py SOURCE_DIR          write the data file
    python3 scripts/gen-icon-library.py SOURCE_DIR --check  exit 1 if it is out of date

Then run scripts/gen-icon-font.py, which makes the font and the Rust table.
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIBRARY_PATH = ROOT / "packaging" / "icons" / "phosphor-2.1.1.json"
WEB_SET = ROOT / "web" / "public" / "js" / "look" / "icons.js"
PAGE_SET = ROOT / "packaging" / "icons" / "page-pictures.txt"
VERSION = "2.1.1"

# The only characters path data may use: commands, numbers, separators.
PATH_DATA = re.compile(r"[MmLlHhVvCcSsQqTtAaZz0-9.,+\- eE]+")
NAME = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
WORD = re.compile(r"[^\"\\\x00-\x1f]+")  # any text but quotes, backslashes and control characters
SVG_OPEN = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="currentColor">'
SVG_BODY = re.compile(r'((?:<path d="[^"<>&\'\\]*"/>)+)')
PATH_ELEMENT = re.compile(r'<path d="([^"]*)"/>')
WEB_LINE = re.compile(r"^  '([^']+)': '([^']*)',$", re.MULTILINE)
PAGE_LINE = re.compile(r'^"([^"]+)": ("(?:[^"\\]|\\.)*"),?$', re.MULTILINE)


def parse_icon_svg(text):
    """The path data of one downloaded picture. Stops at anything but `<path d>`."""
    if not text.startswith(SVG_OPEN) or not text.rstrip("\n").endswith("</svg>"):
        raise SystemExit("error: a picture is not the expected <svg> root")
    body = text.rstrip("\n")[len(SVG_OPEN):-len("</svg>")]
    if not SVG_BODY.fullmatch(body):
        raise SystemExit("error: a picture holds something other than <path d=\"...\"/>")
    paths = PATH_ELEMENT.findall(body)
    for d in paths:
        if not PATH_DATA.fullmatch(d):
            raise SystemExit("error: path data holds a character that is not path data")
    return paths


def check_name(name):
    if not NAME.fullmatch(name):
        raise SystemExit(f"error: {name!r} is not a picture name")


def check_word(word):
    if not WORD.fullmatch(word):
        raise SystemExit(f"error: {word!r} is not a search word")


def page_set_paths():
    """{key: path data list} for the phone's and the PC window's pictures, the phone's first."""
    web_text = WEB_SET.read_text(encoding="utf-8")
    page_text = PAGE_SET.read_text(encoding="utf-8")
    sets = {}
    for name, markup in WEB_LINE.findall(web_text):
        sets[name] = markup
    for name, raw in PAGE_LINE.findall(page_text):
        sets.setdefault(name, json.loads(raw))
    out = {}
    for key, markup in sets.items():
        if not re.fullmatch(r'(?:<path d="[^"<>]*"/>)+', markup):
            raise SystemExit(f"error: {key} is not path data")
        out[key] = PATH_ELEMENT.findall(markup)
    return out


def read_source(source):
    fill_dir = source / "assets" / "fill"
    regular_dir = source / "assets" / "regular"
    fills = {p.name[: -len("-fill.svg")]: p for p in fill_dir.glob("*-fill.svg")}
    regulars = {p.stem: p for p in regular_dir.glob("*.svg")}
    if set(fills) != set(regulars):
        raise SystemExit("error: the fill and regular folders hold different names")
    return fills, regulars


def read_catalog(source):
    """{name: (categories, words)} from src/icons.ts, with categories as the words the enum gives."""
    types = (source / "src" / "types.ts").read_text(encoding="utf-8")
    enum_block = types.split("export enum IconCategory {", 1)[1].split("}", 1)[0]
    category_of = dict(re.findall(r'^  (\w+) = "([^"]+)",$', enum_block, re.MULTILINE))
    catalog = {}
    text = (source / "src" / "icons.ts").read_text(encoding="utf-8")
    for block in re.split(r"^  \{$", text, flags=re.MULTILINE)[1:]:
        name = re.search(r'^    name: "([^"]+)",$', block, re.MULTILINE).group(1)
        cats = re.search(r"^    categories: \[(.*?)\],$", block, re.MULTILINE | re.DOTALL).group(1)
        tags = re.search(r"^    tags: \[(.*?)\],$", block, re.MULTILINE | re.DOTALL).group(1)
        categories = [category_of[c.split(".")[-1]] for c in re.findall(r"IconCategory\.(\w+)", cats)]
        words = [w for w in re.findall(r'"([^"]*)"', tags) if not w.startswith("*")]  # "*new*" and "*updated*" are markers
        catalog[name] = (categories, words)
    return catalog


def build(source):
    fills, regulars = read_source(source)
    page = page_set_paths()
    catalog = read_catalog(source)
    names = sorted(fills)
    for key in page:
        base = key[:-2] if key.endswith(":o") else key
        if base not in fills:
            raise SystemExit(f"error: the page set draws {key}, which the library does not have")
    icons = []
    for name in names:
        check_name(name)
        fill_text = fills[name].read_text(encoding="utf-8")
        outline_text = regulars[name].read_text(encoding="utf-8")
        fill = page.get(name) or parse_icon_svg(fill_text)
        outline = page.get(name + ":o") or parse_icon_svg(outline_text)
        categories, words = catalog.get(name, ([], []))
        for word in categories + words:
            check_word(word)
        icons.append([name, fill, outline, categories, words])
    outlines_in_font = sorted(key for key in page if key.endswith(":o"))
    return {
        "version": VERSION,
        "licence": "MIT, see LICENSE-phosphor.txt beside this file",
        "outlines_in_font": outlines_in_font,
        "icons": icons,
    }


def render(data):
    lines = [
        "{",
        f'"version":{json.dumps(data["version"])},',
        f'"licence":{json.dumps(data["licence"])},',
        f'"outlines_in_font":{json.dumps(data["outlines_in_font"], separators=(",", ":"))},',
        '"icons":[',
    ]
    rows = [json.dumps(icon, ensure_ascii=False, separators=(",", ":")) for icon in data["icons"]]
    lines.append(",\n".join(rows))
    lines.append("]}")
    return "\n".join(lines) + "\n"


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    if len(args) != 1:
        print(__doc__)
        return 2
    source = pathlib.Path(args[0]).resolve()
    text = render(build(source))
    if "--check" in argv:
        if not LIBRARY_PATH.exists() or LIBRARY_PATH.read_text(encoding="utf-8") != text:
            print("out of date, run scripts/gen-icon-library.py SOURCE_DIR")
            return 1
        print("up to date")
        return 0
    LIBRARY_PATH.parent.mkdir(parents=True, exist_ok=True)
    LIBRARY_PATH.write_text(text, encoding="utf-8")
    print(f"wrote {len(json.loads(text)['icons'])} pictures to {LIBRARY_PATH.relative_to(ROOT)} ({len(text)} bytes)")
    return 0


def read_library(path=LIBRARY_PATH):
    """The data file as a dict: version, outlines_in_font and the icons, each
    [name, fill paths, outline paths, categories, words]."""
    data = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
    data["icons"] = [dict(zip(("name", "fill", "outline", "categories", "words"), row))
                     for row in data["icons"]]
    return data


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
