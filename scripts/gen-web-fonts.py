#!/usr/bin/env python3
"""Convert the bundled static font instances to WOFF for the web client.

Reads packaging/fonts/static/*.ttf and writes web/public/fonts/*.woff (zlib
compression, which every browser reads), plus the OFL licence texts beside them.
WOFF2 is not written: it needs brotli, which the tooling does not depend on.

Usage: python3 -I scripts/gen-web-fonts.py
"""

import pathlib
import shutil
import sys

from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "packaging" / "fonts"
TARGET = ROOT / "web" / "public" / "fonts"

# The weights the web client uses: Funnel Sans 400/500/600, Funnel Display 500/600,
# Martian Mono 400/500.
FACES = [
    "funnel-sans-400",
    "funnel-sans-500",
    "funnel-sans-600",
    "funnel-display-500",
    "funnel-display-600",
    "martian-mono-400",
    "martian-mono-500",
]

LICENCES = ["OFL-funnelsans.txt", "OFL-funneldisplay.txt", "OFL-martianmono.txt"]


def convert(name: str) -> None:
    source = SOURCE / "static" / f"{name}.ttf"
    font = TTFont(str(source))
    font.flavor = "woff"
    font.save(str(TARGET / f"{name}.woff"))


def main() -> int:
    TARGET.mkdir(parents=True, exist_ok=True)
    for name in FACES:
        convert(name)
    for licence in LICENCES:
        shutil.copyfile(SOURCE / licence, TARGET / licence)
    print(f"wrote {len(FACES)} WOFF files to {TARGET.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
