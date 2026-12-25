// Drives the web client in headless Chromium through the Chrome DevTools Protocol.
// Runs inside the Docker image made by scripts/verify-web.sh (Node 22, built-ins only).
// Nothing here is part of the repository's npm or test tooling.
//
// Env: CDP_PORT, APP_URL (https://127.0.0.1:<port>), PAIR_URL (the pairing link), USED_LINK (the same link, used
//      up by then), SHOT_DIR, SIZES ("412x785 ..."), CONTROL_DIR (files the script writes to ask the host runner
//      to stop or start deck-host, and the files it writes back).
// One browser session runs all the stages, because the page is served by the host: it is open while the host
// stops, so the box that says the PC does not answer can show.
//   pair: pairs this browser, presses a button, turns the volume by the keys, reads the PC page, then opens every
//         page at every size and takes a picture of each.
//   away: asks for the host to stop and waits for the box that says the PC does not answer.
//   back: asks for the host to start, waits for the page to come back, then Disconnect (the connect page), a used
//         link, and Scan code (its page with no camera).
// Output: one line per check, "CHECK pass|fail <name>: <detail>", then SUMMARY. Exit 1 on any failure.
// Page errors, console errors and answers of 400 or more are collected from the browser's events; each stage
// ends with a check on them.

import { access, writeFile } from 'node:fs/promises';

const env = process.env;
const CDP = `http://127.0.0.1:${env.CDP_PORT}`;
const APP = env.APP_URL;
const SHOT_DIR = env.SHOT_DIR;
const CONTROL = env.CONTROL_DIR;
const SIZES = (env.SIZES || '412x785').split(/\s+/);
const results = [];
const problems = [];
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function connect() {
  for (let attempt = 0; attempt < 60; attempt++) {
    try {
      const targets = await (await fetch(`${CDP}/json/list`)).json();
      const page = targets.find((target) => target.type === 'page');
      if (page) {
        const socket = new WebSocket(page.webSocketDebuggerUrl);
        await new Promise((resolve, reject) => {
          socket.onopen = resolve;
          socket.onerror = () => reject(new Error('websocket failed'));
        });
        return socket;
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

// While the PC is stopped (from the stop request until the page is back) the browser logs each refused
// reconnect; that is the expected result of stopping the PC, so those log lines are not counted.
let pcStopped = false;
const REFUSED_RECONNECT = /WebSocket connection to .* failed/;

// Keeps what the browser reports as a problem; the text is cut short.
function record(method, params) {
  const short = (text) => String(text ?? '').slice(0, 160);
  if (method === 'Runtime.exceptionThrown') {
    const details = params.exceptionDetails;
    problems.push(`page error: ${short(details.exception?.description ?? details.text)}`);
  } else if (method === 'Runtime.consoleAPICalled' && (params.type === 'error' || params.type === 'assert')) {
    problems.push(`console ${params.type}`);
  } else if (method === 'Log.entryAdded' && params.entry.level === 'error') {
    if (!(pcStopped && REFUSED_RECONNECT.test(params.entry.text))) problems.push(`console: ${short(params.entry.text)}`);
  } else if (method === 'Network.responseReceived' && params.response.status >= 400) {
    problems.push(`HTTP ${params.response.status} ${short(params.response.url)}`);
  }
}

ws.onmessage = (message) => {
  const msg = JSON.parse(message.data);
  if (msg.method) return record(msg.method, msg.params);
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

const exists = (name) => access(`${CONTROL}/${name}`).then(() => true, () => false);
async function waitForFile(name, timeoutMs) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    if (await exists(name)) return true;
    await sleep(150);
  }
  return false;
}

const expect = (condition, message) => {
  if (!condition) throw new Error(message);
};

// The element is on screen (a hidden page or sheet has no boxes).
const visible = (selector) =>
  `(() => { const n = document.querySelector(${JSON.stringify(selector)}); return !!n && n.getClientRects().length > 0; })()`;
const headingIs = (text) =>
  `[...document.querySelectorAll('.join h1')].some((h) => h.textContent === ${JSON.stringify(text)} && h.getClientRects().length > 0)`;
const textOf = (selector) => evaluate(`(document.querySelector(${JSON.stringify(selector)}) || {}).textContent || ''`);

// The centre of the first shown element that matches (and has the text, when one is given), scrolled into view.
// Elements in an inert panel (a page of buttons that is not open) are skipped.
const pointOf = (selector, text = null) => evaluate(`(() => {
  const want = ${JSON.stringify(text)};
  const node = [...document.querySelectorAll(${JSON.stringify(selector)})].find((n) =>
    n.getClientRects().length > 0 && !n.closest('[inert]') && (want === null || n.textContent.trim() === want));
  if (!node) return null;
  node.scrollIntoView({ block: 'center', inline: 'center' });
  const r = node.getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
})()`);

async function click(selector, text = null) {
  const point = await pointOf(selector, text);
  if (!point) throw new Error(`nothing shown for ${selector}${text ? ` "${text}"` : ''}`);
  for (const type of ['mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button: 'left', clickCount: 1 });
  }
}

async function key(name) {
  const code = { ArrowUp: 38, ArrowDown: 40 }[name];
  const params = { key: name, code: name, windowsVirtualKeyCode: code, nativeVirtualKeyCode: code };
  await send('Input.dispatchKeyEvent', { type: 'keyDown', ...params });
  await send('Input.dispatchKeyEvent', { type: 'keyUp', ...params });
}

let size = '';
async function viewport(next) {
  const [width, height] = next.split('x').map(Number);
  size = next;
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: width < 700 });
}

async function shot(name) {
  const data = await send('Page.captureScreenshot', { format: 'png' });
  await writeFile(`${SHOT_DIR}/web-${name}-${size}.png`, Buffer.from(data.data, 'base64'));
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

async function checkProblems(name) {
  await check(name, async () => {
    expect(problems.length === 0, `${problems.length} problem(s): ${problems.slice(0, 4).join(' | ')}`);
    return 'none';
  });
}

// The pages, each opened by its hash. On a tablet both touch views show at once and there is no segment row.
const PAGES = [
  { name: 'deck', hash: '#/', ready: '.p-deck', shown: '.p-deck' },
  { name: 'music', hash: '#/music', ready: '.p-music', shown: '.p-music' },
  { name: 'touchpad', hash: '#/touch', ready: '.p-touch', segment: 'Touchpad', shown: '.pad' },
  { name: 'keyboard', hash: '#/touch', ready: '.p-touch', segment: 'Keyboard', shown: '.kb' },
  { name: 'pc', hash: '#/pc', ready: '.p-pc', shown: '.p-pc' },
  { name: 'settings', hash: '#/settings', ready: '.sheet[aria-label="Settings"]', shown: '.sheet[aria-label="Settings"]' },
];

async function openPage(page) {
  await evaluate(`location.hash = ${JSON.stringify(page.hash)}`);
  expect(await waitFor(visible(page.ready), 10000), `${page.name} not shown`);
  if (page.segment && (await pointOf('.segrow button', page.segment))) await click('.segrow button', page.segment);
  expect(await waitFor(visible(page.shown), 10000), `${page.name} content not shown`);
  // a sheet from the page before (Settings) may still be on its way out: the picture waits for it
  if (page.name !== 'settings') {
    expect(await waitFor(`!${visible('.sheet')}`, 5000), `a sheet is still shown over ${page.name}`);
  }
}

await send('Page.enable');
await send('Runtime.enable');
await send('Log.enable');
await send('Network.enable');
await viewport(SIZES[0]);

// ---- pair
await check('pairing completes with the browser link', async () => {
  await send('Page.navigate', { url: env.PAIR_URL });
  expect(await waitFor(visible('.p-deck'), 25000), 'no Deck after pairing');
  return 'Deck shown';
});

await check('the Deck has buttons, and a press says Done', async () => {
  expect(await waitFor(`document.querySelectorAll('.grid .key').length > 0`, 15000), 'no buttons on the Deck');
  // the button the verify script writes to the data dir: it runs for about a second, because a run that ends
  // sooner shows "Sent" on the Deck, not "Done"
  const echo = `[...document.querySelectorAll('.grid .key')].find((k) => k.textContent.includes('Wait One Second') && !k.closest('[inert]'))`;
  expect(await waitFor(`!!${echo}`, 5000), 'no Wait One Second button');
  const point = await evaluate(`(() => { const k = ${echo}; k.scrollIntoView({ block: 'center', inline: 'center' }); const r = k.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`);
  for (const type of ['mousePressed', 'mouseReleased']) {
    await send('Input.dispatchMouseEvent', { type, x: point.x, y: point.y, button: 'left', clickCount: 1 });
  }
  const done = `[...document.querySelectorAll('.grid .key')].some((k) => k.textContent.includes('Done'))`;
  if (!(await waitFor(done, 8000))) {
    const info = await evaluate(`(() => { const k = ${echo}; const hit = document.elementFromPoint(${point.x}, ${point.y});
      return JSON.stringify({ key: k.className, text: k.textContent.trim(), hit: hit ? hit.className || hit.tagName : null,
        inKey: !!hit && k.contains(hit), say: (document.querySelector('.say') || {}).textContent || '' }); })()`);
    throw new Error(`no Done after the press: ${info.slice(0, 300)}`);
  }
  return 'Done shown';
});

await check('the volume wheel turns by the keys', async () => {
  await openPage(PAGES[1]);
  const ready = `document.querySelector('.wheel') && document.querySelector('.wheel').getAttribute('aria-disabled') !== 'true'
    && /%/.test(document.querySelector('.vol .val')?.textContent ?? '')`;
  expect(await waitFor(ready, 15000), 'volume not ready');
  const before = await textOf('.vol .val');
  await evaluate(`document.querySelector('.wheel').focus()`);
  await key('ArrowUp');
  expect(await waitFor(`document.querySelector('.vol .val').textContent !== ${JSON.stringify(before)}`, 8000), `volume stayed at ${before}`);
  return `volume ${before} then ${await textOf('.vol .val')}`;
});

await check('the music bar opens and shuts by its tab, and a shut bar is remembered after a reload', async () => {
  await openPage(PAGES[0]);
  expect(await waitFor(visible('.lip'), 10000), 'no music tab on the Deck');
  // the bar is at rest when its --shut is exactly 0 (open) or 1 (shut); the spring sets those last
  const shutAt = `document.querySelector('.dock').style.getPropertyValue('--shut') === '1'`;
  const openAt = `document.querySelector('.dock').style.getPropertyValue('--shut') === '0'`;
  expect(await waitFor(openAt, 3000), 'the bar is not open at first');
  await click('.lip');
  expect(await waitFor(shutAt, 4000), 'the bar did not shut');
  await click('.lip');
  expect(await waitFor(openAt, 4000), 'the bar did not open again');
  await click('.lip');
  expect(await waitFor(shutAt, 4000), 'the bar did not shut before the reload');
  await send('Page.reload');
  expect(await waitFor(visible('.p-deck'), 25000), 'no Deck after the reload');
  expect(await waitFor(`${shutAt} && document.querySelector('.lip') !== null`, 8000), 'a shut bar was not remembered after the reload');
  await click('.lip');
  expect(await waitFor(openAt, 4000), 'the bar did not open after the reload');
  return 'open, shut, open, shut kept across a reload, open again';
});

await check('the PC page shows readings', async () => {
  await openPage(PAGES[4]);
  const readings = `/\\d+(\\.\\d+)?\\s?(%|°|GB|MHz|GHz|W)/.test(document.querySelector('.p-pc').innerText)`;
  expect(await waitFor(readings, 15000), 'no PC readings');
  return 'readings shown';
});

for (const next of SIZES) {
  await check(`every page opens at ${next}`, async () => {
    await viewport(next);
    for (const page of PAGES) {
      await openPage(page);
      await shot(page.name);
    }
    return PAGES.map((page) => page.name).join(', ');
  });
}
await checkProblems('no page error, console error or HTTP 400+ while pairing and opening pages');

// ---- away
await viewport(SIZES[0]);
await openPage(PAGES[0]);
await check('the box says the PC does not answer once the host is stopped', async () => {
  pcStopped = true;
  await writeFile(`${CONTROL}/stop`, '');
  expect(await waitForFile('stopped', 15000), 'the host did not stop');
  const box = `[...document.querySelectorAll('.gone')].some((g) => g.getClientRects().length > 0 && g.textContent.includes('Your PC does not answer'))`;
  expect(await waitFor(box, 35000), 'no box after the PC stopped');
  await shot('away');
  return 'box shown';
});
await checkProblems('no page error, console error or HTTP 400+ while the PC is away');

// ---- back
await check('the page comes back when the host starts again', async () => {
  await writeFile(`${CONTROL}/restart`, '');
  expect(await waitForFile('started', 20000), 'the host did not start');
  const back = `${visible('.p-deck')} && !(document.querySelector('.gone') && document.querySelector('.gone').getClientRects().length)
    && !!document.querySelector('.link .dot') && !document.querySelector('.link .dot').classList.contains('off')`;
  expect(await waitFor(back, 30000), 'the Deck did not come back');
  pcStopped = false;
  return 'Deck shown, box gone';
});

await check('Disconnect returns to the connect page', async () => {
  await evaluate(`location.hash = '#/settings'`);
  expect(await waitFor(visible('.sheet .disc'), 10000), 'no Disconnect in Settings');
  await click('.sheet .disc');
  expect(await waitFor(`[...document.querySelectorAll('.sheet')].some((s) => s.textContent.includes('Disconnect from'))`, 5000), 'no question');
  await click('.sheet button:not(.disc)', 'Disconnect');
  expect(await waitFor(headingIs('Connect to your PC'), 10000), 'no connect page');
  await shot('connect');
  return 'connect page shown';
});

await check('a used link says so', async () => {
  await click('.join .field');
  await send('Input.insertText', { text: env.USED_LINK });
  await click('.join button', 'Connect');
  expect(await waitFor(headingIs('This code no longer works'), 10000), 'no used-link words');
  return 'This code no longer works';
});

await check('Scan code shows its page', async () => {
  await click('.join button', 'Scan code');
  const scanPages = ['Scan the code', 'The camera is not allowed', 'No camera found.'];
  const shownHeading = `([...document.querySelectorAll('.join h1')].find((h) => h.getClientRects().length > 0) || {}).textContent || ''`;
  expect(await waitFor(`${JSON.stringify(scanPages)}.includes(${shownHeading})`, 10000), 'no scan page');
  await shot('scan');
  return `${await evaluate(shownHeading)}`;
});
await checkProblems('no page error, console error or HTTP 400+ after the PC came back');

ws.close();
const failed = results.filter((result) => !result.ok).length;
console.log(`SUMMARY ${results.length - failed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
