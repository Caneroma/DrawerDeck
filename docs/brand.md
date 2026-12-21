# Brand assets

The Open Deck mark and lockup, cleaned up and exported as the icon and desktop assets.

## Sources

Both source files were supplied by the owner, as their own artwork:

- `OpenDeckLogo.webp`: the app mark, RGBA, 1024 x 1024.
- `OpenDeckLogoWithName.webp`: the mark with the "Open Deck" wordmark on a near-black background, RGB, 1024 x 1024.

They are read from `~/Downloads` by default and are never modified or moved.

## What the script does

`scripts/process-brand.py` regenerates everything under `packaging/brand/` from the two sources. It uses
Pillow and numpy only, needs no network access, and writes the same bytes each time it runs.

- **Mark.** The shape is built from the source alpha and colour. The largest connected shape is kept, with
  its enclosed structure. All other pixels are dropped, which removes the dust speckle in the transparent
  surround and the four-point sparkle near the bottom-right corner. Small enclosed specks are absorbed.
  The circular cut-out and the corner bracket stay as transparent holes in the mark. Flat cream and lime
  regions are set to their median colour to remove grain. The edge is anti-aliased with 4x supersampling.
  The shape is cropped with 6 percent padding on a square canvas.
- **Lockup.** The near-black background is keyed out to alpha by colour projection against the cream and lime
  palette. The mark and the wordmark letters are kept. The sparkle and the grain are dropped. The result is
  cropped with 6 percent padding at native scale. The wordmark is the owner's lettering from the source, not a
  re-set font.
- **Icons.** The size ladder, the `.ico` and the desktop header bytes are rendered from the
  cleaned mark.

Known defects removed by the script: the dust speckle in the surround, the stray sparkle near the bottom-right
corner, and the opaque black fill of the circular cut-out. The cut-out and the corner bracket are transparent in
every output.

## Outputs

In `packaging/brand/`:

- `open-deck-mark.png`, `open-deck-mark.webp` (lossless): clean mark, 1024 px, transparent.
- `open-deck-lockup.png`, `open-deck-lockup.webp` (lossless): clean lockup, transparent, native scale.
- `open-deck-16.png`, `-32`, `-48`, `-64`, `-128`, `-192`, `-256`, `-512`: size ladder from the clean mark.
- `open-deck.ico`: PNG entries 16, 32, 48, 64, 128, 256. The Windows resource file embeds it.
- `open-deck-256.rgba`: raw 256 x 256 RGBA, straight alpha, row-major, no header. The desktop
  window uses it for the header mark and the window icon.

Where the outputs are used:

- Desktop: `open-deck-256.rgba` for the header and the window icon.
- Linux packages: the PNG ladder for the hicolor icon theme in the `.deb` and the tarball, and `open-deck-256.png`
  as the AppImage `.DirIcon`.
- Windows: `open-deck.ico` as the executable icon. The Start Menu shortcut uses the executable's icon.

## Documentation image

`docs/brand/open-deck-lockup-on-ink.png` is the lockup on a dark panel for the README header. It is not made by the
script. It was made with ImageMagick: a 1200 by 360 canvas filled with `#0B0C0A`, with `packaging/brand/open-deck-lockup.png`
resized to 720 px wide and centred on it, saved as 8-bit PNG. The lockup itself has a transparent background, so it
does not show on a light page. Regenerate the panel image with that command after the lockup changes.

## Regenerate

```sh
python3 scripts/process-brand.py            # reads ~/Downloads, writes packaging/brand/
python3 scripts/process-brand.py /path/dir  # read the sources from another folder
python3 scripts/process-brand.py --check    # self-check the existing outputs only
```

The script runs its self-check after every generation. The check asserts that every output exists, that the mark is
transparent at its four corners and at the circle centre, that the opaque mark is a single connected shape with exactly
two enclosed holes (the cut-out and the bracket), that the lockup ratio is between 1.8 and 3.2, that the lockup corners
are transparent, that the WebP matches the PNG, and that `open-deck-256.rgba` has the length of a 256 by 256 RGBA image.

## Credits and licences

The Open Deck mark, lockup and icon artwork are the owner's own work and are not covered by the MIT or
Apache-2.0 licences. The fonts (Funnel Sans, Funnel Display and Martian Mono, SIL Open Font License 1.1), the
Rust crates and the other third-party material are listed, with their copyright lines and licence texts, in
[THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md). "Built with Rust" uses the Rust logo, a trademark of the
Rust Foundation.
