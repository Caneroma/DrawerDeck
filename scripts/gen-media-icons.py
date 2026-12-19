#!/usr/bin/env python3
"""Generates the Media page icons for the Android app.

Writes vector drawables into android/app/src/main/res/drawable:

- Filled glyphs for play, pause, next and previous (ic_media_play, ic_media_pause,
  ic_media_next, ic_media_previous).
- Outline glyphs for the rest, drawn with a 1.75 stroke, round caps and round
  joins to match the tab icons: replay_10, forward_10, shuffle, repeat,
  repeat_one, volume, volume_off, music, and the tab icon ic_tab_media.

All glyphs sit on a 24 by 24 viewport inside a 2 dp margin. Arc and arrow
geometry is computed with math so mirrored pairs (replay and forward) are exact.

    python3 scripts/gen-media-icons.py
    python3 scripts/gen-media-icons.py --preview /path/to/contact-sheet.png

--preview renders a contact sheet with rsvg-convert (24 px and 96 px rows) so the
glyphs can be checked by eye before committing.
"""

import argparse
import math
import os
import subprocess
import sys

CENTRE = 12.0
STROKE_WIDTH = "1.75"
ARROW_ARM = 3.0
ARROW_HALF_ANGLE = 45.0

DRAWABLE_DIR = os.path.join(
    os.path.dirname(os.path.abspath(__file__)),
    "..",
    "android",
    "app",
    "src",
    "main",
    "res",
    "drawable",
)


def fmt(value):
    text = f"{value:.3f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def point(radius, degrees, centre=(CENTRE, CENTRE)):
    radians = math.radians(degrees)
    return (
        centre[0] + radius * math.cos(radians),
        centre[1] + radius * math.sin(radians),
    )


def mirror_x(x):
    return 2 * CENTRE - x


def rotate(vector, degrees):
    radians = math.radians(degrees)
    x, y = vector
    return (
        x * math.cos(radians) - y * math.sin(radians),
        x * math.sin(radians) + y * math.cos(radians),
    )


def arc_with_head(radius, start_deg, end_deg, mirrored, centre=(CENTRE, CENTRE)):
    """A circular arc from start to end (screen angles, decreasing = counter-clockwise),
    with a chevron at the end. When mirrored, x is reflected about the centre line."""
    start = point(radius, start_deg, centre)
    end = point(radius, end_deg, centre)
    decreasing = end_deg < start_deg
    sweep = 0 if decreasing else 1
    if mirrored:
        sweep = 1 - sweep
        start = (mirror_x(start[0]), start[1])
        end = (mirror_x(end[0]), end[1])
    arc = (
        f"M{fmt(start[0])},{fmt(start[1])}"
        f"A{fmt(radius)},{fmt(radius)} 0 0 {sweep} {fmt(end[0])},{fmt(end[1])}"
    )
    # Direction of travel at the end point, in screen coordinates.
    end_radians = math.radians(end_deg)
    motion = (math.sin(end_radians), -math.cos(end_radians)) if decreasing else (
        -math.sin(end_radians),
        math.cos(end_radians),
    )
    if mirrored:
        motion = (-motion[0], motion[1])
        tip = end
    else:
        tip = end
    back = (-motion[0], -motion[1])
    arm_a = rotate(back, ARROW_HALF_ANGLE)
    arm_b = rotate(back, -ARROW_HALF_ANGLE)
    a = (tip[0] + ARROW_ARM * arm_a[0], tip[1] + ARROW_ARM * arm_a[1])
    b = (tip[0] + ARROW_ARM * arm_b[0], tip[1] + ARROW_ARM * arm_b[1])
    head = (
        f"M{fmt(a[0])},{fmt(a[1])}"
        f"L{fmt(tip[0])},{fmt(tip[1])}"
        f"L{fmt(b[0])},{fmt(b[1])}"
    )
    return arc + head


def skip_back_paths(mirrored):
    """Circular arrow with a 10 in the middle. Mirrored gives the forward variant."""
    arrow = arc_with_head(7.5, 300.0, 205.0, mirrored, centre=(CENTRE, 12.6))
    # The "10" label is never mirrored, so both variants read left to right.
    one = "M9.6,10.6L10.9,9.6V15.2"
    zero_centre = 14.4
    zero = (
        f"M{fmt(zero_centre - 1.5)},12.6"
        f"A1.5,2.6 0 1 0 {fmt(zero_centre + 1.5)},12.6"
        f"A1.5,2.6 0 1 0 {fmt(zero_centre - 1.5)},12.6Z"
    )
    return [arrow, one, zero]


def shuffle_paths():
    return [
        "M4,7H7.5L16.5,17H20",
        "M4,17H7.5L9.8,14.5",
        "M14.2,9.5L16.5,7H20",
        "M17.5,4.5L20,7L17.5,9.5",
        "M17.5,14.5L20,17L17.5,19.5",
    ]


def repeat_paths(one=False):
    paths = [
        "M7,11V9A3,3 0 0 1 10,6H19",
        "M16.5,3.5L19,6L16.5,8.5",
        "M17,13V15A3,3 0 0 1 14,18H5",
        "M7.5,15.5L5,18L7.5,20.5",
    ]
    if one:
        paths.append("M11.3,10.2L12.4,9.4V14.6")
    return paths


def volume_paths(off=False):
    speaker = "M4,9.5H7.5L12,6V18L7.5,14.5H4Z"
    if off:
        return [speaker, "M16,9.5L21,14.5", "M21,9.5L16,14.5"]
    return [
        speaker,
        "M15.5,9.2A3.8,3.8 0 0 1 15.5,14.8",
        "M18,6.8A7.2,7.2 0 0 1 18,17.2",
    ]


def music_paths():
    return [
        "M9,17.5V6L19,4V15.5",
        "M4,17.5A2.5,2.5 0 1 0 9,17.5A2.5,2.5 0 1 0 4,17.5Z",
        "M14,15.5A2.5,2.5 0 1 0 19,15.5A2.5,2.5 0 1 0 14,15.5Z",
    ]


def tab_media_paths():
    rounded = (
        "M7,3.5H17A3.5,3.5 0 0 1 20.5,7V17A3.5,3.5 0 0 1 17,20.5H7"
        "A3.5,3.5 0 0 1 3.5,17V7A3.5,3.5 0 0 1 7,3.5Z"
    )
    triangle = "M10,8.5L15.5,12L10,15.5Z"
    return [rounded, triangle]


# (file name, paths, filled)
ICONS = [
    ("ic_media_play", ["M8,5.5L18.5,12L8,18.5Z"], True),
    ("ic_media_pause", ["M7,5.5H10.5V18.5H7Z", "M13.5,5.5H17V18.5H13.5Z"], True),
    ("ic_media_next", ["M5,5.5L14,12L5,18.5Z", "M16,5.5H18.5V18.5H16Z"], True),
    ("ic_media_previous", ["M19,5.5L10,12L19,18.5Z", "M8,5.5H5.5V18.5H8Z"], True),
    ("ic_media_replay_10", skip_back_paths(mirrored=False), False),
    ("ic_media_forward_10", skip_back_paths(mirrored=True), False),
    ("ic_media_shuffle", shuffle_paths(), False),
    ("ic_media_repeat", repeat_paths(), False),
    ("ic_media_repeat_one", repeat_paths(one=True), False),
    ("ic_media_volume", volume_paths(), False),
    ("ic_media_volume_off", volume_paths(off=True), False),
    ("ic_media_music", music_paths(), False),
    ("ic_tab_media", tab_media_paths(), False),
]


def path_element(data, filled):
    if filled:
        return f"""    <path
        android:fillColor="#FFFFFF"
        android:strokeColor="#FFFFFF"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="1"
        android:pathData="{data}" />"""
    return f"""    <path
        android:fillColor="#00000000"
        android:strokeColor="#FFFFFF"
        android:strokeLineCap="round"
        android:strokeLineJoin="round"
        android:strokeWidth="{STROKE_WIDTH}"
        android:pathData="{data}" />"""


def build_xml(paths, filled):
    elements = "\n".join(path_element(data, filled) for data in paths)
    return f"""<?xml version="1.0" encoding="utf-8"?>
<!-- Generated by scripts/gen-media-icons.py. Edit the script, not this file. -->
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="24dp"
    android:height="24dp"
    android:viewportWidth="24"
    android:viewportHeight="24">
{elements}
</vector>
"""


def contact_sheet_svg():
    """SVG with every icon at 24 px and 96 px, for rsvg-convert."""
    cell = 120
    cols = len(ICONS)
    width = cols * cell + 20
    height = 2 * cell + 40
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">',
        f'<rect width="{width}" height="{height}" fill="#1c1c1c"/>',
    ]
    for index, (name, paths, filled) in enumerate(ICONS):
        x = 10 + index * cell
        label = name.replace("ic_", "")
        for row, size in ((0, 24), (1, 96)):
            y = 20 + row * cell
            colour = "#F4EFE1"
            parts.append(f'<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 24 24">')
            for data in paths:
                if filled:
                    parts.append(
                        f'<path d="{data}" fill="{colour}" stroke="{colour}" stroke-width="1" '
                        'stroke-linejoin="round" stroke-linecap="round"/>'
                    )
                else:
                    parts.append(
                        f'<path d="{data}" fill="none" stroke="{colour}" stroke-width="{STROKE_WIDTH}" '
                        'stroke-linejoin="round" stroke-linecap="round"/>'
                    )
            parts.append("</svg>")
        parts.append(
            f'<text x="{x}" y="{height - 8}" fill="#9a9a9a" font-size="9" '
            f'font-family="monospace">{label}</text>'
        )
    parts.append("</svg>")
    return "\n".join(parts)


def write_preview(path):
    svg = contact_sheet_svg()
    result = subprocess.run(
        ["rsvg-convert", "--format=png", "--output", path],
        input=svg.encode("utf-8"),
        check=False,
    )
    if result.returncode != 0:
        sys.exit("rsvg-convert failed; the contact sheet was not written")
    print(f"wrote preview {os.path.normpath(path)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--preview", help="write a contact sheet PNG to this path")
    args = parser.parse_args()
    for name, paths, filled in ICONS:
        target = os.path.join(DRAWABLE_DIR, f"{name}.xml")
        with open(target, "w", encoding="utf-8") as handle:
            handle.write(build_xml(paths, filled))
        print(f"wrote {os.path.normpath(target)}")
    if args.preview:
        write_preview(args.preview)


if __name__ == "__main__":
    main()
