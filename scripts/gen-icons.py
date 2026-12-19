#!/usr/bin/env python3
"""Rasterize the Deck key mark into the icon set under packaging/icons/.

Standard library only. Output is deterministic: running the script again
rewrites byte-identical files.

The mark is drawn in a 108 by 108 design space: a 2 by 2 grid of rounded keys
(size 28, gap 6, radius 8, top-left corners at 23 and 57). The top-right key is
the lime accent. The tile is an ink rounded square behind the mark.
"""

import os
import struct
import sys
import zlib

SUPERSAMPLE = 4
UNITS = 108.0
KEY_SIZE = 28.0
KEY_RADIUS = 8.0
KEY_ORIGINS = {
    "tl": (23.0, 23.0),
    "tr": (57.0, 23.0),
    "bl": (23.0, 57.0),
    "br": (57.0, 57.0),
}
ACCENT_KEY = "tr"
CREAM = (0xF3, 0xF1, 0xE8)
LIME = (0xDA, 0xFA, 0x9C)
INK = (0x0B, 0x0C, 0x0A)
TILE_RADIUS = 0.22 * UNITS

PNG_SIZES = [16, 32, 48, 64, 128, 256, 512]
ICO_SIZES = [16, 32, 48, 64, 128, 256]


def in_rounded_rect(x, y, x0, y0, w, h, r):
    if x < x0 or x > x0 + w or y < y0 or y > y0 + h:
        return False
    cx = min(max(x, x0 + r), x0 + w - r)
    cy = min(max(y, y0 + r), y0 + h - r)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= r * r


def sample_color(ux, uy):
    """Return the RGB under a point in unit space, or None outside the tile."""
    if not in_rounded_rect(ux, uy, 0.0, 0.0, UNITS, UNITS, TILE_RADIUS):
        return None
    for name, (kx, ky) in KEY_ORIGINS.items():
        if in_rounded_rect(ux, uy, kx, ky, KEY_SIZE, KEY_SIZE, KEY_RADIUS):
            return LIME if name == ACCENT_KEY else CREAM
    return INK


def render_rgba(size):
    """Return a list of rows; each row is a bytearray of RGBA pixels."""
    scale = UNITS / size
    total = SUPERSAMPLE * SUPERSAMPLE
    rows = []
    for py in range(size):
        row = bytearray(size * 4)
        for px in range(size):
            r_sum = g_sum = b_sum = inside = 0
            for sy in range(SUPERSAMPLE):
                uy = (py + (sy + 0.5) / SUPERSAMPLE) * scale
                for sx in range(SUPERSAMPLE):
                    ux = (px + (sx + 0.5) / SUPERSAMPLE) * scale
                    color = sample_color(ux, uy)
                    if color is None:
                        continue
                    inside += 1
                    r_sum += color[0]
                    g_sum += color[1]
                    b_sum += color[2]
            if inside:
                off = px * 4
                row[off] = (r_sum + inside // 2) // inside
                row[off + 1] = (g_sum + inside // 2) // inside
                row[off + 2] = (b_sum + inside // 2) // inside
                row[off + 3] = (inside * 255 + total // 2) // total
        rows.append(bytes(row))
    return rows


def png_chunk(tag, data):
    body = tag + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)


def encode_png(size, rows):
    raw = b"".join(b"\x00" + row for row in rows)
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + png_chunk(b"IHDR", header)
        + png_chunk(b"IDAT", zlib.compress(raw, 9))
        + png_chunk(b"IEND", b"")
    )


def encode_ico(entries):
    """entries: list of (size, png_bytes), PNG-compressed, ordered by size."""
    out = bytearray(struct.pack("<HHH", 0, 1, len(entries)))
    offset = 6 + 16 * len(entries)
    directory = bytearray()
    payload = bytearray()
    for size, png in entries:
        dim = 0 if size >= 256 else size
        directory += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png), offset)
        payload += png
        offset += len(png)
    return bytes(out + directory + payload)


def main():
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out_dir = os.path.join(repo_root, "packaging", "icons")
    os.makedirs(out_dir, exist_ok=True)

    pngs = {}
    for size in sorted(set(PNG_SIZES) | set(ICO_SIZES)):
        pngs[size] = encode_png(size, render_rgba(size))

    for size in PNG_SIZES:
        path = os.path.join(out_dir, f"deck-{size}.png")
        with open(path, "wb") as handle:
            handle.write(pngs[size])

    ico = encode_ico([(size, pngs[size]) for size in ICO_SIZES])
    with open(os.path.join(out_dir, "deck-host.ico"), "wb") as handle:
        handle.write(ico)

    print(f"wrote {len(PNG_SIZES)} PNG files and deck-host.ico to {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
