import { shownDeviceName } from "../../public/js/core/messages.js";
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  browserDeviceName,
  withoutSuffix,
  closeReasonText,
  pairRefusalWord,
  parsePairingInput,
  parseRetryAfterSeconds,
  reconnectDelayMs,
  requestErrorText,
} from "../../public/js/core/messages.js";

const TOKEN = "ab".repeat(32);

test("pairing input accepts the browser link, a bare token and spaces", () => {
  assert.equal(parsePairingInput(`https://192.168.1.20:47653/#pair=${TOKEN}`), TOKEN);
  assert.equal(parsePairingInput(`#pair=${TOKEN}`), TOKEN);
  assert.equal(parsePairingInput(`  ${TOKEN.toUpperCase()}  `), TOKEN);
});

test("pairing input rejects anything that is not a token", () => {
  assert.equal(parsePairingInput(""), null);
  assert.equal(parsePairingInput(null), null);
  assert.equal(parsePairingInput("https://example.com/"), null);
  assert.equal(parsePairingInput(`https://host/#pair=${"ab".repeat(31)}`), null);
  assert.equal(parsePairingInput(`https://host/#pair=${"zz".repeat(32)}`), null);
  assert.equal(parsePairingInput("https://host/#/usage"), null);
});

test("browser device names say what the device is, and end with the short suffix the browser keeps", () => {
  const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148 Safari";
  assert.equal(browserDeviceName(IPHONE, "3fa9"), "iPhone (3fa9)");
  assert.equal(browserDeviceName(IPHONE), "iPhone");
  assert.equal(
    browserDeviceName("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148", "3fa9"),
    "iPad (3fa9)",
  );
  // an iPad in desktop mode says Macintosh and has touch points
  const IPAD_DESKTOP = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Safari";
  assert.equal(browserDeviceName(IPAD_DESKTOP, "3fa9", { touchPoints: 5 }), "iPad (3fa9)");
  assert.equal(browserDeviceName(IPAD_DESKTOP, "3fa9", { touchPoints: 0 }), "Mac (3fa9)");
  // Android: the model from the user agent, else the model the browser gives, else phone or tablet
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Chrome/120 Mobile", "3fa9"),
    "Pixel 9 (3fa9)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 14; CPH2649 Build/UP1A.231005.007; wv) AppleWebKit/537.36 Chrome/120 Mobile", "f8bd"),
    "CPH2649 (f8bd)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/120 Mobile", "3fa9"),
    "Android phone (3fa9)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 Safari", "3fa9"),
    "SM-X710 (3fa9)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 13; wv) AppleWebKit/537.36", "00ff"),
    "Android tablet (00ff)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/120 Mobile", "3fa9", { model: "Pixel 7" }),
    "Pixel 7 (3fa9)",
  );
  // an Android tablet on the desktop site says Linux and has a finger as its main pointer
  const TABLET_DESKTOP = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/120 Safari";
  assert.equal(browserDeviceName(TABLET_DESKTOP, "3fa9", { touchPoints: 5, coarse: true }), "Android tablet (3fa9)");
  assert.equal(browserDeviceName(TABLET_DESKTOP, "3fa9", { touchPoints: 0, coarse: false }), "Linux PC (3fa9)");
  assert.equal(browserDeviceName("Mozilla/5.0 (Windows NT 10.0; Win64; x64)", "3fa9"), "Windows PC (3fa9)");
  assert.equal(browserDeviceName("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)", "3fa9"), "Mac (3fa9)");
  assert.equal(browserDeviceName("Mozilla/5.0 (X11; CrOS x86_64 15633.69.0)", "3fa9"), "Chromebook (3fa9)");
  assert.equal(browserDeviceName("", "3fa9"), "Device (3fa9)");
  // at most 64 characters, and the suffix is never cut off
  const longModel = `Mozilla/5.0 (Linux; Android 14; ${"M".repeat(200)}) Chrome/120 Mobile`;
  const long = browserDeviceName(longModel, "3fa9");
  assert.ok(long.length <= 64 && long.endsWith(" (3fa9)"), long);
  assert.ok(browserDeviceName("x".repeat(300), "3fa9").endsWith(" (3fa9)"));
});

test("two iPhones get two names, and the same browser keeps the same name with its suffix", () => {
  const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile/15E148 Safari";
  assert.notEqual(browserDeviceName(IPHONE, "3fa9"), browserDeviceName(IPHONE, "71c0"));
  assert.equal(browserDeviceName(IPHONE, "3fa9"), browserDeviceName(IPHONE, "3fa9"));
});

test("the name without its suffix is what the device shows on its wait page", () => {
  assert.equal(withoutSuffix("Pixel 9 (3fa9)"), "Pixel 9");
  assert.equal(withoutSuffix("iPhone"), "iPhone");
  assert.equal(withoutSuffix("Odd (name) (12)"), "Odd (name) (12)", "only four hex digits at the end are a suffix");
});

test("close codes map to short plain sentences", () => {
  assert.equal(closeReasonText(1006, false), "Could not reach the PC.");
  assert.equal(closeReasonText(1006, true), "Connection lost.");
  assert.equal(closeReasonText(1000, true), "The PC closed the connection.");
  assert.equal(closeReasonText(1008, true), "The PC refused this connection.");
  assert.equal(closeReasonText(1015, true), "Could not set up a secure connection.");
  assert.equal(closeReasonText(4999, true), "Connection lost.");
});

test("request errors prefer the host's message and fall back to the code", () => {
  assert.equal(requestErrorText("BUSY", "Macro is busy"), "Macro is busy");
  assert.equal(requestErrorText("PERMISSION_DENIED", ""), "This browser is not allowed to do that.");
  assert.equal(requestErrorText("NOT_CONNECTED"), "Not connected to the PC.");
  assert.equal(requestErrorText("UNKNOWN_CODE"), "The PC could not do that.");
  for (const code of ["PERMISSION_DENIED", "NOT_FOUND", "BUSY", "RATE_LIMITED", "LOST", "TIMEOUT"]) {
    assert.doesNotMatch(requestErrorText(code), /!|\u2014/, code);
  }
});

test("retry-after seconds come from the host's rate limit message", () => {
  assert.equal(parseRetryAfterSeconds("Refresh rate limited; try again in 42s."), 42);
  assert.equal(parseRetryAfterSeconds("Macro is busy"), null);
});

test("reconnect delays follow 1, 2, 4, 8, 15 seconds with jitter and a cap", () => {
  const full = [0, 1, 2, 3, 4, 5, 9].map((attempt) => reconnectDelayMs(attempt, 1));
  assert.deepEqual(full, [1000, 2000, 4000, 8000, 15000, 15000, 15000]);
  assert.equal(reconnectDelayMs(0, 0), 500);
  assert.equal(reconnectDelayMs(3, 0.5), 6000);
  assert.equal(reconnectDelayMs(-4, 1), 1000);
  assert.equal(reconnectDelayMs(2, Number.NaN), 2000);
  assert.equal(reconnectDelayMs(2, 2), 4000);
});

test("each reason the PC gives for a refused pairing becomes one short word for the screens", () => {
  assert.equal(pairRefusalWord("Pairing code invalid or expired"), "used");
  assert.equal(pairRefusalWord("Denied on host"), "refused");
  assert.equal(pairRefusalWord("No answer on the PC. Try again."), "no-answer");
  assert.equal(pairRefusalWord("Pairing failed"), "storage");
  assert.equal(pairRefusalWord(""), "refused", "a refusal without a reason is a refusal");
  assert.equal(pairRefusalWord("some other text"), "refused", "text the screens do not know is a refusal, never shown");
});

test("the name a device is shown with leaves out the four characters that pairing adds, and nothing else", () => {
  assert.equal(shownDeviceName("Pixel 9 (baab)"), "Pixel 9");
  assert.equal(shownDeviceName("Pixel 9 (BAAB)"), "Pixel 9", "hexadecimal digits in either case, as the PC reads them");
  assert.equal(shownDeviceName("Pixel 9 (work)"), "Pixel 9 (work)");
  assert.equal(shownDeviceName("Tab (2024x)"), "Tab (2024x)");
  assert.equal(shownDeviceName("Pixel 9 (baab) (beef)"), "Pixel 9 (baab)", "only the last suffix goes");
  assert.equal(shownDeviceName("Pixel 9"), "Pixel 9");
  assert.equal(shownDeviceName(""), "");
});
