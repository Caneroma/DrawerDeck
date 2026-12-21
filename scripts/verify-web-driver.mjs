// Drives the web client in headless Chromium through the Chrome DevTools Protocol.
// Runs inside the Docker image made by scripts/verify-web.sh (Node 22, built-ins only).
// Nothing here is part of the repository's npm or test tooling.
//
// Env: CDP_PORT, APP_URL (https://127.0.0.1:<port>/), PAIR_URL (phase "pair" only),
//      PHASE ("pair" or "layout"), SHOT_DIR, SIZES ("390x844 ..."), ROUTES ("usage ...").
// Output: one line per check, "CHECK pass|fail <name>: <detail>". Exit 1 on any failure.

import { writeFile } from 'node:fs/promises';

const env = process.env;
const CDP = `http://127.0.0.1:${env.CDP_PORT}`;
const APP = env.APP_URL;
const PHASE = env.PHASE;
const SHOT_DIR = env.SHOT_DIR;
const SIZES = (env.SIZES || '390x844').split(/\s+/);
const ROUTES = (env.ROUTES || 'usage').split(/\s+/);
const results = [];
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function connect() {
  for (let attempt = 0; attempt < 60; attempt++) {
    try {
      const targets = await (await fetch(`${CDP}/json/list`)).json();
      const page = targets.find((target) => target.type === 'page');
      if (page) {
        const ws = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          ws.onopen = resolve;
          ws.onerror = () => reject(new Error('websocket failed'));
        });
        return ws;
      }
    } catch {
      // Chromium is still starting.
    }
    await sleep(500);
  }
  throw new Error('Chromium did not open a debugging page');
}

const ws = await connect();
let nextId = 1;
const pending = new Map();
ws.onmessage = (message) => {
  const msg = JSON.parse(message.data);
  if (!msg.id) return;
  const waiter = pending.get(msg.id);
  pending.delete(msg.id);
  if (msg.error) waiter.reject(new Error(msg.error.message));
  else waiter.resolve(msg.result);
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });

const evaluate = async (expression) => {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.text || 'evaluate failed');
  return result.result.value;
};

async function waitFor(expression, timeoutMs = 20000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    try {
      if (await evaluate(expression)) return true;
    } catch {
      // The page may be navigating.
    }
    await sleep(150);
  }
  return false;
}

const sentFrames = () => evaluate('(window.__sent || []).length');
const inputFrames = () => evaluate('(window.__input || []).length');

async function viewport(size) {
  const [width, height] = size.split('x').map(Number);
  await send('Emulation.setDeviceMetricsOverride', {
    width, height, deviceScaleFactor: 1, mobile: width < 700,
  });
}

async function go(hash) {
  await send('Page.navigate', { url: `${APP}${hash}` });
  await waitFor('document.readyState === "complete"', 10000);
  await sleep(600);
}

async function centreOf(selector) {
  return evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    if (!node) return null;
    node.scrollIntoView({ block: 'center', inline: 'center' });
    const r = node.getBoundingClientRect();
    return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
  })()`);
}

async function click(selector) {
  const point = await centreOf(selector);
  if (!point) throw new Error(`no element ${selector}`);
  for (const type of ['mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button: 'left', clickCount: 1 });
  }
}

async function rectOf(selector) {
  return evaluate(`(() => {
    const node = document.querySelector(${JSON.stringify(selector)});
    if (!node) return null;
    node.scrollIntoView({ block: 'center', inline: 'center' });
    const r = node.getBoundingClientRect();
    return { left: r.left, top: r.top, right: r.right, bottom: r.bottom, width: r.width, height: r.height };
  })()`);
}

// A touch-typed pointer stream, the shape a phone's finger produces (pointerType touch).
async function touch(type, points) {
  await send('Input.dispatchTouchEvent', { type, touchPoints: points });
}

async function shot(route, size) {
  const data = await send('Page.captureScreenshot', { format: 'png' });
  await writeFile(`${SHOT_DIR}/web-${route}-${size}.png`, Buffer.from(data.data, 'base64'));
}

async function check(name, fn) {
  try {
    const detail = await fn();
    results.push({ name, ok: true });
    console.log(`CHECK pass ${name}: ${detail ?? 'ok'}`);
  } catch (error) {
    results.push({ name, ok: false });
    console.log(`CHECK fail ${name}: ${error.message}`);
  }
}

const expect = (condition, message) => {
  if (!condition) throw new Error(message);
};

// Records what the page sends over its WebSocket, so input checks can see frames leave.
// An InputEvent is the Envelope oneof field 19 (wire 2), so its tag byte 0x9a (154) only appears
// in an input frame; counting it lets input checks ignore the periodic ping/watch traffic.
const RECORD_SENDS = `(() => {
  window.__sent = [];
  window.__input = [];
  const send = WebSocket.prototype.send;
  WebSocket.prototype.send = function (data) {
    let bytes = null;
    if (data && typeof data.byteLength === 'number') bytes = new Uint8Array(data);
    else if (typeof data === 'string') bytes = new TextEncoder().encode(data);
    if (bytes) {
      window.__sent.push(bytes.length);
      if (bytes.includes(154)) window.__input.push(Array.from(bytes));
    }
    return send.call(this, data);
  };
})();`;

await send('Page.enable');
await send('Runtime.enable');
await send('Page.addScriptToEvaluateOnNewDocument', { source: RECORD_SENDS });
await viewport('390x844');

if (PHASE === 'pair') {
  await check('pairing completes with the browser link', async () => {
    await send('Page.navigate', { url: env.PAIR_URL });
    expect(await waitFor('!!document.querySelector(".home-page")', 25000), 'no home after pairing');
    return 'home shown';
  });

  await check('usage renders data', async () => {
    await go('/#/usage');
    expect(await waitFor('/\\d+\\s?%/.test(document.body.innerText)', 15000), 'no percentage on usage');
    return 'percentages shown';
  });

  await check('system renders data', async () => {
    await go('/#/system');
    expect(await waitFor('/\\d+(\\.\\d+)?\\s?(%|°|GB|MHz|GHz|W)/.test(document.body.innerText)', 15000), 'no PC readings');
    return 'readings shown';
  });

  await check('a macro runs', async () => {
    await go('/#/macros');
    expect(await waitFor('document.querySelectorAll(".macro-key").length > 0', 15000), 'no macro keys');
    const before = await sentFrames();
    await click('.macro-key');
    expect(await waitFor(`(window.__sent || []).length > ${before}`, 5000), 'run request not sent');
    return 'run request sent';
  });

  await check('media shows simulated data and the wheel changes volume', async () => {
    await go('/#/media');
    // Wait for live media data, not just the readout element: a real percentage means the
    // page is laid out and the wheel is enabled before the drag starts.
    expect(await waitFor('/\\d+%/.test(document.querySelector(".media-volume-value")?.textContent ?? "")', 15000), 'no volume readout');
    await sleep(150);
    const title = await evaluate('(document.querySelector(".media-title") || {}).textContent || ""');
    expect(title.trim().length > 0, 'no simulated track title');
    const volumeBefore = await evaluate('document.querySelector(".media-volume-value").textContent');
    // Read fresh coordinates from the wheel itself, after the page has settled, so the
    // pointerdown lands on the drag surface.
    const point = await centreOf('.wheel');
    expect(point, 'no volume wheel');
    // A toast from an earlier macro run sits at the foot of the screen, where the wheel is on a phone,
    // and takes pointer events for up to 6 s. Wait until the wheel itself is under the drag start.
    const hitsWheel = `(() => {
      const wheel = document.querySelector('.wheel');
      const hit = document.elementFromPoint(${point.x}, ${point.y});
      return !!hit && wheel.contains(hit);
    })()`;
    const hitsWheelNow = await waitFor(hitsWheel, 12000);
    const coveredBy = await evaluate(`(document.elementFromPoint(${point.x}, ${point.y}) || {}).className || 'nothing'`);
    expect(hitsWheelNow, `drag start covered by ${coveredBy}`);
    // The wheel is a horizontal drag surface, so drag it across.
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', buttons: 1, clickCount: 1 });
    for (let step = 1; step <= 16; step++) {
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x + step * 16, y: point.y, button: 'left', buttons: 1 });
      await sleep(40);
    }
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x + 256, y: point.y, button: 'left', buttons: 0, clickCount: 1 });
    const moved = await waitFor(`document.querySelector(".media-volume-value").textContent !== ${JSON.stringify(volumeBefore)}`, 8000);
    expect(moved, `volume stayed at ${volumeBefore}`);
    return `volume ${volumeBefore} then ${await evaluate('document.querySelector(".media-volume-value").textContent')}`;
  });

  await check('keyboard sends text', async () => {
    await go('/#/keyboard');
    expect(await waitFor('!!document.querySelector(".keyboard-text")', 15000), 'no text field');
    const before = await sentFrames();
    await click('.keyboard-text');
    await send('Input.insertText', { text: 'hi' });
    await click('.keyboard-send');
    expect(await waitFor(`(window.__sent || []).length > ${before}`, 5000), 'no input frame sent');
    return 'input frame sent';
  });

  await check('touchpad sends pointer events', async () => {
    await go('/#/touchpad');
    expect(await waitFor('!!document.querySelector(".touchpad-pad")', 15000), 'no touchpad');
    const before = await inputFrames();
    const point = await centreOf('.touchpad-pad');
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', clickCount: 1 });
    for (let step = 1; step <= 5; step++) {
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: point.x + step * 12, y: point.y + step * 4, button: 'left' });
      await sleep(30);
    }
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: point.x + 60, y: point.y + 20, button: 'left', clickCount: 1 });
    expect(await waitFor(`(window.__input || []).length > ${before}`, 5000), 'no pointer frame sent');
    return 'pointer frames sent';
  });

  await check('touchpad drag that leaves the pad still sends (capture holds)', async () => {
    await go('/#/touchpad');
    expect(await waitFor('!!document.querySelector(".touchpad-pad")', 15000), 'no touchpad');
    const before = await inputFrames();
    const point = await centreOf('.touchpad-pad');
    const rect = await rectOf('.touchpad-pad');
    // Press inside the pad, drag well outside its bounds, then release outside: with pointer
    // capture the moves must still reach the pad and leave as pointer frames.
    await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: point.x, y: point.y, button: 'left', buttons: 1, clickCount: 1 });
    const outside = { x: rect.right + 80, y: rect.bottom + 80 };
    for (let step = 1; step <= 6; step++) {
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: outside.x + step * 8, y: outside.y + step * 8, button: 'left', buttons: 1 });
      await sleep(30);
    }
    await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: outside.x + 48, y: outside.y + 48, button: 'left', buttons: 0, clickCount: 1 });
    expect(await waitFor(`(window.__input || []).length > ${before}`, 5000), 'no pointer frame sent while outside the pad');
    return 'frames sent while dragging outside the pad';
  });

  await check('touchpad touch stream sends pointer frames', async () => {
    await go('/#/touchpad');
    expect(await waitFor('!!document.querySelector(".touchpad-pad")', 15000), 'no touchpad');
    const before = await inputFrames();
    const point = await centreOf('.touchpad-pad');
    await touch('touchStart', [{ x: point.x, y: point.y, id: 1, radiusX: 6, radiusY: 6, force: 1 }]);
    for (let step = 1; step <= 5; step++) {
      await touch('touchMove', [{ x: point.x + step * 10, y: point.y + step * 5, id: 1, radiusX: 6, radiusY: 6, force: 1 }]);
      await sleep(30);
    }
    await touch('touchEnd', []);
    expect(await waitFor(`(window.__input || []).length > ${before}`, 5000), 'no pointer frame sent from the touch stream');
    return 'touch frames sent';
  });

  await check('touchpad touch with a finger-sized contact sends pointer frames', async () => {
    await go('/#/touchpad');
    expect(await waitFor('!!document.querySelector(".touchpad-pad")', 15000), 'no touchpad');
    // Record the contact geometry Chrome reports for the finger so the check can show it.
    await evaluate(`(() => { window.__down = []; document.addEventListener('pointerdown', (e) => window.__down.push({ type: e.pointerType, width: e.width, height: e.height }), { once: false, capture: true }); })()`);
    const before = await inputFrames();
    const point = await centreOf('.touchpad-pad');
    // A finger reports a contact radius around 20 px (width/height ~40), the size Chrome gives a
    // real finger on a phone, not the 6 px the synthetic stream above used.
    await touch('touchStart', [{ x: point.x, y: point.y, id: 1, radiusX: 20, radiusY: 20, force: 1 }]);
    for (let step = 1; step <= 5; step++) {
      await touch('touchMove', [{ x: point.x + step * 10, y: point.y + step * 5, id: 1, radiusX: 20, radiusY: 20, force: 1 }]);
      await sleep(30);
    }
    await touch('touchEnd', []);
    const reported = await evaluate('(window.__down || [])');
    expect(await waitFor(`(window.__input || []).length > ${before}`, 5000), `no pointer frame sent from a finger-sized contact (down reported ${JSON.stringify(reported)})`);
    return `finger reported ${JSON.stringify(reported)} and frames were sent`;
  });

  await check('home shows the grouped cards and the settings row', async () => {
    await go('/#/');
    expect(await waitFor('document.querySelectorAll(".home-card").length === 4', 15000), 'not four home cards');
    const titles = await evaluate('[...document.querySelectorAll(".home-card-title")].map((node) => node.textContent).join(",")');
    expect(titles === 'Monitor,Buttons,Media,Input', `home cards are "${titles}"`);
    const href = await evaluate('document.querySelector(".home-settings-row")?.getAttribute("href")');
    expect(href === '#/settings', `settings row href is "${href}"`);
    const header = await evaluate('!!document.querySelector(".home-header .home-pc")');
    expect(header, 'no PC name in the home header');
    return 'Monitor, Buttons, Media, Input and the settings row';
  });

  await check('group header shows the selected segment and back link', async () => {
    for (const [route, label] of [['keyboard', 'Keyboard'], ['touchpad', 'Touchpad']]) {
      await go(`/#/${route}`);
      expect(await waitFor('!!document.querySelector(".group-header .group-segment[aria-current=\\"page\\"]")', 10000), `no selected segment on ${route}`);
      const state = await evaluate(`(() => {
        const header = document.querySelector('.group-header');
        const back = header && header.querySelector('.group-back');
        const current = header && header.querySelector('.group-segment[aria-current="page"]');
        if (!header || !back || !current) return null;
        const r = header.getBoundingClientRect();
        const c = current.getBoundingClientRect();
        return {
          title: (header.querySelector('.group-title') || {}).textContent || '',
          backHref: back.getAttribute('href'),
          backLabel: back.getAttribute('aria-label'),
          current: current.textContent,
          inView: c.left >= r.left - 1 && c.right <= r.right + 1,
        };
      })()`);
      expect(state, `no group header on ${route}`);
      expect(state.title === 'Input', `${route} group title is "${state.title}"`);
      expect(state.backHref === '#/', `${route} back link is "${state.backHref}"`);
      expect(state.backLabel === 'Back', `${route} back label is "${state.backLabel}"`);
      expect(state.current === label, `${route} selected segment is "${state.current}"`);
      expect(state.inView, `${route} segment is out of view`);
    }
    return 'Keyboard and Touchpad segments selected with a Back link';
  });

  await check('theme switch applies', async () => {
    await go('/#/settings');
    expect(await waitFor('!!document.querySelector(".dropdown-trigger")', 15000), 'no theme menu');
    const before = await evaluate('document.documentElement.dataset.theme');
    await click('.dropdown-trigger');
    expect(await waitFor('document.querySelectorAll(".menu-item").length > 1', 5000), 'theme menu did not open');
    await click('.menu-item:nth-child(2)');
    expect(await waitFor(`document.documentElement.dataset.theme !== ${JSON.stringify(before)}`, 5000), 'theme did not change');
    const changed = await evaluate('document.documentElement.dataset.theme');
    // Put the first theme back so the screenshots below show the default palette.
    await go('/#/settings');
    await click('.dropdown-trigger');
    expect(await waitFor('document.querySelectorAll(".menu-item").length > 1', 5000), 'theme menu did not reopen');
    await click('.menu-item:nth-child(1)');
    expect(await waitFor(`document.documentElement.dataset.theme === ${JSON.stringify(before)}`, 5000), 'default theme not restored');
    return `theme ${before} then ${changed}, restored`;
  });

  await check('full screen button toggles', async () => {
    await go('/#/');
    expect(await waitFor('!!document.querySelector("#fullscreen-toggle") && !document.querySelector("#fullscreen-toggle").hidden', 10000), 'full screen button hidden');
    await click('#fullscreen-toggle');
    expect(await waitFor('!!document.fullscreenElement', 5000), 'did not enter full screen');
    await click('#fullscreen-toggle');
    expect(await waitFor('!document.fullscreenElement', 5000), 'did not leave full screen');
    return 'entered and left';
  });

  await check('reload keeps the pairing', async () => {
    await send('Page.reload');
    expect(await waitFor('!!document.querySelector(".home-page")', 15000), 'pairing screen after reload');
    expect(!(await evaluate('!!document.querySelector("#pair-link")')), 'pairing link shown after reload');
    return 'still paired';
  });

  for (const size of SIZES) {
    await viewport(size);
    for (const route of ROUTES) {
      await go(route === 'home' ? '/#/' : `/#/${route}`);
      await sleep(400);
      await shot(route, size);
    }
  }
}

if (PHASE === 'layout') {
  await check('the page list follows the PC layout after reconnect', async () => {
    await go('/#/');
    expect(await waitFor('!!document.querySelector(".home-page")', 20000), 'no home after reconnect');
    const hasMedia = await evaluate('!!document.querySelector(\'.home-card[data-group="media"]\')');
    expect(!hasMedia, 'media card still shown after the PC turned it off');
    return 'media removed from the home';
  });

  await check('forget clears the pairing in this browser', async () => {
    await go('/#/settings');
    expect(await waitFor('!!document.querySelector(".forget button, .forget .button, .forget")', 15000), 'no forget control');
    await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.trim() === 'Forget this PC'); b.click(); })()`);
    expect(await waitFor('[...document.querySelectorAll("button")].some((x) => x.textContent.trim() === "Forget")', 5000), 'no confirmation');
    await evaluate(`(() => { const b = [...document.querySelectorAll('button')].find((x) => x.textContent.trim() === 'Forget'); b.click(); })()`);
    expect(await waitFor('!!document.querySelector("#pair-link")', 10000), 'pairing screen not shown');
    return 'back to the pairing screen';
  });
}

ws.close();
const failed = results.filter((result) => !result.ok).length;
console.log(`SUMMARY ${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
