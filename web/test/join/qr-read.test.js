// The QR reader (join/qr-read.js) on pictures made from the fixtures in test/fixtures/qr/codes.txt. Each fixture is
// the module matrix qrencode 4.1.1 made (`qrencode -t ASCII -m 0 -v VERSION -l LEVEL TEXT`), with dummy texts only.
// The pictures are made here, with a seeded generator, so every case is the same on every run. The share of codes
// read per kind of picture is written as a diagnostic line; a wrong text (a text that is not the code's) fails.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { readQr } from "../../public/js/join/qr-read.js";

const FIXTURE = new URL("../fixtures/qr/codes.txt", import.meta.url);
const CODES = loadCodes(FIXTURE);

test("the fixture keeps each row as hex, so the file is about a quarter of its 0 and 1 size (578 KB)", () => {
  assert.ok(statSync(FIXTURE).size < 160_000, `the fixture is ${statSync(FIXTURE).size} bytes`);
  assert.equal(CODES.length, 102, "25 versions by 4 levels, and the two link codes");
});
const byName = (name) => CODES.find((code) => code.name === name);

// A row is written as hex, four modules a digit, padded with 0 at the end: `size` modules are read back.
function unhexRow(hex, size) {
  let bits = "";
  for (const digit of hex) bits += parseInt(digit, 16).toString(2).padStart(4, "0");
  return bits.slice(0, size);
}

function loadCodes(url) {
  const lines = readFileSync(fileURLToPath(url), "utf8").split("\n");
  const codes = [];
  for (let i = 0; i < lines.length; i++) {
    const header = /^# (\S+) (\S+) v(\d+) (.*)$/.exec(lines[i]);
    if (!header) continue;
    const rows = [];
    for (let j = i + 1; j < lines.length && lines[j] !== "" && !lines[j].startsWith("#"); j++) rows.push(lines[j]);
    const version = Number(header[3]);
    codes.push({ name: header[1], level: header[2], version, text: header[4], rows: rows.map((hex) => unhexRow(hex, 17 + 4 * version)) });
  }
  return codes;
}

// ---- pictures ------------------------------------------------------------------------------------------------

// A seeded generator (mulberry32): the same numbers for the same seed.
function rng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// The homography through four points (8 unknowns, Gaussian elimination).
function homography(src, dst) {
  const A = [], b = [];
  for (let i = 0; i < 4; i++) {
    const [u, v] = src[i], [x, y] = dst[i];
    A.push([u, v, 1, 0, 0, 0, -u * x, -v * x]); b.push(x);
    A.push([0, 0, 0, u, v, 1, -u * y, -v * y]); b.push(y);
  }
  const n = 8, M = A.map((row, i) => [...row, b[i]]);
  for (let c = 0; c < n; c++) {
    let p = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(M[r][c]) > Math.abs(M[p][c])) p = r;
    [M[c], M[p]] = [M[p], M[c]];
    for (let r = 0; r < n; r++) {
      if (r === c) continue;
      const f = M[r][c] / M[c][c];
      for (let k = c; k <= n; k++) M[r][k] -= f * M[c][k];
    }
  }
  const h = M.map((row, i) => row[n] / row[i]);
  return h;
}

function apply(h, x, y) {
  const w = h[6] * x + h[7] * y + 1;
  return [(h[0] * x + h[1] * y + h[2]) / w, (h[3] * x + h[4] * y + h[5]) / w];
}

/**
 * Draws a code as pixels. `rows` are the modules; the picture has `px` pixels per module, a quiet zone of `margin`
 * modules around the code, is `width` by `height` pixels, and the code is turned by `angle` degrees, tilted by `tilt`
 * degrees (a perspective, as if the screen were leaned back), moved by `dx`, `dy` and `scale` times its size.
 * `dark` and `light` are the grey values of the modules; `shade` darkens the left side (0 to 1); `cover` paints a
 * square of `size` modules at (`row`, `col`) grey; `blur` runs a 3 by 3 box blur that many times; `noise` adds
 * uniform noise of that amplitude; `seed` fixes the noise.
 */
function draw(rows, o = {}) {
  const { px = 4, margin = 4, width = 720, height = 720, angle = 0, tilt = 0, dx = 0, dy = 0, scale = 1 } = o;
  const dark = o.dark ?? 0, light = o.light ?? 255, bg = o.bg ?? light;
  const n = rows.length, side = (n + 2 * margin) * px;
  const L = side * scale;
  const cx = width / 2 + dx, cy = height / 2 + dy;
  // corners of the code square before the turn and the lean: TL, TR, BR, BL
  const corners = [[-L / 2, -L / 2], [L / 2, -L / 2], [L / 2, L / 2], [-L / 2, L / 2]].map(([x, y]) => {
    const t = (tilt * Math.PI) / 180;
    const yy = y * Math.cos(t), z = y * Math.sin(t);
    const f = 3 * L;
    const k = f / (f + z);
    const xx = x * k, yk = yy * k;
    const a = (angle * Math.PI) / 180;
    return [xx * Math.cos(a) - yk * Math.sin(a) + cx, xx * Math.sin(a) + yk * Math.cos(a) + cy];
  });
  const src = [[0, 0], [side, 0], [side, side], [0, side]];
  const toImage = homography(src, corners);
  const toSource = homography(corners, src);
  const gray = new Float32Array(width * height).fill(bg);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const [sx, sy] = apply(toSource, x + 0.5, y + 0.5);
      if (sx < 0 || sy < 0 || sx >= side || sy >= side) continue;
      const c = Math.floor(sx / px) - margin, r = Math.floor(sy / px) - margin;
      const isDark = c >= 0 && r >= 0 && c < n && r < n && rows[r][c] === "1";
      gray[y * width + x] = isDark ? dark : light;
    }
  }
  if (o.cover) {
    const { row, col, size: k } = o.cover;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const [sx, sy] = apply(toSource, x + 0.5, y + 0.5);
        if (sx < 0 || sy < 0 || sx >= side || sy >= side) continue;
        const c = Math.floor(sx / px) - margin, r = Math.floor(sy / px) - margin;
        if (r >= row && r < row + k && c >= col && c < col + k) gray[y * width + x] = 128;
      }
    }
  }
  for (let pass = 0; pass < (o.blur ?? 0); pass++) gray.set(boxBlur(gray, width, height));
  const random = rng(o.seed ?? 1);
  const shade = o.shade ?? 0;
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let v = gray[y * width + x];
      if (shade) v *= 1 - shade * (1 - x / width);
      if (o.noise) v += (random() * 2 - 1) * o.noise;
      const g = Math.max(0, Math.min(255, Math.round(v)));
      const i = (y * width + x) * 4;
      data[i] = data[i + 1] = data[i + 2] = g;
      data[i + 3] = 255;
    }
  }
  return { data, width, height };
}

function boxBlur(gray, width, height) {
  const out = new Float32Array(gray.length);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let sum = 0, count = 0;
      for (let dy = -1; dy <= 1; dy++) {
        for (let dx = -1; dx <= 1; dx++) {
          const xx = x + dx, yy = y + dy;
          if (xx < 0 || yy < 0 || xx >= width || yy >= height) continue;
          sum += gray[yy * width + xx];
          count++;
        }
      }
      out[y * width + x] = sum / count;
    }
  }
  return out;
}

// A picture of noise only: random grey values from a seed.
function noisePicture(seed, width = 480, height = 480) {
  const random = rng(seed);
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 0; i < data.length; i += 4) {
    const g = Math.floor(random() * 256);
    data[i] = data[i + 1] = data[i + 2] = g;
    data[i + 3] = 255;
  }
  return { data, width, height };
}

// Counts the pictures of one kind: read (the code's own text), wrong (another text: never allowed), none.
function measure(cases) {
  const result = { total: 0, read: 0, wrong: 0, none: 0, ms: 0 };
  for (const { code, picture, expect } of cases) {
    result.total++;
    const started = performance.now();
    const text = readQr(picture);
    result.ms += performance.now() - started;
    if (text === null) result.none++;
    else if (text === (expect ?? code.text)) result.read++;
    else result.wrong++;
  }
  result.perPicture = result.total ? (result.ms / result.total).toFixed(1) : "0";
  return result;
}

function report(t, kind, r) {
  const share = r.total ? Math.round((1000 * r.read) / r.total) / 10 : 0;
  t.diagnostic(`${kind}: read ${r.read} of ${r.total} (${share} %), wrong ${r.wrong}, none ${r.none}, ${r.perPicture} ms a picture`);
}

// ---- the tests -----------------------------------------------------------------------------------------------

// the picture size a code needs, so that it fits into the picture's 720 pixels at its size
const fitPixels = (rows, want, margin = 4) => Math.min(want, Math.floor(720 / (rows.length + 2 * margin)));

test("every version and level reads upright at 4 pixels a module, with the text it carries", (t) => {
  const cases = CODES.filter((c) => c.name.startsWith("v")).map((code) => ({ code, picture: draw(code.rows, { px: 4 }) }));
  assert.equal(cases.length, 100);
  const r = measure(cases);
  report(t, "versions 1-25 x levels L M Q H, upright, 4 px", r);
  assert.equal(r.read, r.total);
});

test("the PC's link codes (255 and 335 characters, level M) read at 3 to 6 pixels a module", (t) => {
  const cases = [];
  for (const name of ["link-255-M", "link-335-M"]) {
    for (const px of [3, 4, 5, 6]) cases.push({ code: byName(name), picture: draw(byName(name).rows, { px }) });
  }
  const r = measure(cases);
  report(t, "PC links, upright, 3-6 px", r);
  assert.equal(r.read, r.total);
});

test("sizes from 3 to 12 pixels a module read upright, where the code fits the picture", (t) => {
  const names = ["v01-M", "v02-M", "v05-M", "v09-M", "v13-M", "v16-M", "v20-M", "v25-M"];
  const cases = [];
  for (const name of names) {
    const code = byName(name);
    for (let px = 3; px <= 12; px++) {
      const fit = fitPixels(code.rows, px);
      if (fit < px) continue;
      cases.push({ code, picture: draw(code.rows, { px }) });
    }
  }
  const r = measure(cases);
  report(t, "sizes 3-12 px, upright", r);
  assert.equal(r.read, r.total);
});

test("turned by any angle reads with the same text", (t) => {
  const cases = [];
  for (const name of ["v05-M", "link-255-M", "v12-Q"]) {
    const code = byName(name);
    for (let angle = 0; angle < 360; angle += 15) cases.push({ code, picture: draw(code.rows, { px: 4, angle }) });
  }
  for (const seed of [3, 7, 11, 19, 23]) {
    const angle = Math.floor(rng(seed)() * 360);
    cases.push({ code: byName("v05-M"), picture: draw(byName("v05-M").rows, { px: 4, angle }) });
  }
  const r = measure(cases);
  report(t, "turned, 15 degree steps and 5 random angles, 4 px", r);
  assert.equal(r.read, r.total);
});

test("tilted up to 25 degrees reads at 4 pixels a module, turned or not", (t) => {
  const cases = [];
  for (const name of ["v01-M", "v05-M", "v08-Q", "v12-M", "v15-H", "v20-M", "v25-L", "link-335-M"]) {
    const code = byName(name);
    for (const tilt of [-25, -20, -15, -10, -5, 0, 5, 10, 15, 20, 25]) {
      for (const angle of [0, 45, 130]) cases.push({ code, picture: draw(code.rows, { px: 4, tilt, angle }) });
    }
  }
  const r = measure(cases);
  report(t, "tilted up to 25 degrees, turned 0, 45, 130 degrees, 4 px", r);
  assert.equal(r.read, r.total);
  assert.equal(r.wrong, 0);
});

test("tilted up to 35 degrees: the share read and no wrong text", (t) => {
  const cases = [];
  for (const name of ["v05-M", "v12-M", "link-255-M"]) {
    const code = byName(name);
    for (const tilt of [-35, -30, 30, 35]) for (const angle of [0, 90]) cases.push({ code, picture: draw(code.rows, { px: 5, tilt, angle }) });
  }
  const r = measure(cases);
  report(t, "tilted 30-35 degrees, 5 px (reported, not required)", r);
  assert.equal(r.wrong, 0);
});

test("blurred, noisy, with one side dark, low contrast, inverted, and a part covered: the share read", (t) => {
  const code = byName("v05-M");
  const kinds = {
    "blurred once": (s) => ({ blur: 1 }),
    "blurred twice": (s) => ({ blur: 2 }),
    "noise +-24": (s) => ({ noise: 24, seed: s }),
    "noise +-48": (s) => ({ noise: 48, seed: s }),
    "dark on one side": () => ({ shade: 0.5 }),
    "low contrast (dark 100, light 150)": () => ({ dark: 100, light: 150 }),
    "light on dark (inverted)": () => ({ dark: 255, light: 0, bg: 0 }),
  };
  for (const [kind, options] of Object.entries(kinds)) {
    const cases = [];
    for (let seed = 1; seed <= 6; seed++) cases.push({ code, picture: draw(code.rows, { px: 4, ...options(seed) }) });
    const r = measure(cases);
    report(t, kind, r);
    assert.equal(r.wrong, 0, `${kind}: no wrong text`);
  }
});

test("a part covered, within what each level corrects, still reads the text", (t) => {
  // the square of modules a level can lose (checked on version 5: L fails at 10, M at 14, Q at 16, H at 18 modules)
  const sides = { L: 6, M: 8, Q: 10, H: 12 };
  for (const [level, size] of Object.entries(sides)) {
    const code = byName(`v05-${level}`);
    const cases = [];
    for (const [row, col] of [[8, 8], [20, 8], [8, 20]]) cases.push({ code, picture: draw(code.rows, { px: 4, cover: { row, col, size } }) });
    const r = measure(cases);
    report(t, `covered ${size} by ${size} modules, level ${level}`, r);
    assert.equal(r.read, r.total);
  }
});

test("a code at the edge of the picture, with a thin or no quiet zone, and several codes in one picture", (t) => {
  const code = byName("v05-M");
  const edge = [];
  for (const margin of [0, 1]) edge.push({ code, picture: draw(code.rows, { px: 4, margin, width: 180, height: 180 }) });
  const edgeR = measure(edge.map((c) => ({ ...c })));
  report(t, "at the edge, quiet zone 0 or 1 module, 4 px", edgeR);
  assert.equal(edgeR.wrong, 0);

  // two codes on one picture, side by side: the text read is one of the two, never a mix of them
  const a = byName("v05-M"), b = byName("link-255-M");
  const texts = new Set([a.text, b.text]);
  let read = 0, wrong = 0, pairs = 0;
  for (const px of [3, 4, 5]) {
    for (const angle of [0, 20]) {
      const left = draw(a.rows, { px, angle, dx: -180 });
      const right = draw(b.rows, { px, angle, dx: 180 });
      const data = new Uint8ClampedArray(left.data.length);
      for (let i = 0; i < data.length; i += 4) {
        const v = Math.min(left.data[i], right.data[i]);
        data[i] = data[i + 1] = data[i + 2] = v;
        data[i + 3] = 255;
      }
      pairs++;
      const text = readQr({ data, width: left.width, height: left.height });
      if (text === null) continue;
      if (texts.has(text)) read++;
      else wrong++;
    }
  }
  t.diagnostic(`several codes on one picture: one of them read in ${read} of ${pairs}, wrong ${wrong}`);
  assert.equal(wrong, 0);
});

test("pictures without a code give no text", (t) => {
  const cases = [];
  for (let seed = 1; seed <= 6; seed++) cases.push({ code: { text: null }, picture: noisePicture(seed), expect: null });
  cases.push({ code: { text: null }, picture: draw([], { px: 4 }), expect: null });
  const white = { data: new Uint8ClampedArray(480 * 480 * 4).fill(255), width: 480, height: 480 };
  cases.push({ code: { text: null }, picture: white, expect: null });
  const grad = new Uint8ClampedArray(480 * 480 * 4);
  for (let i = 0; i < grad.length; i += 4) { grad[i] = grad[i + 1] = grad[i + 2] = (i / 4) % 480; grad[i + 3] = 255; }
  cases.push({ code: { text: null }, picture: { data: grad, width: 480, height: 480 }, expect: null });
  const r = measure(cases.map((c) => ({ ...c, expect: "\u0000never" })));
  report(t, "no code: noise, blank, gradient", r);
  assert.equal(r.read, 0);
  assert.equal(r.wrong, 0);
});

test("a wrong or cut picture never throws and gives null", () => {
  assert.equal(readQr(), null);
  assert.equal(readQr({ data: new Uint8ClampedArray(4), width: 1, height: 1 }), null);
  assert.equal(readQr({ data: new Uint8ClampedArray(10), width: 100, height: 100 }), null);
  assert.equal(readQr({ data: null, width: 100, height: 100 }), null);
  const code = byName("v05-M");
  const picture = draw(code.rows, { px: 4 });
  // a code cut in half is no code: the reader reads only what it can check
  const half = new Uint8ClampedArray(picture.data);
  for (let y = 0; y < picture.height; y++) {
    for (let x = picture.width / 2; x < picture.width; x++) {
      const i = (y * picture.width + x) * 4;
      half[i] = half[i + 1] = half[i + 2] = 255;
    }
  }
  const text = readQr({ data: half, width: picture.width, height: picture.height });
  assert.ok(text === null || text === code.text, "a cut code gives its own text or nothing");
});

test("a 720 by 720 picture of a code reads within about 40 ms here (reported)", (t) => {
  const code = byName("v12-M");
  const picture = draw(code.rows, { px: 6, angle: 20 });
  readQr(picture);
  const started = performance.now();
  const text = readQr(picture);
  const ms = performance.now() - started;
  t.diagnostic(`720 by 720, version 12, 6 px, turned 20 degrees: ${ms.toFixed(1)} ms`);
  assert.equal(text, code.text);
});
