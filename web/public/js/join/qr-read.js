// Reads a QR code from the pixels of a picture. Plain JavaScript, no DOM, no library, written from the QR standard
// (ISO/IEC 18004): the picture is made black and white with a local threshold; the three corner squares are found by
// their 1:1:3:1:1 runs of dark and light in the rows, and checked along the code's own lines, so a turned code reads;
// the module size is measured along those lines; the fourth corner comes from the perspective of the three corners
// and from the small alignment square (version 2 and up); the format words, the timing lines and the alignment square
// choose the grid; each module is sampled through the picture's perspective; the mask is taken off; the codewords are
// corrected with Reed-Solomon; then the data is read (numeric, alphanumeric and byte modes, the byte mode as UTF-8).
// A wrong text is worse than none: a code is accepted only when its error correction has succeeded, and every step
// that does not fit returns null. It never throws and never reads outside the picture.

const MIN_VERSION = 1;
const MAX_VERSION = 25;
const BLOCK = 16;          // size of the blocks the threshold is worked out for, in pixels
const MIN_CONTRAST = 20;   // a block whose light and dark differ less than this takes its threshold from its neighbours
const TOLERANCE = 0.6;     // how far a run may be from its expected length, in modules
const MAX_GROUPS = 40;     // finder candidates kept; more are noise
const MAX_TRIPLES = 4;     // corner sets tried, best first
const OFFSETS = [-0.25, 0, 0.25];
const ALIGN_SEARCH = 22;   // how far the alignment square may be from the affine guess, in modules (perspective moves it)
const ALIGN_KEEP = 80;     // alignment squares kept, nearest first; each is scored for each version
const FORMAT_GATE = 2;     // a format word read this many bits from a valid one (or less) lets a grid be scored
const MIN_HITS = 2;        // rows that found a corner square's centre again: one row alone is noise
const CORNER_STEP = 0.2;   // a version 1 code has no alignment square: its fourth corner is tried on this grid, in modules
const CORNER_REACH = 8;    // ... this many steps each way (1.6 modules)

// The error-correction blocks per version (1 to 25) for levels L, M, Q, H (index 0 to 3): codewords per block, and blocks.
const EC_PER_BLOCK = [
  [-1, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26],
  [-1, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28],
  [-1, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30],
  [-1, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30],
];
const EC_BLOCKS = [
  [-1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12],
  [-1, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21],
  [-1, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29],
  [-1, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35],
];
// the two format bits of a level (00 M, 01 L, 10 H, 11 Q) to the index of the table above (L 0, M 1, Q 2, H 3)
const LEVEL_OF_FORMAT_BITS = [1, 0, 3, 2];

const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(function buildGaloisField() {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i++) GF_EXP[i] = GF_EXP[i - 255];
})();
const gfMul = (a, b) => (a && b ? GF_EXP[GF_LOG[a] + GF_LOG[b]] : 0);
const gfInv = (a) => GF_EXP[255 - GF_LOG[a]];

// Every format word the standard allows (15 bits, already masked with 0x5412), by its 5 data bits.
const FORMAT_WORDS = [];
for (let data = 0; data < 32; data++) {
  let rem = data << 10;
  for (let i = 14; i >= 10; i--) if ((rem >> i) & 1) rem ^= 0x537 << (i - 10);
  FORMAT_WORDS.push({ word: ((data << 10) | rem) ^ 0x5412, data });
}
// Every version word (18 bits) for versions 7 to 25, by version number.
const VERSION_WORDS = new Map();
for (let version = 7; version <= MAX_VERSION; version++) {
  let rem = version << 12;
  for (let i = 17; i >= 12; i--) if ((rem >> i) & 1) rem ^= 0x1f25 << (i - 12);
  VERSION_WORDS.set(((version << 12) | rem), version);
}

const popcount = (n) => { let c = 0; for (let x = n; x; x &= x - 1) c++; return c; };

/**
 * Reads the code in a picture. `data` is RGBA pixels (a Uint8ClampedArray, or a Uint8Array of the same length),
 * `width` and `height` are its size. Returns the text of the code, or null when no code is read.
 */
export function readQr({ data, width, height } = {}) {
  try {
    return readPicture(data, width, height);
  } catch {
    return null;
  }
}

function readPicture(data, width, height) {
  if (!data || !Number.isInteger(width) || !Number.isInteger(height) || width < 21 || height < 21) return null;
  if (data.length < width * height * 4) return null;
  const dark = binarize(data, width, height);
  const text = readBinary(dark, width, height);
  if (text !== null) return text;
  // a code that is light on dark: the same search on the inverted picture
  const light = new Uint8Array(dark.length);
  for (let i = 0; i < dark.length; i++) light[i] = dark[i] ^ 1;
  return readBinary(light, width, height);
}

// Black and white: each block takes the middle of its lightest and darkest pixel, blended with its neighbours, so
// that uneven light and a dark side still read.
function binarize(data, width, height) {
  const count = width * height;
  const gray = new Uint8Array(count);
  for (let i = 0, j = 0; i < count; i++, j += 4) {
    gray[i] = (77 * data[j] + 150 * data[j + 1] + 29 * data[j + 2] + 128) >> 8;
  }
  const bw = Math.ceil(width / BLOCK), bh = Math.ceil(height / BLOCK);
  const level = new Float64Array(bw * bh);
  const sure = new Uint8Array(bw * bh);
  let lo = 255, hi = 0;
  for (let by = 0; by < bh; by++) {
    for (let bx = 0; bx < bw; bx++) {
      let min = 255, max = 0;
      const x1 = Math.min(width, (bx + 1) * BLOCK), y1 = Math.min(height, (by + 1) * BLOCK);
      for (let y = by * BLOCK; y < y1; y++) {
        for (let x = bx * BLOCK; x < x1; x++) {
          const g = gray[y * width + x];
          if (g < min) min = g;
          if (g > max) max = g;
        }
      }
      lo = Math.min(lo, min);
      hi = Math.max(hi, max);
      const b = by * bw + bx;
      if (max - min >= MIN_CONTRAST) {
        level[b] = (min + max) / 2;
        sure[b] = 1;
      }
    }
  }
  const middle = (lo + hi) / 2;
  const filled = new Float64Array(level);
  for (let by = 0; by < bh; by++) {
    for (let bx = 0; bx < bw; bx++) {
      const b = by * bw + bx;
      if (sure[b]) continue;
      let sum = 0, n = 0;
      for (let ny = Math.max(0, by - 1); ny <= Math.min(bh - 1, by + 1); ny++) {
        for (let nx = Math.max(0, bx - 1); nx <= Math.min(bw - 1, bx + 1); nx++) {
          if (sure[ny * bw + nx]) { sum += level[ny * bw + nx]; n++; }
        }
      }
      filled[b] = n ? sum / n : middle;
    }
  }
  const dark = new Uint8Array(count);
  for (let y = 0; y < height; y++) {
    const fy = Math.min(Math.max((y + 0.5) / BLOCK - 0.5, 0), bh - 1);
    const y0 = Math.floor(fy), y1 = Math.min(y0 + 1, bh - 1), ty = fy - y0;
    for (let x = 0; x < width; x++) {
      const fx = Math.min(Math.max((x + 0.5) / BLOCK - 0.5, 0), bw - 1);
      const x0 = Math.floor(fx), x1 = Math.min(x0 + 1, bw - 1), tx = fx - x0;
      const top = filled[y0 * bw + x0] * (1 - tx) + filled[y0 * bw + x1] * tx;
      const bottom = filled[y1 * bw + x0] * (1 - tx) + filled[y1 * bw + x1] * tx;
      const t = top * (1 - ty) + bottom * ty;
      dark[y * width + x] = gray[y * width + x] < t ? 1 : 0;
    }
  }
  return dark;
}

function readBinary(dark, width, height) {
  const groups = findFinders(dark, width, height);
  for (const corners of cornerSets(groups)) {
    const text = attempt(() => decodeCorners(dark, width, height, corners));
    if (text !== null) return text;
  }
  return null;
}

// Any failure of one try is a "no code" for that try only; the others are still made.
function attempt(fn) {
  try {
    return fn();
  } catch {
    return null;
  }
}

// ---- finding the corner squares -------------------------------------------------------------------------------

// The runs of one row: lengths, start pixels and colours (1 dark). Returns how many runs there are.
function rowRuns(dark, width, y, runs, starts, colors) {
  const base = y * width;
  let n = 0, start = 0, color = dark[base];
  for (let x = 1; x <= width; x++) {
    const c = x < width ? dark[base + x] : 2;
    if (c !== color) {
      runs[n] = x - start;
      starts[n] = start;
      colors[n] = color;
      n++;
      start = x;
      color = c;
    }
  }
  return n;
}

// Counts up to three runs along a line from the point (sx, sy), one pixel per step in the direction (ux, uy); the
// first run is in the colour of the start pixel. A pixel outside the picture ends the walk, so a code cut by the
// edge still reads its inner runs.
function walk(dark, width, height, sx, sy, ux, uy, out) {
  let count = 0, k = 0, color = -1, t = 0;
  for (;;) {
    const X = Math.floor(sx + ux * t), Y = Math.floor(sy + uy * t);
    if (X < 0 || Y < 0 || X >= width || Y >= height) {
      if (count && k < 3) out[k++] = count;
      break;
    }
    const c = dark[Y * width + X];
    if (c !== color) {
      if (count) {
        out[k++] = count;
        if (k === 3) break;
      }
      color = c;
      count = 0;
    }
    count++;
    t++;
  }
  return k;
}

const runsOut = new Int32Array(3), runsBack = new Int32Array(3);

/**
 * Probes a line through the point (cx, cy) in the unit direction (ux, uy) for a pattern with a centre of `centre`
 * modules between a light and a dark module on each side: 1:1:3:1:1 for a corner square, 1:1:1:1:1 for an alignment
 * square. The direction is the code's own line, so a turned code measures its true module size. Returns the centre
 * of the pattern (x, y) and the module size m, or null.
 */
function probe(dark, width, height, cx, cy, ux, uy, centre) {
  const x0 = Math.floor(cx), y0 = Math.floor(cy);
  if (x0 < 0 || y0 < 0 || x0 >= width || y0 >= height || !dark[y0 * width + x0]) return null;
  // the walk starts from the middle of the start pixel
  const sx = x0 + 0.5, sy = y0 + 0.5;
  if (walk(dark, width, height, sx, sy, ux, uy, runsOut) < 3) return null;
  const fwd = [runsOut[0], runsOut[1], runsOut[2]];
  walk(dark, width, height, sx - ux, sy - uy, -ux, -uy, runsBack);
  // the pixel before the start is dark when the centre is wider than the start pixel; otherwise the back side starts light
  const bx = Math.floor(sx - ux), by = Math.floor(sy - uy);
  const before = bx >= 0 && by >= 0 && bx < width && by < height && dark[by * width + bx] === 1;
  const bd = before ? runsBack[0] : 0;
  const bl = before ? runsBack[1] : runsBack[0];
  const bdk = before ? runsBack[2] : runsBack[1];
  // the module size comes from the runs that have exact lengths: all seven modules of a corner square, the three
  // inner ones of an alignment square
  const m = centre === 3 ? (fwd[0] + bd + fwd[1] + bl + fwd[2] + bdk) / 7 : (fwd[0] + bd + fwd[1] + bl) / 3;
  if (m < 1) return null;
  const tol = TOLERANCE * m;
  if (Math.abs(fwd[0] + bd - centre * m) > tol) return null;
  if (Math.abs(fwd[1] - m) > tol) return null;
  if (centre === 3 ? Math.abs(fwd[2] - m) > tol : fwd[2] < m - tol) return null;
  if (Math.abs(bl - m) > tol) return null;
  // the outer dark runs of a corner square end at a light quiet zone; an alignment square has none, so its runs may go on
  if (centre === 3) {
    if (Math.abs(bdk - m) > tol) return null;
  } else if (bdk < m - tol) {
    return null;
  }
  // the centre of the dark run, in samples from the start (the start is the middle of its pixel)
  const off = (fwd[0] - bd - 1) / 2;
  return { x: sx + ux * off, y: sy + uy * off, m };
}

// Finder candidates: centres of corner squares, found on rows and checked on the column and the row through them.
function findFinders(dark, width, height) {
  const runs = new Int32Array(width + 1), starts = new Int32Array(width + 1), colors = new Uint8Array(width + 1);
  const groups = [];
  for (let y = 0; y < height && groups.length < MAX_GROUPS; y++) {
    const n = rowRuns(dark, width, y, runs, starts, colors);
    for (let i = 0; i + 4 < n; i++) {
      if (!colors[i]) continue;
      const total = runs[i] + runs[i + 1] + runs[i + 2] + runs[i + 3] + runs[i + 4];
      const m = total / 7;
      if (m < 1) continue;
      const tol = TOLERANCE * m;
      if (Math.abs(runs[i] - m) > tol || Math.abs(runs[i + 1] - m) > tol || Math.abs(runs[i + 3] - m) > tol || Math.abs(runs[i + 4] - m) > tol) continue;
      if (Math.abs(runs[i + 2] - 3 * m) > tol) continue;
      const centreX = starts[i + 2] + runs[i + 2] / 2;   // the centre run, in pixels from the picture's left edge
      const near = groups.find((g) => Math.hypot(g.x - centreX, g.y - (y + 0.5)) < 2 * g.m);
      if (near) {
        near.n++;
        continue;
      }
      const down = probe(dark, width, height, centreX, y + 0.5, 0, 1, 3);
      if (!down) continue;
      const across = probe(dark, width, height, down.x, down.y, 1, 0, 3);
      if (!across) continue;
      const found = { x: across.x, y: across.y, m: (down.m + across.m) / 2, n: 1 };
      const again = groups.find((g) => Math.hypot(g.x - found.x, g.y - found.y) < 2 * g.m);
      if (again) again.n++;
      else groups.push(found);
    }
  }
  return groups;
}

// Triples of corner squares that could be one code: the two shorter sides meet at a right angle and the legs are of
// equal length within perspective. The module size is not known yet (a turned code's rows are longer), so the size
// is checked once it is measured.
function cornerSets(groups) {
  const best = groups.filter((g) => g.n >= MIN_HITS).sort((a, b) => b.n - a.n).slice(0, 8);
  const sets = [];
  for (let i = 0; i < best.length; i++) {
    for (let j = i + 1; j < best.length; j++) {
      for (let k = j + 1; k < best.length; k++) {
        const three = [best[i], best[j], best[k]];
        const ms = three.map((p) => p.m);
        if (Math.max(...ms) / Math.min(...ms) > 1.6) continue;
        const m = (ms[0] + ms[1] + ms[2]) / 3;
        const sides = [[0, 1, 2], [0, 2, 1], [1, 2, 0]].map(([a, b, corner]) => ({ corner, len: Math.hypot(three[a].x - three[b].x, three[a].y - three[b].y) }));
        sides.sort((p, q) => p.len - q.len);
        const [short1, short2, longest] = sides;
        const c = longest.corner;
        const cos = (short1.len ** 2 + short2.len ** 2 - longest.len ** 2) / (2 * short1.len * short2.len);
        if (Math.abs(cos) > 0.35) continue;
        const legRatio = short1.len / short2.len;
        if (legRatio < 0.5) continue;
        const score = Math.abs(cos) + (1 - legRatio);
        sets.push({ score, corner: three[c], others: [three[(c + 1) % 3], three[(c + 2) % 3]], m });
      }
    }
  }
  sets.sort((p, q) => p.score - q.score);
  return sets.slice(0, MAX_TRIPLES).map((s) => ({ tl: s.corner, a: s.others[0], b: s.others[1], m: s.m }));
}

// ---- the grid: perspective, format, data --------------------------------------------------------------------

function decodeCorners(dark, width, height, { tl, a, b }) {
  // in the picture's own direction the top-right corner is clockwise from the top-left one (a camera does not mirror a code)
  const cross = (a.x - tl.x) * (b.y - tl.y) - (a.y - tl.y) * (b.x - tl.x);
  const [tr, bl] = cross > 0 ? [a, b] : [b, a];
  return attempt(() => decodeOrientation(dark, width, height, tl, tr, bl));
}

// The module size is measured along the code's own lines, from each corner square, through its centre.
function decodeOrientation(dark, width, height, tl, tr, bl) {
  const lu = Math.hypot(tr.x - tl.x, tr.y - tl.y), lv = Math.hypot(bl.x - tl.x, bl.y - tl.y);
  const axes = { ux: (tr.x - tl.x) / lu, uy: (tr.y - tl.y) / lu, vx: (bl.x - tl.x) / lv, vy: (bl.y - tl.y) / lv };
  const { ux, uy, vx, vy } = axes;
  const along = [
    probe(dark, width, height, tl.x, tl.y, ux, uy, 3),
    probe(dark, width, height, tl.x, tl.y, vx, vy, 3),
    probe(dark, width, height, tr.x, tr.y, -ux, -uy, 3),
    probe(dark, width, height, bl.x, bl.y, -vx, -vy, 3),
  ];
  const sizes = along.filter(Boolean).map((p) => p.m);
  if (sizes.length < 2) return null;
  const m = sizes.reduce((sum, value) => sum + value, 0) / sizes.length;
  // the module sizes at the corners tell how the picture leans; without all four the guess stays affine
  if (along.every(Boolean)) {
    axes.ratios = { ru: along[2].m / along[0].m, rv: along[3].m / along[1].m };
  }
  const span = (lu + lv) / 2 / m;
  // a code is 21 to 117 modules across: 14 to 110 between the centres of its corner squares; the size is measured
  // to a few per cent, so the limits are wider than that
  if (span < 12 || span > 130) return null;
  return decodeGrid(dark, width, height, tl, tr, bl, m, axes);
}

function decodeGrid(dark, width, height, tl, tr, bl, m, axes) {
  const span = (Math.hypot(tr.x - tl.x, tr.y - tl.y) + Math.hypot(bl.x - tl.x, bl.y - tl.y)) / 2;
  const estimate = Math.round((span / m + 7 - 17) / 4);
  const versions = [];
  for (let v = estimate - 2; v <= estimate + 2; v++) if (v >= MIN_VERSION && v <= MAX_VERSION) versions.push(v);
  if (!versions.length) return null;
  // where the alignment squares may be: one search for all versions, since the picture is the same for each
  const guessed = versions.reduce((best, v) => (Math.abs(v - estimate) < Math.abs(best - estimate) ? v : best), versions[0]);
  const aligns = guessed >= 2
    ? attempt(() => findAlignments(dark, width, height, fourthCorner(tl, tr, bl, 17 + 4 * guessed, null), m, axes, ALIGN_KEEP)) ?? []
    : [];
  const grids = [];
  for (const v of versions) {
    const made = attempt(() => gridsFor(dark, width, height, tl, tr, bl, v, m, axes, aligns)) ?? [];
    grids.push(...made);
  }
  grids.sort((p, q) => p.score - q.score);
  // the best two by timing lines and alignment square; a version 1 code's grids all differ only in the fourth corner,
  // so all of them are tried, and the error correction picks the right one
  const ranked = grids.filter((g) => g.v > 1).slice(0, 2).concat(grids.filter((g) => g.v === 1));
  for (const grid of ranked) {
    const text = attempt(() => decodeAt(dark, width, height, grid));
    if (text !== null) return text;
  }
  return null;
}

// The share of the timing modules that do not match the grid: dark on the even modules, along row 6 and column 6.
function timingMismatch(dark, width, height, H, N) {
  let bad = 0, total = 0;
  for (let i = 8; i <= N - 9; i++) {
    total += 2;
    if (moduleBit(dark, width, height, H, i, 6) !== (i % 2 === 0 ? 1 : 0)) bad++;
    if (moduleBit(dark, width, height, H, 6, i) !== (i % 2 === 0 ? 1 : 0)) bad++;
  }
  return total ? bad / total : 1;
}

// The map from module coordinates to the picture for one corner set, with the fourth corner given.
function mapFor(tl, tr, bl, N, four) {
  return homography(
    [[3.5, 3.5], [N - 3.5, 3.5], [3.5, N - 3.5], [N - 6.5, N - 6.5]],
    [[tl.x, tl.y], [tr.x, tr.y], [bl.x, bl.y], [four.x, four.y]],
  );
}

// Where the code's bottom-right corner is in the picture, from the three corners. The map from modules to pixels is
// a homography, and a module's size is in proportion to its depth (w): the module sizes at the ends of the two edges
// give w's two unknown terms, and the three corners give the rest. Without the sizes, the map is affine.
function fourthCorner(tl, tr, bl, N, ratios) {
  const A = 3.5, B = N - 3.5;
  let g = 0, h = 0;
  if (ratios) {
    const { ru, rv } = ratios;
    const a11 = A - ru * B, a12 = A - ru * A, r1 = ru - 1;
    const a21 = A - rv * A, a22 = A - rv * B, r2 = rv - 1;
    const det = a11 * a22 - a12 * a21;
    if (Math.abs(det) > 1e-9) {
      g = (r1 * a22 - a12 * r2) / det;
      h = (a11 * r2 - a21 * r1) / det;
    }
  }
  // x * (g u + h v + 1) = a u + b v + c for the three corners, and the same for y
  const rows = [[A, A, tl], [B, A, tr], [A, B, bl]];
  const M = rows.map(([u, v]) => [u, v, 1]);
  const xs = rows.map(([u, v, p]) => p.x * (g * u + h * v + 1));
  const ys = rows.map(([u, v, p]) => p.y * (g * u + h * v + 1));
  const X = solve(M, xs), Y = solve(M, ys);
  const u = N - 6.5, w = g * u + h * u + 1;
  if (!X || !Y || Math.abs(w) < 1e-9) return { x: tl.x + (tr.x - tl.x) + (bl.x - tl.x), y: tl.y + (tr.y - tl.y) + (bl.y - tl.y) };
  return { x: (X[0] * u + X[1] * u + X[2]) / w, y: (Y[0] * u + Y[1] * u + Y[2]) / w };
}

// The alignment squares near where the corners put the fourth corner, nearest first, probed along the code's axes.
function findAlignments(dark, width, height, at, moduleSize, { ux, uy, vx, vy }, limit) {
  const R = Math.ceil(ALIGN_SEARCH * moduleSize);
  const found = [];
  const x0 = Math.floor(at.x), y0 = Math.floor(at.y);
  for (let y = y0 - R; y <= y0 + R; y++) {
    for (let x = x0 - R; x <= x0 + R; x++) {
      if (x < 0 || y < 0 || x >= width || y >= height || !dark[y * width + x]) continue;
      const across = probe(dark, width, height, x + 0.5, y + 0.5, ux, uy, 1);
      if (!across || Math.abs(across.m - moduleSize) > 0.5 * moduleSize) continue;
      const down = probe(dark, width, height, across.x, across.y, vx, vy, 1);
      if (!down || Math.abs(down.m - moduleSize) > 0.5 * moduleSize) continue;
      if (found.some((f) => Math.hypot(f.x - down.x, f.y - down.y) < 0.5 * moduleSize)) continue;
      found.push({ x: down.x, y: down.y, d: Math.hypot(down.x - at.x, down.y - at.y) });
    }
  }
  found.sort((p, q) => p.d - q.d);
  return found.slice(0, limit);
}

// The grids of one version: each candidate for the fourth corner (the predicted one; the alignment squares; for
// version 1, a grid of offsets around the prediction). A candidate whose format words do not read as valid is dropped
// first, which is cheap; the others are scored by the timing lines and the alignment square.
function gridsFor(dark, width, height, tl, tr, bl, v, moduleSize, axes, aligns) {
  const N = 17 + 4 * v;
  const predicted = fourthCorner(tl, tr, bl, N, axes.ratios);
  const candidates = [{ x: predicted.x, y: predicted.y, found: false }];
  if (v >= 2) {
    for (const at of aligns) candidates.push({ ...at, found: true });
  } else {
    const { ux, uy, vx, vy } = axes;
    for (let j = -CORNER_REACH; j <= CORNER_REACH; j++) {
      for (let i = -CORNER_REACH; i <= CORNER_REACH; i++) {
        if (!i && !j) continue;
        const di = i * CORNER_STEP * moduleSize, dj = j * CORNER_STEP * moduleSize;
        candidates.push({ x: predicted.x + di * ux + dj * vx, y: predicted.y + di * uy + dj * vy, found: false });
      }
    }
  }
  const grids = [];
  for (const four of candidates) {
    const H = mapFor(tl, tr, bl, N, four);
    if (!H) continue;
    const [a, b] = formatCopies((x, y) => moduleBit(dark, width, height, H, x, y), N);
    if (Math.min(nearestFormatDistance(a), nearestFormatDistance(b)) > FORMAT_GATE) continue;
    grids.push({ v, N, H, score: gridScore(dark, width, height, H, N), found: four.found });
  }
  return grids;
}

// The share of the modules that do not fit the grid: the timing lines, and for version 2 and up the alignment square
// (dark at its edge and centre, light between).
function gridScore(dark, width, height, H, N) {
  const timingTotal = 2 * (N - 16);
  let bad = timingMismatch(dark, width, height, H, N) * timingTotal;
  let total = timingTotal;
  if (N >= 25) {
    const c = N - 7;
    for (let dy = -2; dy <= 2; dy++) {
      for (let dx = -2; dx <= 2; dx++) {
        total++;
        const ring = Math.max(Math.abs(dx), Math.abs(dy));
        if (moduleBit(dark, width, height, H, c + dx, c + dy) !== (ring === 1 ? 0 : 1)) bad++;
      }
    }
  }
  return total ? bad / total : 1;
}

function homography(src, dst) {
  const A = [], rhs = [];
  for (let i = 0; i < 4; i++) {
    const [u, v] = src[i], [x, y] = dst[i];
    A.push([u, v, 1, 0, 0, 0, -u * x, -v * x]); rhs.push(x);
    A.push([0, 0, 0, u, v, 1, -u * y, -v * y]); rhs.push(y);
  }
  const p = solve(A, rhs);
  return p;
}

function solve(A, b) {
  const n = b.length;
  const M = A.map((row, i) => [...row, b[i]]);
  for (let c = 0; c < n; c++) {
    let pivot = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(M[r][c]) > Math.abs(M[pivot][c])) pivot = r;
    if (Math.abs(M[pivot][c]) < 1e-9) return null;
    [M[c], M[pivot]] = [M[pivot], M[c]];
    for (let r = 0; r < n; r++) {
      if (r === c) continue;
      const f = M[r][c] / M[c][c];
      for (let k = c; k <= n; k++) M[r][k] -= f * M[c][k];
    }
  }
  return M.map((row, i) => row[n] / row[i]);
}

// The dark or light value of one module: the majority of nine points inside it, so a little noise and blur do not count.
function moduleBit(dark, width, height, H, x, y) {
  let count = 0;
  for (const du of OFFSETS) {
    for (const dv of OFFSETS) {
      const u = x + 0.5 + du, v = y + 0.5 + dv;
      const w = H[6] * u + H[7] * v + 1;
      const X = Math.floor((H[0] * u + H[1] * v + H[2]) / w);
      const Y = Math.floor((H[3] * u + H[4] * v + H[5]) / w);
      if (X >= 0 && Y >= 0 && X < width && Y < height && dark[Y * width + X]) count++;
    }
  }
  return count >= 5 ? 1 : 0;
}

// The modules that are not data: the corner squares with their separators and format, the timing lines, the
// alignment squares and the version blocks.
function functionMap(N, v) {
  const fn = new Uint8Array(N * N);
  const mark = (x0, y0, w, h) => {
    for (let y = Math.max(0, y0); y < Math.min(N, y0 + h); y++) {
      for (let x = Math.max(0, x0); x < Math.min(N, x0 + w); x++) fn[y * N + x] = 1;
    }
  };
  mark(0, 0, 9, 9);
  mark(N - 8, 0, 8, 9);
  mark(0, N - 8, 9, 8);
  mark(0, 6, N, 1);
  mark(6, 0, 1, N);
  const pos = alignmentPositions(v);
  const last = pos.length - 1;
  pos.forEach((ay, i) => pos.forEach((ax, j) => {
    const corner = (i === 0 && j === 0) || (i === 0 && j === last) || (i === last && j === 0);
    if (!corner) mark(ax - 2, ay - 2, 5, 5);
  }));
  if (v >= 7) {
    mark(N - 11, 0, 3, 6);
    mark(0, N - 11, 6, 3);
  }
  return fn;
}

// Where the alignment squares' centres are (ISO/IEC 18004, Annex E), from the first at 6 to the last at size - 7.
function alignmentPositions(v) {
  if (v === 1) return [];
  const count = Math.floor(v / 7) + 2;
  const size = v * 4 + 17;
  const step = v === 32 ? 26 : Math.floor((v * 4 + count * 2 + 1) / (count * 2 - 2)) * 2;
  const out = new Array(count);
  out[0] = 6;
  for (let i = count - 1, pos = size - 7; i >= 1; i--, pos -= step) out[i] = pos;
  return out;
}

const functionMaps = new Map();
function functionFor(N, v) {
  if (!functionMaps.has(v)) functionMaps.set(v, functionMap(N, v));
  return functionMaps.get(v);
}

// The total codewords of a version: the modules that carry data, in whole bytes.
function totalCodewords(v) {
  let raw = (16 * v + 128) * v + 64;
  if (v >= 2) {
    const count = Math.floor(v / 7) + 2;
    raw -= (25 * count - 10) * count - 55;
    if (v >= 7) raw -= 36;
  }
  return Math.floor(raw / 8);
}

function maskBit(mask, x, y) {
  switch (mask) {
    case 0: return (x + y) % 2 === 0;
    case 1: return y % 2 === 0;
    case 2: return x % 3 === 0;
    case 3: return (x + y) % 3 === 0;
    case 4: return (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0;
    case 5: return ((x * y) % 2) + ((x * y) % 3) === 0;
    case 6: return (((x * y) % 2) + ((x * y) % 3)) % 2 === 0;
    default: return ((((x + y) % 2) + ((x * y) % 3)) % 2) === 0;
  }
}

// The two copies of the format word, as 15 bits each (bit i is the i-th position of the list).
function formatCopies(sample, N) {
  const a = [[8, 0], [8, 1], [8, 2], [8, 3], [8, 4], [8, 5], [8, 7], [8, 8], [7, 8], [5, 8], [4, 8], [3, 8], [2, 8], [1, 8], [0, 8]];
  const b = [];
  for (let i = 0; i < 8; i++) b.push([N - 1 - i, 8]);
  for (let i = 8; i < 15; i++) b.push([8, N - 15 + i]);
  const word = (list) => list.reduce((acc, [x, y], i) => acc | (sample(x, y) << i), 0);
  return [word(a), word(b)];
}

function decodeAt(dark, width, height, { v, N, H }) {
  const sample = (x, y) => moduleBit(dark, width, height, H, x, y);
  // the format: 15 bits, twice; one copy must be a valid format word
  const [formatA, formatB] = formatCopies(sample, N);
  const format = bestFormat(formatA) ?? bestFormat(formatB);
  if (!format) return null;
  if (v >= 7) {
    const version = bestVersion(sample, N);
    if (version !== v) return null;
  }
  const ecl = LEVEL_OF_FORMAT_BITS[format.data >> 3];
  const mask = format.data & 7;
  const total = totalCodewords(v);
  const fn = functionFor(N, v);
  // the data: up and down in pairs of columns, from the right, the timing column skipped
  const bytes = new Uint8Array(total);
  let bit = 0;
  const limit = total * 8;
  for (let right = N - 1; right >= 1 && bit < limit; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < N && bit < limit; vert++) {
      for (let j = 0; j < 2 && bit < limit; j++) {
        const x = right - j;
        const upward = ((right + 1) & 2) === 0;
        const y = upward ? N - 1 - vert : vert;
        if (fn[y * N + x]) continue;
        const value = sample(x, y) ^ (maskBit(mask, x, y) ? 1 : 0);
        if (value) bytes[bit >> 3] |= 0x80 >> (bit & 7);
        bit++;
      }
    }
  }
  if (bit < limit) return null;
  const data = correctAndSplit(bytes, v, ecl);
  if (!data) return null;
  return parseData(data, v);
}

// The version word (versions 7 and up): the code's own version, from one of its two copies.
function bestVersion(sample, N) {
  const word = (get) => {
    let w = 0;
    for (let i = 0; i < 18; i++) w |= get(i) << i;
    return w;
  };
  const a = word((i) => sample(N - 11 + (i % 3), Math.floor(i / 3)));
  const b = word((i) => sample(Math.floor(i / 3), N - 11 + (i % 3)));
  for (const w of [a, b]) {
    let best = null, bestD = 4;
    for (const [known, version] of VERSION_WORDS) {
      const d = popcount(known ^ w);
      if (d < bestD) { bestD = d; best = version; }
    }
    if (best !== null) return best;
  }
  return null;
}

// How many bits the nearest valid format word differs in.
function nearestFormatDistance(bits) {
  let best = 15;
  for (const { word } of FORMAT_WORDS) best = Math.min(best, popcount(word ^ bits));
  return best;
}

// The format word nearest to the bits read, when it is within the 3 bit errors the code can correct.
function bestFormat(bits) {
  let best = null, bestD = 4;
  for (const { word, data } of FORMAT_WORDS) {
    const d = popcount(word ^ bits);
    if (d < bestD) { bestD = d; best = { data }; }
  }
  return best;
}

// Splits the codewords into their error-correction blocks, corrects each, and returns the data bytes in order.
function correctAndSplit(codewords, v, ecl) {
  const per = EC_PER_BLOCK[ecl][v];
  const blocks = EC_BLOCKS[ecl][v];
  const total = codewords.length;
  const short = Math.floor(total / blocks);
  const longCount = total % blocks;
  const shortCount = blocks - longCount;
  const lengths = [], dataLengths = [];
  for (let b = 0; b < blocks; b++) {
    const len = b < shortCount ? short : short + 1;
    lengths.push(len);
    dataLengths.push(len - per);
  }
  const grid = lengths.map((len) => new Uint8Array(len));
  let pos = 0;
  const maxData = Math.max(...dataLengths);
  for (let i = 0; i < maxData; i++) {
    for (let b = 0; b < blocks; b++) if (i < dataLengths[b]) grid[b][i] = codewords[pos++];
  }
  for (let i = 0; i < per; i++) {
    for (let b = 0; b < blocks; b++) grid[b][dataLengths[b] + i] = codewords[pos++];
  }
  const out = [];
  for (let b = 0; b < blocks; b++) {
    if (!correctBlock(grid[b], per)) return null;
    for (let i = 0; i < dataLengths[b]; i++) out.push(grid[b][i]);
  }
  return Uint8Array.from(out);
}

// Reed-Solomon, the roots 1, a, a^2 ... (ISO/IEC 18004): syndromes, Berlekamp-Massey, Chien search, Forney. Corrects
// in place; false when the block cannot be made clean, so no text comes from it.
function correctBlock(block, ecc) {
  const n = block.length;
  const S = new Uint8Array(ecc);
  let clean = true;
  for (let i = 0; i < ecc; i++) {
    let s = 0;
    for (let k = 0; k < n; k++) s = gfMul(s, GF_EXP[i]) ^ block[k];
    S[i] = s;
    if (s) clean = false;
  }
  if (clean) return true;
  let C = [1], B = [1], L = 0, shift = 1, bCoef = 1;
  for (let i = 0; i < ecc; i++) {
    let d = S[i];
    for (let j = 1; j <= L; j++) d ^= gfMul(C[j] || 0, S[i - j]);
    if (d === 0) {
      shift++;
      continue;
    }
    const T = C.slice();
    const coef = gfMul(d, gfInv(bCoef));
    while (C.length < B.length + shift) C.push(0);
    for (let j = 0; j < B.length; j++) C[j + shift] ^= gfMul(coef, B[j]);
    if (2 * L <= i) {
      L = i + 1 - L;
      B = T;
      bCoef = d;
      shift = 1;
    } else {
      shift++;
    }
  }
  if (2 * L > ecc) return false;
  const positions = [];
  for (let k = 0; k < n; k++) {
    const p = n - 1 - k;
    const xInv = GF_EXP[(255 - (p % 255)) % 255];
    let sum = 0, xp = 1;
    for (let j = 0; j <= L; j++) {
      sum ^= gfMul(C[j] || 0, xp);
      xp = gfMul(xp, xInv);
    }
    if (sum === 0) positions.push(k);
  }
  if (positions.length !== L) return false;
  // Omega = S * Lambda mod x^ecc
  const omega = new Uint8Array(ecc);
  for (let i = 0; i < ecc; i++) {
    let s = 0;
    for (let j = 0; j <= i && j < C.length; j++) s ^= gfMul(C[j] || 0, S[i - j]);
    omega[i] = s;
  }
  for (const k of positions) {
    const p = n - 1 - k;
    const X = GF_EXP[p % 255];
    const xInv = GF_EXP[(255 - (p % 255)) % 255];
    let num = 0, xp = 1;
    for (let i = 0; i < ecc; i++) {
      num ^= gfMul(omega[i], xp);
      xp = gfMul(xp, xInv);
    }
    let den = 0;
    xp = 1;
    for (let i = 1; i <= L; i += 2) {
      den ^= gfMul(C[i] || 0, xp);
      xp = gfMul(xp, gfMul(xInv, xInv));
    }
    if (den === 0) return false;
    block[k] ^= gfMul(X, gfMul(num, gfInv(den)));
  }
  for (let i = 0; i < ecc; i++) {
    let s = 0;
    for (let k = 0; k < n; k++) s = gfMul(s, GF_EXP[i]) ^ block[k];
    if (s) return false;
  }
  return true;
}

const ALNUM = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:';

// The segments of the data: numeric, alphanumeric, byte (UTF-8 only) and the end. Anything else is refused: null.
function parseData(bytes, v) {
  const total = bytes.length * 8;
  let pos = 0;
  const read = (count) => {
    if (pos + count > total) throw new Error('short');
    let value = 0;
    for (let i = 0; i < count; i++, pos++) value = value * 2 + ((bytes[pos >> 3] >> (7 - (pos & 7))) & 1);
    return value;
  };
  const out = [];
  const sizeBits = (small, middle, large) => (v <= 9 ? small : v <= 26 ? middle : large);
  while (total - pos >= 4) {
    const mode = read(4);
    if (mode === 0) break;
    if (mode === 7) {
      const first = read(8);
      let eci;
      if ((first & 0x80) === 0) eci = first;
      else if ((first & 0xc0) === 0x80) eci = ((first & 0x3f) << 8) | read(8);
      else if ((first & 0xe0) === 0xc0) eci = ((first & 0x1f) << 16) | read(16);
      else return null;
      if (eci !== 26) return null;
      continue;
    }
    if (mode === 1) {
      let count = read(sizeBits(10, 12, 14));
      while (count >= 3) {
        const value = read(10);
        if (value > 999) return null;
        out.push(...digits(value, 3));
        count -= 3;
      }
      if (count === 2) {
        const value = read(7);
        if (value > 99) return null;
        out.push(...digits(value, 2));
      } else if (count === 1) {
        const value = read(4);
        if (value > 9) return null;
        out.push(...digits(value, 1));
      }
    } else if (mode === 2) {
      let count = read(sizeBits(9, 11, 13));
      while (count >= 2) {
        const value = read(11);
        if (value >= 45 * 45) return null;
        out.push(ALNUM.charCodeAt(Math.floor(value / 45)), ALNUM.charCodeAt(value % 45));
        count -= 2;
      }
      if (count === 1) {
        const value = read(6);
        if (value >= 45) return null;
        out.push(ALNUM.charCodeAt(value));
      }
    } else if (mode === 4) {
      const count = read(sizeBits(8, 16, 16));
      for (let i = 0; i < count; i++) out.push(read(8));
    } else {
      return null;   // kanji, FNC1 and structured append are not read
    }
  }
  if (out.length === 0) return null;
  // the text is UTF-8 (fatal: an invalid byte sequence is no code)
  return new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(out));
}

function digits(value, count) {
  const out = [];
  for (let i = 0; i < count; i++) out.unshift(48 + (value % 10)), value = Math.floor(value / 10);
  return out;
}
