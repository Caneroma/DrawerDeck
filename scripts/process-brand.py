#!/usr/bin/env python3
"""Turn the owner's Open Deck logo files into clean brand assets.

Sources (read-only, never modified or moved):
  OpenDeckLogo.webp            the app mark, RGBA, 1024 x 1024
  OpenDeckLogoWithName.webp    mark plus wordmark on near-black, RGB, 1024 x 1024

Outputs go to packaging/brand/ (relative to this repository):
  open-deck-mark.{png,webp}          clean mark, 1024 px, transparent
  open-deck-lockup.{png,webp}        clean lockup, transparent, native scale
  open-deck-{16,32,48,64,128,192,256,512}.png
  open-deck.ico                      PNG entries 16, 32, 48, 64, 128, 256
  open-deck-256.rgba                 raw 256 x 256 RGBA, straight alpha
  android/                           launcher foreground and mono, notification
                                     silhouettes, lockup_480, mark_256

Usage:
  python3 scripts/process-brand.py [source_dir]     regenerate, then self-check
  python3 scripts/process-brand.py --check          self-check existing outputs

Only Pillow and numpy are used. No network. Output is deterministic: running the
script again rewrites byte-identical files.
"""

import argparse
import io
import os
import struct
import sys

import numpy as np
from PIL import Image, ImageFilter

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT_DIR = os.path.join(REPO_ROOT, "packaging", "brand")
ANDROID_DIR = os.path.join(OUT_DIR, "android")
DEFAULT_SOURCE = "~/Downloads"

MARK_SRC = "OpenDeckLogo.webp"
LOCKUP_SRC = "OpenDeckLogoWithName.webp"

PAD = 0.06           # padding around the shape, as a fraction of its larger side
SS = 4               # supersampling factor used to anti-alias the mark edges
DUST_VALUE = 96      # an opaque pixel whose brightest channel is below this is dust
GRAIN_HOLE = 1500    # enclosed holes smaller than this are grain and get filled
REGION_MIN = 200     # flat regions at least this large take their median colour
LIME_RATIO = 0.2     # (G - B) > LIME_RATIO * G marks lime, otherwise cream
LOCKUP_MIN_PART = 40 # wordmark letters and mark parts smaller than this are dropped

MARK_LADDER = [16, 32, 48, 64, 128, 192, 256, 512]
ICO_SIZES = [16, 32, 48, 64, 128, 256]
NOTIFY_SIZES = [24, 36, 48, 72, 96]

OUTPUT_FILES = (
    ["open-deck-mark.png", "open-deck-mark.webp", "open-deck-lockup.png",
     "open-deck-lockup.webp", "open-deck.ico", "open-deck-256.rgba"]
    + ["open-deck-%d.png" % s for s in MARK_LADDER]
    + ["android/ic_launcher_fg.png", "android/ic_launcher_mono.png"]
    + ["android/ic_notify_%d.png" % s for s in NOTIFY_SIZES]
    + ["android/lockup_480.png", "android/mark_256.png"]
)


# ---------------------------------------------------------------- connectivity

def components(mask):
    """4-connected components of a boolean mask. Label 0 is background."""
    h, w = mask.shape
    stride = w + 2
    padded = np.zeros((h + 2, stride), dtype=bool)
    padded[1:-1, 1:-1] = mask
    flat = padded.ravel().tolist()
    lab = [0] * len(flat)
    count = 0
    for seed in np.flatnonzero(padded.ravel()).tolist():
        if lab[seed]:
            continue
        count += 1
        lab[seed] = count
        stack = [seed]
        while stack:
            p = stack.pop()
            for q in (p - 1, p + 1, p - stride, p + stride):
                if flat[q] and not lab[q]:
                    lab[q] = count
                    stack.append(q)
    labels = np.asarray(lab, dtype=np.int32).reshape(h + 2, stride)[1:-1, 1:-1]
    return labels, count


def label_sizes(labels, count):
    return np.bincount(labels.ravel(), minlength=count + 1)


def border_label_set(labels):
    edge = np.concatenate([labels[0], labels[-1], labels[:, 0], labels[:, -1]])
    return set(np.unique(edge).tolist())


def morph(mask, radius, grow):
    """Square dilation or erosion of a boolean mask (Pillow rank filter)."""
    size = 2 * radius + 1
    img = Image.fromarray((mask.astype(np.uint8)) * 255)
    filt = ImageFilter.MaxFilter(size) if grow else ImageFilter.MinFilter(size)
    return np.asarray(img.filter(filt)) > 0


def bbox_of(mask):
    ys, xs = np.nonzero(mask)
    return int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1


def square_box(bbox, pad):
    """Square integer crop box around bbox, with pad as a fraction of its larger side."""
    x0, y0, x1, y1 = bbox
    side = max(x1 - x0, y1 - y0) * (1.0 + 2.0 * pad)
    cx, cy = (x0 + x1) / 2.0, (y0 + y1) / 2.0
    left, top = int(round(cx - side / 2.0)), int(round(cy - side / 2.0))
    size = int(round(side))
    return left, top, left + size, top + size


def crop_pad(arr, box):
    """Crop arr to box (x0, y0, x1, y1); pixels outside the source are zero."""
    x0, y0, x1, y1 = box
    h, w = arr.shape[:2]
    out = np.zeros((y1 - y0, x1 - x0) + arr.shape[2:], dtype=arr.dtype)
    sx0, sy0 = max(x0, 0), max(y0, 0)
    sx1, sy1 = min(x1, w), min(y1, h)
    if sx1 > sx0 and sy1 > sy0:
        out[sy0 - y0:sy1 - y0, sx0 - x0:sx1 - x0] = arr[sy0:sy1, sx0:sx1]
    return out


# ------------------------------------------------------------------- colour

def is_lime(rgb):
    g, b = rgb[..., 1], rgb[..., 2]
    return (g - b) > LIME_RATIO * g


def palette_from(rgb, inner):
    lime = is_lime(rgb)
    return {
        "cream": np.median(rgb[inner & ~lime], axis=0),
        "lime": np.median(rgb[inner & lime], axis=0),
    }


def flatten_colours(rgb, inner, outer, palette):
    """Snap colours to the cream and lime palette.

    Every pixel gets the palette colour of its class (cream or lime). Each large
    flat region inside `inner` takes the median colour of its own pixels, which
    removes grain. Edge pixels never keep their source colour, so no dark fringe
    can come from the source matte. Returns uint8 (H, W, 3) for every pixel.
    """
    lime = is_lime(rgb)
    out = np.empty(rgb.shape, np.float32)
    out[...] = np.where(lime[..., None], palette["lime"], palette["cream"])
    for flag, colour in ((False, palette["cream"]), (True, palette["lime"])):
        region_mask = inner & (lime == flag)
        labels, n = components(region_mask)
        sizes = label_sizes(labels, n)
        out[region_mask] = colour
        for i in np.flatnonzero(sizes >= REGION_MIN):
            if i == 0:
                continue
            m = labels == i
            out[m] = np.median(rgb[m], axis=0)
    return np.clip(np.rint(out), 0, 255).astype(np.uint8)


# --------------------------------------------------------------- the mark

def clean_mark(src):
    """Return (alpha, rgb, palette, shape) for the mark at source resolution.

    alpha is float 0..255 with clean anti-aliased edges; rgb is flat palette colour.
    """
    alpha = src[..., 3].astype(np.float32)
    rgb = src[..., :3].astype(np.float32)
    bright = rgb.max(axis=-1) >= DUST_VALUE

    # Opaque, bright pixels are artwork. Dark speckle is dropped by colour.
    fg = (alpha >= 128) & bright
    labels, n = components(fg)
    sizes = label_sizes(labels, n)
    sizes[0] = 0
    main = labels == int(np.argmax(sizes))

    # Keep everything enclosed by the main shape that is large enough to be
    # structure; small enclosed specks are grain and are absorbed. The circular
    # cut-out and the bracket are large enclosed holes and stay transparent.
    holes, nh = components(~main)
    hole_sizes = label_sizes(holes, nh)
    touching = border_label_set(holes)
    grain = [i for i in range(1, nh + 1)
             if i not in touching and hole_sizes[i] < GRAIN_HOLE]
    shape = main | np.isin(holes, grain)

    shape_in = morph(shape, 2, grow=False)
    shape_out = morph(shape, 2, grow=True)
    # Outside the shape only the source's own anti-aliasing is kept, and only
    # where the colour is artwork-bright, so dust next to an edge is not kept.
    band = np.where(shape_out & bright, alpha, 0.0)
    alpha_clean = np.where(shape_in, 255.0, band).astype(np.float32)

    palette = palette_from(rgb, shape_in)
    rgb_clean = flatten_colours(rgb, shape_in, shape_out, palette)
    return alpha_clean, rgb_clean, palette, shape


def render(alpha, rgb, box, size):
    """Render a square crop of (alpha, rgb) at size x size.

    The alpha is supersampled SS times per axis, thresholded at 50 percent, then
    averaged back down. That keeps the 50 percent contour of the cleaned mask
    while giving smooth coverage at the edges. Colour is sampled from the
    supersampled grid, which only holds palette colours, so edges stay clean.
    """
    a = crop_pad(alpha, box).astype(np.float32)
    c = crop_pad(rgb, box).astype(np.uint8)
    big = size * SS
    up_a = np.asarray(Image.fromarray(a).resize((big, big), Image.Resampling.BICUBIC))
    up_c = np.asarray(Image.fromarray(c).resize((big, big), Image.Resampling.NEAREST))
    inside = up_a >= 127.5
    coverage = inside.reshape(size, SS, size, SS).mean(axis=(1, 3))
    colour = up_c.reshape(size, SS, size, SS, 3)[:, SS // 2, :, SS // 2]
    out = np.zeros((size, size, 4), np.uint8)
    out[..., :3] = colour
    out[..., 3] = np.rint(coverage * 255).astype(np.uint8)
    return out


def white_like(rgb):
    return np.full(rgb.shape, 255, np.uint8)


# ------------------------------------------------------------- the lockup

def clean_lockup(src, palette):
    """Key the near-black background out of the lockup, keep the mark and the
    wordmark letters, and return an RGBA array at source scale (no padding)."""
    rgb = src[..., :3].astype(np.float32)
    h, w = rgb.shape[:2]
    corners = np.concatenate([
        rgb[:96, :96].reshape(-1, 3), rgb[:96, -96:].reshape(-1, 3),
        rgb[-96:, :96].reshape(-1, 3), rgb[-96:, -96:].reshape(-1, 3),
    ])
    bg = np.median(corners, axis=0)

    def projection(fg_colour):
        d = fg_colour - bg
        return ((rgb - bg) @ d) / float(d @ d)

    # Coverage of each pixel by cream or lime over the background colour.
    alpha = np.clip(np.maximum(projection(palette["cream"]),
                               projection(palette["lime"])), 0.0, 1.0)

    labels, n = components(alpha >= 0.5)
    sizes = label_sizes(labels, n)
    sizes[0] = 0
    mark_id = int(np.argmax(sizes))
    ys, _ = np.nonzero(labels == mark_id)
    top, bottom = ys.min(), ys.max()
    mark_h = bottom - top + 1
    rows = np.arange(h, dtype=np.float64)[:, None] * np.ones((1, w))
    centre_y = np.bincount(labels.ravel(), weights=rows.ravel(), minlength=n + 1)
    centre_y = centre_y / np.maximum(sizes, 1)
    keep = [i for i in range(1, n + 1)
            if sizes[i] >= LOCKUP_MIN_PART
            and top - 0.6 * mark_h <= centre_y[i] <= bottom + 0.6 * mark_h]
    kept = np.isin(labels, keep)

    alpha_out = np.where(morph(kept, 2, grow=True), alpha, 0.0)
    alpha_out[alpha_out < 0.04] = 0.0
    rgb_out = flatten_colours(rgb, morph(kept, 2, grow=False),
                              morph(kept, 2, grow=True), palette)
    out = np.zeros((h, w, 4), np.uint8)
    out[..., :3] = rgb_out
    out[..., 3] = np.rint(alpha_out * 255).astype(np.uint8)
    return out


def lockup_crop(rgba):
    """Crop the lockup to its content plus PAD on every side (native scale)."""
    alpha = rgba[..., 3] >= 128
    x0, y0, x1, y1 = bbox_of(alpha)
    pad = int(round(PAD * max(x1 - x0, y1 - y0)))
    return crop_pad(rgba, (x0 - pad, y0 - pad, x1 + pad, y1 + pad))


def resize_straight(rgba, out_w, out_h):
    """Resize straight-alpha RGBA without dark fringes (premultiplied Lanczos)."""
    alpha = rgba[..., 3].astype(np.float32) / 255.0
    prem = rgba[..., :3].astype(np.float32) * alpha[..., None]

    def resize_plane(plane):
        img = Image.fromarray(np.ascontiguousarray(plane, dtype=np.float32))
        return np.asarray(img.resize((out_w, out_h), Image.Resampling.LANCZOS))

    a_out = np.clip(resize_plane(alpha), 0.0, 1.0)
    p_out = np.stack([resize_plane(prem[..., i]) for i in range(3)], axis=-1)
    colour = np.where(a_out[..., None] > 1e-6,
                      p_out / np.maximum(a_out[..., None], 1e-6), 0.0)
    out = np.zeros((out_h, out_w, 4), np.uint8)
    out[..., :3] = np.clip(np.rint(colour), 0, 255).astype(np.uint8)
    out[..., 3] = np.rint(a_out * 255).astype(np.uint8)
    return out


# ------------------------------------------------------------- writing

def png_bytes(arr):
    buf = io.BytesIO()
    Image.fromarray(arr, "RGBA").save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def save_png(arr, path):
    with open(path, "wb") as fh:
        fh.write(png_bytes(arr))


def save_webp(arr, path):
    Image.fromarray(arr, "RGBA").save(path, format="WEBP", lossless=True, method=6)


def write_ico(path, images):
    """images: list of (size, png_bytes). Writes a Vista-style ICO with PNG entries."""
    header = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    directory, payload = b"", b""
    for size, data in images:
        dim = 0 if size >= 256 else size
        directory += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        payload += data
    with open(path, "wb") as fh:
        fh.write(header + directory + payload)


def load_sources(source_dir):
    mark_path = os.path.join(source_dir, MARK_SRC)
    lockup_path = os.path.join(source_dir, LOCKUP_SRC)
    mark = np.asarray(Image.open(mark_path).convert("RGBA"))
    lockup = np.asarray(Image.open(lockup_path).convert("RGB"))
    return mark, lockup


def generate(source_dir):
    mark_src, lockup_src = load_sources(source_dir)
    os.makedirs(ANDROID_DIR, exist_ok=True)

    alpha, rgb, palette, shape = clean_mark(mark_src)
    bbox = bbox_of(alpha >= 128)

    # Clean mark, padded square canvas, 1024 px.
    mark_box = square_box(bbox, PAD)
    mark = render(alpha, rgb, mark_box, 1024)
    save_png(mark, os.path.join(OUT_DIR, "open-deck-mark.png"))
    save_webp(mark, os.path.join(OUT_DIR, "open-deck-mark.webp"))

    # Size ladder and icon.
    ico_images = []
    for size in MARK_LADDER:
        img = render(alpha, rgb, mark_box, size)
        save_png(img, os.path.join(OUT_DIR, "open-deck-%d.png" % size))
    for size in ICO_SIZES:
        ico_images.append((size, png_bytes(render(alpha, rgb, mark_box, size))))
    write_ico(os.path.join(OUT_DIR, "open-deck.ico"), ico_images)

    # Desktop embed: raw straight-alpha RGBA, 256 x 256.
    raw = render(alpha, rgb, mark_box, 256)
    with open(os.path.join(OUT_DIR, "open-deck-256.rgba"), "wb") as fh:
        fh.write(raw.tobytes())
    save_png(raw, os.path.join(ANDROID_DIR, "mark_256.png"))

    # Clean lockup, native scale, then the 480 px wide variant.
    lockup = lockup_crop(clean_lockup(lockup_src, palette))
    save_png(lockup, os.path.join(OUT_DIR, "open-deck-lockup.png"))
    save_webp(lockup, os.path.join(OUT_DIR, "open-deck-lockup.webp"))
    lh, lw = lockup.shape[:2]
    lock480 = resize_straight(lockup, 480, int(round(480 * lh / lw)))
    save_png(lock480, os.path.join(ANDROID_DIR, "lockup_480.png"))

    # Android adaptive foreground and mono: 432 px canvas, shape at most 264 px,
    # centred (the adaptive icon safe zone).
    fg_box = square_box(bbox, 0.0)
    fg_shape = render(alpha, rgb, fg_box, 264)
    canvas = np.zeros((432, 432, 4), np.uint8)
    canvas[84:348, 84:348] = fg_shape
    save_png(canvas, os.path.join(ANDROID_DIR, "ic_launcher_fg.png"))

    mono_shape = render(alpha, white_like(rgb), fg_box, 264)
    canvas = np.zeros((432, 432, 4), np.uint8)
    canvas[84:348, 84:348] = mono_shape
    save_png(canvas, os.path.join(ANDROID_DIR, "ic_launcher_mono.png"))

    # Notification silhouettes: white, 6 percent padding.
    for size in NOTIFY_SIZES:
        img = render(alpha, white_like(rgb), mark_box, size)
        save_png(img, os.path.join(ANDROID_DIR, "ic_notify_%d.png" % size))

    print("wrote %d outputs to %s" % (len(OUTPUT_FILES), OUT_DIR))


# -------------------------------------------------------------- self-check

def load_rgba(path):
    return np.asarray(Image.open(path).convert("RGBA"))


def run_checks():
    problems = []
    for rel in OUTPUT_FILES:
        if not os.path.isfile(os.path.join(OUT_DIR, rel)):
            problems.append("missing output: %s" % rel)
    if problems:
        return problems

    mark = load_rgba(os.path.join(OUT_DIR, "open-deck-mark.png"))
    a = mark[..., 3]
    if mark.shape[:2] != (1024, 1024):
        problems.append("mark is %s, expected 1024x1024" % (mark.shape[:2],))
    for name, (y, x) in {"top-left": (0, 0), "top-right": (0, 1023),
                         "bottom-left": (1023, 0), "bottom-right": (1023, 1023)}.items():
        if a[y, x] != 0:
            problems.append("mark corner %s has alpha %d" % (name, a[y, x]))
    x0, y0, x1, y1 = bbox_of(a >= 128)
    cy, cx = (y0 + y1) // 2, (x0 + x1) // 2
    if a[cy, cx] != 0:
        problems.append("mark circle centre is not transparent (alpha %d)" % a[cy, cx])

    opaque_labels, n_opaque = components(a >= 128)
    if n_opaque != 1:
        problems.append("mark has %d opaque components, expected 1" % n_opaque)
    hole_labels, n_holes = components(a < 128)
    edge = border_label_set(hole_labels)
    enclosed = [i for i in range(1, n_holes + 1) if i not in edge]
    if len(enclosed) != 2:
        problems.append("mark has %d enclosed transparent holes, expected 2 "
                        "(cut-out and bracket)" % len(enclosed))

    lockup = load_rgba(os.path.join(OUT_DIR, "open-deck-lockup.png"))
    lh, lw = lockup.shape[:2]
    ratio = lw / float(lh)
    if not 1.8 <= ratio <= 3.2:
        problems.append("lockup ratio %.2f outside 1.8..3.2" % ratio)
    if lockup[0, 0, 3] != 0 or lockup[-1, -1, 3] != 0:
        problems.append("lockup corners are not transparent")

    raw_path = os.path.join(OUT_DIR, "open-deck-256.rgba")
    size = os.path.getsize(raw_path)
    if size != 262144:
        problems.append("open-deck-256.rgba is %d bytes, expected 262144" % size)

    webp = np.asarray(Image.open(os.path.join(OUT_DIR, "open-deck-mark.webp")).convert("RGBA"))
    opaque = mark[..., 3] > 0
    if not (np.array_equal(webp[..., 3], mark[..., 3])
            and np.array_equal(webp[..., :3][opaque], mark[..., :3][opaque])):
        problems.append("open-deck-mark.webp does not match the PNG")
    return problems


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[1])
    parser.add_argument("source_dir", nargs="?", default=DEFAULT_SOURCE)
    parser.add_argument("--check", action="store_true",
                        help="only run the self-check on existing outputs")
    args = parser.parse_args()

    if not args.check:
        generate(os.path.expanduser(args.source_dir))
    problems = run_checks()
    if problems:
        for p in problems:
            print("CHECK FAILED: " + p, file=sys.stderr)
        return 1
    print("check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
