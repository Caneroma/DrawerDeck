#!/usr/bin/env python3
"""Generate the web colour themes from the Android palette source.

Reads android/app/src/main/java/com/rijhan/deck/ui/theme/Palettes.kt and writes:
  web/public/js/ui/palettes.js  (data for the theme picker and the contrast test)
  web/public/css/themes.css     (custom properties per theme, [data-theme=<id>])

Derived colours are computed here with the same rules as the Kotlin code:
accentLabel (moves toward the text colour until it reaches 4.5:1 on every fill)
and the alpha overlays (hairline, strong hairline, outline, scrims).

Usage:
  python3 -I scripts/gen-web-palettes.py          write both files
  python3 -I scripts/gen-web-palettes.py --check  exit 1 when a file is out of date
"""

import re
import sys
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
SOURCE = ROOT / "android/app/src/main/java/com/rijhan/deck/ui/theme/Palettes.kt"
JS_OUT = ROOT / "web/public/js/ui/palettes.js"
CSS_OUT = ROOT / "web/public/css/themes.css"

REQUIRED_COLOURS = [
    "background", "surface", "raised", "highest", "well", "text", "muted", "faint",
    "primary", "primaryDim", "onPrimary", "success", "warning", "danger", "info",
]

# Web colour key (see build_entry) -> CSS custom property name.
CSS_NAMES = {
    "bg": "--bg",
    "surface": "--surface",
    "raised": "--raised",
    "highest": "--highest",
    "well": "--well",
    "text": "--text",
    "muted": "--muted",
    "faint": "--faint",
    "accent": "--accent",
    "accentDim": "--accent-dim",
    "onAccent": "--on-accent",
    "accentLabel": "--accent-label",
    "success": "--success",
    "warning": "--warning",
    "danger": "--danger",
    "info": "--info",
}

OVERLAY_CSS = {
    "hairline": "--hairline",
    "hairlineStrong": "--hairline-strong",
    "outline": "--outline",
    "scrim": "--scrim",
    "sheetScrim": "--sheet-scrim",
}


def parse_colour(hex6: str) -> tuple:
    return tuple(int(hex6[i:i + 2], 16) / 255 for i in (0, 2, 4))


def to_hex(rgb: tuple) -> str:
    return "#" + "".join(f"{round(c * 255):02X}" for c in rgb)


def lerp(a: tuple, b: tuple, t: float) -> tuple:
    return tuple(x + (y - x) * t for x, y in zip(a, b))


def luminance(rgb: tuple) -> float:
    def linear(c: float) -> float:
        return c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4

    r, g, b = (linear(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: tuple, b: tuple) -> float:
    la, lb = luminance(a), luminance(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def quantise(rgb: tuple) -> tuple:
    # Test the colour that is written out, not the float it came from.
    return tuple(round(c * 255) / 255 for c in rgb)


def derive_accent_label(accent: tuple, text: tuple, fills: list) -> tuple:
    for step in range(21):
        candidate = quantise(accent if step == 0 else lerp(accent, text, step / 20))
        if all(contrast(candidate, fill) >= 4.5 for fill in fills):
            return candidate
    return text


def parse_palettes(source: str) -> list:
    order_match = re.search(r"val all: List<DeckPalette> = listOf\(\n(.*?)\n    \)", source, re.S)
    if not order_match:
        raise SystemExit("Palettes.kt: could not find the 'all' list")
    order = re.findall(r"(\w+),", order_match.group(1))

    palettes = {}
    for match in re.finditer(r"val (\w+) = DeckPalette\(\n(.*?)\n    \)", source, re.S):
        symbol, body = match.group(1), match.group(2)
        fields = dict(re.findall(r'(\w+) = "([^"]*)"', body))
        colours = {k: parse_colour(v) for k, v in re.findall(r"(\w+) = Color\(0xFF([0-9A-Fa-f]{6})\)", body)}
        alpha_match = re.search(r"outlineAlpha = ([0-9.]+)f", body)
        outline_alpha = float(alpha_match.group(1)) if alpha_match else 0.40
        missing = [k for k in REQUIRED_COLOURS if k not in colours]
        if missing:
            raise SystemExit(f"Palettes.kt: {symbol} is missing {', '.join(missing)}")
        palettes[symbol] = {
            "id": fields["id"],
            "name": fields["name"],
            "colours": colours,
            "outlineAlpha": outline_alpha,
        }

    missing_symbols = [s for s in order if s not in palettes]
    if missing_symbols:
        raise SystemExit(f"Palettes.kt: listed but not defined: {', '.join(missing_symbols)}")
    return [palettes[s] for s in order]


def build_entry(palette: dict) -> dict:
    c = palette["colours"]
    text = c["text"]
    accent = c["primary"]
    fills = [c["background"], c["surface"], c["raised"]]
    accent_label = derive_accent_label(accent, text, fills)
    outline_alpha = palette["outlineAlpha"]
    colours = {
        "bg": c["background"],
        "surface": c["surface"],
        "raised": c["raised"],
        "highest": c["highest"],
        "well": c["well"],
        "text": text,
        "muted": c["muted"],
        "faint": c["faint"],
        "accent": accent,
        "accentDim": c["primaryDim"],
        "onAccent": c["onPrimary"],
        "accentLabel": accent_label,
        "success": c["success"],
        "warning": c["warning"],
        "danger": c["danger"],
        "info": c["info"],
    }
    overlays = {
        "hairline": (text, 0.10),
        "hairlineStrong": (text, 0.20),
        "outline": (text, outline_alpha),
        "scrim": (c["background"], 0.80),
        "sheetScrim": (c["background"], 0.70),
    }
    return {"id": palette["id"], "name": palette["name"], "colours": colours, "overlays": overlays}


def render_js(entries: list) -> str:
    lines = [
        "// Generated by scripts/gen-web-palettes.py from android/app/src/main/java/com/rijhan/deck/ui/theme/Palettes.kt.",
        "// Do not edit by hand: run `python3 -I scripts/gen-web-palettes.py`.",
        "",
        "export const DEFAULT_THEME_ID = 'deck';",
        "",
        "export const PALETTES = Object.freeze([",
    ]
    for entry in entries:
        lines.append("  Object.freeze({")
        lines.append(f"    id: '{entry['id']}',")
        lines.append(f"    name: '{entry['name']}',")
        lines.append("    colours: Object.freeze({")
        for key, value in entry["colours"].items():
            lines.append(f"      {key}: '{to_hex(value)}',")
        lines.append("    }),")
        lines.append("    overlays: Object.freeze({")
        for key, (rgb, alpha) in entry["overlays"].items():
            lines.append(f"      {key}: Object.freeze({{ colour: '{to_hex(rgb)}', alpha: {alpha:.2f} }}),")
        lines.append("    }),")
        lines.append("  }),")
    lines.append("]);")
    lines.append("")
    return "\n".join(lines)


def rgba(rgb: tuple, alpha: float) -> str:
    r, g, b = (round(c * 255) for c in rgb)
    return f"rgba({r}, {g}, {b}, {alpha:.2f})"


def render_css(entries: list) -> str:
    lines = [
        "/* Generated by scripts/gen-web-palettes.py from Palettes.kt. Do not edit by hand. */",
        "/* The default theme is also the fallback for :root. Later rules win on equal specificity. */",
    ]
    for index, entry in enumerate(entries):
        selector = f'[data-theme="{entry["id"]}"]'
        if index == 0:
            selector = f':root, {selector}'
        lines.append("")
        lines.append(f"{selector} {{")
        lines.append("  color-scheme: dark;")
        for key, css_name in CSS_NAMES.items():
            lines.append(f"  {css_name}: {to_hex(entry['colours'][key])};")
        for key, css_name in OVERLAY_CSS.items():
            rgb, alpha = entry["overlays"][key]
            lines.append(f"  {css_name}: {rgba(rgb, alpha)};")
        lines.append("}")
    lines.append("")
    return "\n".join(lines)


def main(argv: list) -> int:
    check = "--check" in argv
    entries = [build_entry(p) for p in parse_palettes(SOURCE.read_text(encoding="utf-8"))]
    outputs = {JS_OUT: render_js(entries), CSS_OUT: render_css(entries)}
    if check:
        stale = [str(path.relative_to(ROOT)) for path, text in outputs.items()
                 if not path.exists() or path.read_text(encoding="utf-8") != text]
        if stale:
            print("out of date: " + ", ".join(stale) + ". Run python3 -I scripts/gen-web-palettes.py")
            return 1
        print("web palettes are up to date")
        return 0
    for path, text in outputs.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"wrote {path.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
