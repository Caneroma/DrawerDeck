// Taps the buttons of the web client in headless Chromium, with real touches, at phone and tablet widths.
// For the mock states below: every visible, enabled button must be the element at its middle (or inside it), and
// after each tap that opens a sheet or a menu (its buttons tapped too), the sheet is dismissed by a tap beside it,
// and no part of the page may stay `inert` that was not inert before. One line per fault; exit 1 with any.
// Not part of `node --test`. Needs Playwright: PLAYWRIGHT_PATH=<the playwright package, as require() finds it>.
// Optional: CHROME_CHANNEL=chrome to use an installed Chrome.
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
let chromium;
try { ({ chromium } = require(process.env.PLAYWRIGHT_PATH || 'playwright')); }
catch { console.error('check-taps: set PLAYWRIGHT_PATH to the playwright package'); process.exit(2); }

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', 'web', 'public');
// Optional: STATES=a,b and WIDTHS=320,412 (comma lists) run a part.
const STATES = process.env.STATES?.split(',') ?? ['tiles', 'limits', 'timers', 'new-tiles', 'talk', 'mic-hears', 'row-full', 'conn-deck', 'steps-run', 'voice', 'mic-off', 'join-off', 'both-off', 'obs', 'games', 'alerts'];
const WIDTHS = process.env.WIDTHS?.split(',').map(Number) ?? [320, 360, 412, 1180];
const TYPES = { js: 'text/javascript', css: 'text/css', html: 'text/html', json: 'application/json', webmanifest: 'application/manifest+json', svg: 'image/svg+xml', png: 'image/png', woff2: 'font/woff2', ico: 'image/x-icon' };

const server = http.createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  const file = normalize(join(ROOT, path === '/' ? 'index.html' : path));
  if (!file.startsWith(ROOT)) { res.statusCode = 403; return res.end(); }
  try {
    res.setHeader('Content-Type', TYPES[extname(file).slice(1)] ?? 'application/octet-stream');
    res.end(await readFile(file));
  } catch { res.statusCode = 404; res.end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const base = `http://127.0.0.1:${server.address().port}`;

// helpers the page gets before its own scripts run
const INIT = `window.__tc = {
  n: 0,
  vis(b) { return !b.disabled && b.getAttribute('role') !== 'none' && getComputedStyle(b).visibility !== 'hidden' && b.getClientRects().length > 0 && !b.closest('[inert]'); },
  label(b) { return (b.getAttribute('aria-label') || b.textContent || b.tagName).trim().replace(/\\s+/g, ' ').slice(0, 40); },
  desc(e) { return e.tagName.toLowerCase() + (e.id ? '#' + e.id : '') + (typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().split(/\\s+/).join('.') : ''); },
  center(b) { const r = b.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; },
  list(top) {
    const root = top ? [...document.querySelectorAll('.sheet')].pop() : document;
    if (!root) return [];
    return [...root.querySelectorAll('button')].filter((b) => window.__tc.vis(b)).map((b) => {
      if (!b.dataset.tc) b.dataset.tc = 'b' + (++window.__tc.n);
      return { tc: b.dataset.tc, label: window.__tc.label(b) };
    });
  },
};`;

const faults = [];
const fault = (where, msg) => { faults.push(msg); console.log(`${where}: ${msg}`); };
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

const browser = await chromium.launch({ headless: true, channel: process.env.CHROME_CHANNEL || undefined });
let taps = 0, sheets = 0;

for (const state of STATES) {
  for (const w of WIDTHS) {
    const where = `${state} ${w}px`;
    const ctx = await browser.newContext({ viewport: { width: w, height: 800 }, isMobile: w < 900, hasTouch: true, deviceScaleFactor: 1 });
    await ctx.addInitScript(INIT);
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));

    const load = async () => {
      await page.goto(`${base}/?mock=1&mockState=${state}`, { waitUntil: 'load' });
      await wait(1800);
      return page.evaluate(() => [...document.querySelectorAll('[inert]')].map((e) => window.__tc.desc(e)));
    };
    await load();
    const overlays = () => page.evaluate(() => document.querySelectorAll('.sheet, .scrim, .catcher, .menu').length);
    const tapTc = async (tc) => {
      const at = await page.evaluate((t) => { const b = document.querySelector(`[data-tc="${t}"]`); if (!b || !window.__tc.vis(b)) return null; b.scrollIntoView({ block: 'center', inline: 'center' }); return window.__tc.center(b); }, tc);
      if (!at) return false;
      await page.touchscreen.tap(at.x, at.y);
      taps++;
      await wait(350);
      return true;
    };
    const dismiss = async () => {
      for (let k = 0; k < 4 && (await overlays()) > 0; k++) { await page.touchscreen.tap(4, 4); await wait(500); }
    };
    const extraInert = (before, now) => {
      const left = [...before];
      return now.filter((d) => { const i = left.indexOf(d); if (i >= 0) { left.splice(i, 1); return false; } return true; });
    };

    // 0. the geometry of the keys as the page lays them out: a tile's own face fills it (at least 90% of its width), and no
    // lamp (`.lamp`) lies over the mic's strip (`.mic-lamps`) or over a key's name (`.nm`)
    const geometry = await page.evaluate(() => {
      const r = (e) => e.getBoundingClientRect();
      const over = (a, b) => { const x = r(a), y = r(b); return x.left < y.right && y.left < x.right && x.top < y.bottom && y.top < x.bottom; };
      const shown = (e) => !e.hidden && e.getClientRects().length > 0 && getComputedStyle(e).display !== 'none';
      const out = [];
      for (const key of document.querySelectorAll('.key.own')) {
        const face = key.querySelector(':scope > .face');
        if (!shown(key) || !face || !shown(face)) continue;
        if (r(face).width < 0.9 * r(key).width) out.push(`the face of "${key.className.trim()}" is ${Math.round(r(face).width)} of ${Math.round(r(key).width)} px wide`);
      }
      const lamps = [...document.querySelectorAll('.new .lamp')].filter(shown);
      const strips = [...document.querySelectorAll('.new .mic-lamps')].filter(shown);
      const names = [...document.querySelectorAll('.new .key .nm')].filter(shown);
      for (const lamp of lamps) {
        for (const strip of strips) if (over(lamp, strip)) out.push('a lamp lies over the mic strip');
        // the words of a name, not its box: a name's block can be the full width of its key
        for (const nm of names) {
          const words = document.createRange();
          words.selectNodeContents(nm);
          const w = words.getBoundingClientRect();
          const l = r(lamp);
          if (w.width > 0 && l.left < w.right && w.left < l.right && l.top < w.bottom && w.top < l.bottom) out.push(`a lamp lies over the name "${nm.textContent.trim().slice(0, 30)}"`);
        }
      }
      // the faces of a voice tile (and its "+N") stay inside the tile's padding, at every width
      for (const faces of document.querySelectorAll('.new .vtile:not(.side):not(.small) .vfaces')) {
        const tile = faces.closest('.vtile');
        if (!shown(tile) || !shown(faces)) continue;
        const pad = getComputedStyle(tile);
        const left = r(tile).left + parseFloat(pad.borderLeftWidth) + parseFloat(pad.paddingLeft);
        const right = r(tile).right - parseFloat(pad.borderRightWidth) - parseFloat(pad.paddingRight);
        const circles = [...faces.querySelectorAll('.vface')];
        if (circles.length && (r(circles[0]).left < left - 0.5 || r(circles.at(-1)).right > right + 0.5)) {
          out.push(`the faces of the voice tile reach over its edge: ${Math.round(r(circles.at(-1)).right - right)} px past the padding`);
        }
      }
      // the name, the faces and each key of a voice tile do not lie over each other
      const box = (els) => { const rs = els.map(r); return { l: Math.min(...rs.map((x) => x.left)), r: Math.max(...rs.map((x) => x.right)), t: Math.min(...rs.map((x) => x.top)), b: Math.max(...rs.map((x) => x.bottom)) }; };
      for (const tile of document.querySelectorAll('.new .vtile:not(.side):not(.small)')) {
        if (!shown(tile)) continue;
        const parts = [];
        const head = tile.querySelector('.vhead');
        if (shown(head)) parts.push(['the name', box([head])]);
        const faces = [...tile.querySelectorAll('.vfaces .fw')].filter(shown);
        if (faces.length) parts.push(['the faces', box(faces)]);
        [...tile.querySelectorAll('.vbtns .vb')].filter(shown).forEach((k, i) => parts.push([`key ${i + 1}`, box([k])]));
        for (let i = 0; i < parts.length; i++) for (let j = i + 1; j < parts.length; j++) {
          const [a, x] = parts[i], [b, y] = parts[j];
          if (x.l < y.r - 0.5 && y.l < x.r - 0.5 && x.t < y.b - 0.5 && y.t < x.b - 0.5) out.push(`a voice tile: ${a} lies over ${b}`);
        }
      }
      return [...new Set(out)];
    });
    for (const g of geometry) fault(where, g);

    // 1. the hit test: each visible enabled button is the element at its middle (or inside it)
    const hits = await page.evaluate(() => [...document.querySelectorAll('button')].filter((b) => window.__tc.vis(b)).flatMap((b) => {
      // a key under the drawer's lip or at the edge is brought to the middle first; what still covers it then is a fault
      b.scrollIntoView({ block: 'center', inline: 'center' });
      const c = window.__tc.center(b);
      if (c.x < 0 || c.y < 0 || c.x >= innerWidth || c.y >= innerHeight) return [];
      const at = document.elementFromPoint(c.x, c.y);
      return at && (at === b || b.contains(at)) ? [] : [`"${window.__tc.label(b)}" is under ${at ? window.__tc.desc(at) : 'nothing'}`];
    }));
    for (const h of hits) fault(where, `key ${h}`);

    // 2. taps: each key, then the keys of the sheet it opened (a sheet that replaces another is part of this), then a tap beside each
    let i = 0;
    const keys = await page.evaluate(() => window.__tc.list(false));
    // the bar's rows (in `.dock`) are inert while its drawer is shut: the page's own state, not compared
    const inertNow = () => page.evaluate(() => [...document.querySelectorAll('[inert]')].filter((e) => !e.closest('.dock')).map((e) => window.__tc.desc(e)));
    while (i < keys.length) {
      const k = keys[i++];
      if (!(await page.evaluate((t) => !!document.querySelector(`[data-tc="${t}"]`), k.tc))) continue;
      // what is inert before the tap: the page's own state (e.g. the bar's rows when its drawer is shut) is not a fault
      const before = await inertNow();
      if (!(await tapTc(k.tc))) continue;
      if ((await overlays()) === 0) continue;
      sheets++;
      const kids = await page.evaluate(() => window.__tc.list(true));
      for (const kid of kids) {
        if ((await page.evaluate(() => document.querySelectorAll('.sheet').length)) === 0) break;
        await tapTc(kid.tc);
      }
      await dismiss();
      const left = await overlays();
      const extra = extraInert(before, await inertNow());
      if (left > 0) fault(where, `after "${k.label}" a sheet or menu stays open`);
      if (extra.length) {
        fault(where, `after "${k.label}" inert stays: ${extra.join(', ')}`);
        await load();   // the page comes back fresh; the keys after this one go on
        keys.splice(0, keys.length, ...(await page.evaluate(() => window.__tc.list(false))));
      }
    }
    // 3. one sheet replaces another in the same box, then is closed: the page's parts must not stay inert
    const stuck = await page.evaluate(async () => {
      const { sheet } = await import('/js/look/core.js');
      const box = document.createElement('div');
      box.innerHTML = '<p>page</p>';
      document.body.append(box);
      sheet(box, 'first', document.createTextNode('a'));
      const close = sheet(box, 'second', document.createTextNode('b'));
      close();
      await new Promise((r) => setTimeout(r, 900));
      const left = [...box.children].filter((c) => c.inert).map((c) => c.tagName.toLowerCase());
      box.remove();
      return left;
    });
    for (const t of stuck) fault(where, `a replaced sheet leaves the page inert: ${t}`);
    for (const e of [...new Set(errors)]) fault(where, `page error: ${e.slice(0, 160)}`);
    await ctx.close();
  }
}

await browser.close();
server.close();
console.log(`${STATES.length * WIDTHS.length} runs, ${taps} taps, ${sheets} sheets or menus opened, ${faults.length} faults`);
process.exitCode = faults.length ? 1 : 0;
