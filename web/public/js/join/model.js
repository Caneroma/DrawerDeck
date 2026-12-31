// The page for connecting, as data: which page shows, and the words on it. Pure: no DOM, no store. The page reads
// only the one-word reasons the connection gives (core/connection.js and core/messages.js), never a PC sentence.
// Tested in test/join/model.test.js. The rules of "Scan code" are at the end, tested in test/join/scan.test.js.
import { parsePairingInput, withoutSuffix } from "../core/messages.js";

export const AWAY_MS = 20000;
export const CONNECT_HASH = "#/connect";
// the pages that have a field to paste a link into
const PASTE_VIEWS = ["join", "used", "removed"];
// the reasons that only change the line under the field: no page of their own
const NOTE_ONLY_WORDS = ["bad-link", "unreachable", "browser"];

/** Whether the join page is on screen: no PC known, Connect again, or a link being connected. */
export function joinRoute({ hasPc, hash, pairing }) {
  return !hasPc || pairing === true || hash === CONNECT_HASH;
}

/**
 * The page to show. `word` is the last reason from the store (null when none). A wrong link or an unreachable PC keeps
 * the page the person was on, so that the field and its note stay where they were; `previous` is that page.
 */
export function joinView({ pairing = false, word = null, previous = "join" } = {}) {
  if (pairing) return "wait";
  if (word === "used") return "used";
  if (word === "refused" || word === "no-answer" || word === "storage") return "no";
  if (word === "removed") return "removed";
  if (NOTE_ONLY_WORDS.includes(word)) return PASTE_VIEWS.includes(previous) ? previous : "join";
  return "join";
}

/** The line under the field for a reason, or "" when there is none. */
export function noteFor(word) {
  switch (word) {
    case "bad-link":
      return "This is not a link from DrawerDeck.";
    case "unreachable":
      return "Your PC does not answer. Is it on, with DrawerDeck open, and in the same Wi-Fi?";
    case "browser":
      return "This browser could not pair.";
    default:
      return "";
  }
}

/** The line under the heading of the refused page. */
export function noText(word) {
  return word === "storage" ? "That did not work on the PC." : "Refuse was pressed there, or nobody answered for two minutes.";
}

/** The line of the wait page: the name this device sends, without its suffix, in quotes. */
export function waitText(name) {
  const shown = withoutSuffix(name);
  const quoted = shown ? `"${shown}" ` : "this device ";
  return `It asks whether ${quoted}may connect. That is this device.`;
}

/** The field's note when it is empty. */
export const EMPTY_LINK_NOTE = "Paste the link first.";

/** Away: a PC is known and has not connected for AWAY_MS. `lostAt` is when it last stopped being connected. */
export function awayShown({ hasPc, ready, lostAt, now }) {
  return Boolean(hasPc) && !ready && lostAt !== null && lostAt !== undefined && now - lostAt >= AWAY_MS;
}

/** The loading screen stays while a start waits for the known PC's first answer: not once it answered or refused, and not
 *  past the moment the page says that it does not answer (`due`). */
export function bootWaits({ hasPc, onJoin, connection, due }) {
  return Boolean(hasPc) && !onJoin && !due && ["idle", "connecting", "offline"].includes(connection);
}

// ---- Scan code -------------------------------------------------------------------------------------------------

export const NOT_THE_CODE = "This is not the code from DrawerDeck.";
export const SCAN_NOTE_MS = 2000;   // how long the refusal stays on the scan page
export const SCAN_GAP_MS = 125;     // between two tries of the camera: at most 8 a second

const PRIVATE_HOST = /^(10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}|192\.168\.\d{1,3}\.\d{1,3}|169\.254\.\d{1,3}\.\d{1,3}|127\.\d{1,3}\.\d{1,3}\.\d{1,3})$/;

/** A home-network address (private IPv4 ranges, loopback, link-local) or a .local name. */
export function isPrivateHost(hostname) {
  const host = String(hostname || "");
  return PRIVATE_HOST.test(host) || /\.local$/i.test(host);
}

/**
 * What a scanned code does. Only an https link with a valid pair in its fragment, to a home-network address, counts.
 * On this page's own address it pairs here (`pair`); on another address the page goes there (`go`, with `href`).
 * Anything else is `no`. `here` is { host } of this page (hostname and port). The code's text is never shown.
 */
export function codeAction(text, here) {
  let url;
  try {
    url = new URL(String(text));
  } catch {
    return { kind: "no" };
  }
  if (url.protocol !== "https:" || !/(?:^#|&)pair=/.test(url.hash) || !parsePairingInput(text)) return { kind: "no" };
  if (!isPrivateHost(url.hostname)) return { kind: "no" };
  if (url.host === here.host) return { kind: "pair" };
  return { kind: "go", href: url.href };
}

/** What a camera failure shows: "denied" (not allowed: the permission page) or "none" (no camera found). */
export function cameraFailure(name) {
  return name === "NotAllowedError" || name === "SecurityError" ? "denied" : "none";
}

/**
 * What the device's Back does to "Scan code". `entry` is whether a scan pushed a history entry that is still there.
 * 'leave': a scan is on, so it ends as Cancel does. 'none': the scan had ended with a code and only its entry is
 * left, so Back takes that entry and shows nothing. 'pass': the page's own Back goes on (a link is being connected,
 * or no scan ever started).
 */
export function scanBack({ scanning = null, entry = false, pairing = false } = {}) {
  if (!entry) return "pass";
  if (scanning !== null) return "leave";
  return pairing ? "pass" : "none";
}
