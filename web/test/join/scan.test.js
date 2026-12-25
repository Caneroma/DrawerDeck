// The rules of "Scan code" that need no screen: which code is accepted and what happens to it, the words and times
// of the scan page, and which camera failure shows which page. Tested in join/model.js.
import { test } from "node:test";
import assert from "node:assert/strict";

import {
  NOT_THE_CODE,
  SCAN_GAP_MS,
  SCAN_NOTE_MS,
  cameraFailure,
  codeAction,
  isPrivateHost,
  scanBack,
} from "../../public/js/join/model.js";

const TOKEN = "0123456789abcdef".repeat(4);
const HERE = { host: "192.168.1.20:47653" };

test("a code with this page's own address and a valid pair pairs here", () => {
  assert.deepEqual(codeAction(`https://192.168.1.20:47653/#pair=${TOKEN}`, HERE), { kind: "pair" });
});

test("a code with another private address goes to that address", () => {
  const link = `https://192.168.1.31:47653/#pair=${TOKEN}`;
  assert.deepEqual(codeAction(link, HERE), { kind: "go", href: link });
  const local = `https://drawerdeck.local:47653/#pair=${TOKEN}`;
  assert.deepEqual(codeAction(local, HERE), { kind: "go", href: local });
});

test("anything else is not the code: no http, no public address, no pair, no link at all", () => {
  const refused = [
    `http://192.168.1.20:47653/#pair=${TOKEN}`,
    `https://example.com/#pair=${TOKEN}`,
    `https://8.8.8.8:47653/#pair=${TOKEN}`,
    "https://192.168.1.20:47653/",
    `https://192.168.1.20:47653/#pair=short`,
    "https://192.168.1.20:47653/?pair=" + TOKEN,
    "WIFI:T:WPA;S:home;P:secret;;",
    "",
    "not a link",
    "javascript:alert(1)",
  ];
  for (const text of refused) assert.deepEqual(codeAction(text, HERE), { kind: "no" }, text);
});

test("private addresses are the ones the home network uses, and a .local name", () => {
  for (const host of ["10.0.0.1", "172.16.0.1", "172.31.255.1", "192.168.0.5", "169.254.1.1", "127.0.0.1", "phone.local"]) {
    assert.equal(isPrivateHost(host), true, host);
  }
  for (const host of ["172.15.0.1", "172.32.0.1", "8.8.8.8", "example.com", "localhost", "[::1]"]) {
    assert.equal(isPrivateHost(host), false, host);
  }
});

test("the page's words and times: the refusal shows for 2 seconds, the camera tries at most 8 times a second", () => {
  assert.equal(NOT_THE_CODE, "This is not the code from DrawerDeck.");
  assert.equal(SCAN_NOTE_MS, 2000);
  assert.ok(SCAN_GAP_MS >= 125, "at most 8 tries a second");
});

test("a camera that is not allowed shows the permission page; a camera that is not there shows none", () => {
  assert.equal(cameraFailure("NotAllowedError"), "denied");
  assert.equal(cameraFailure("SecurityError"), "denied");
  assert.equal(cameraFailure("NotFoundError"), "none");
  assert.equal(cameraFailure("OverconstrainedError"), "none");
  assert.equal(cameraFailure("NotReadableError"), "none");
  assert.equal(cameraFailure(undefined), "none");
});

test("the device's Back ends the scan as Cancel does, also with no PC known; the entry a scan pushed is never a second step", () => {
  // a scan on screen, with the entry it pushed: Back leaves the scan and the join page shows
  assert.equal(scanBack({ scanning: "scan", entry: true, pairing: false }), "leave");
  assert.equal(scanBack({ scanning: "denied", entry: true, pairing: false }), "leave");
  assert.equal(scanBack({ scanning: "none", entry: true, pairing: false }), "leave");
  // a scan that ended with a code leaves its entry behind: Back takes it and does nothing else
  assert.equal(scanBack({ scanning: null, entry: true, pairing: false }), "none");
  // a link being connected keeps Back for its own cancel
  assert.equal(scanBack({ scanning: null, entry: true, pairing: true }), "pass");
  // no scan ever started: the page's Back goes on as before
  assert.equal(scanBack({ scanning: null, entry: false, pairing: false }), "pass");
});
