import { test } from "node:test";
import assert from "node:assert/strict";

import {
  browserDeviceName,
  closeReasonText,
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

test("browser device names say which kind of device is asking", () => {
  assert.equal(
    browserDeviceName("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari"),
    "Browser on iPhone",
  );
  assert.equal(browserDeviceName("Mozilla/5.0 (Linux; Android 15; Pixel 9)"), "Browser on Android (Pixel 9)");
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 14; CPH2649 Build/UP1A.231005.007; wv) AppleWebKit/537.36 Chrome/120 Mobile"),
    "Browser on Android (CPH2649)",
  );
  assert.equal(browserDeviceName("Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 Safari"), "Browser on Android (SM-X710)");
  assert.equal(browserDeviceName("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/120 Mobile"), "Browser on Android");
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/120 Mobile", "3fa9"),
    "Browser on Android (3fa9)",
  );
  assert.equal(
    browserDeviceName("Mozilla/5.0 (Linux; Android 13; wv) AppleWebKit/537.36", "00ff"),
    "Browser on Android (00ff)",
  );
  assert.equal(browserDeviceName("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari", "3fa9"), "Browser on iPhone");
  assert.equal(browserDeviceName("Mozilla/5.0 (Windows NT 10.0; Win64)"), "Browser on Windows");
  assert.equal(browserDeviceName("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)"), "Browser on Mac");
  assert.equal(browserDeviceName(""), "Web browser");
  assert.ok(browserDeviceName("x".repeat(300)).length <= 64);
  const longModel = `Mozilla/5.0 (Linux; Android 14; ${"M".repeat(200)}) Chrome/120`;
  assert.ok(browserDeviceName(longModel).length <= 64);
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
