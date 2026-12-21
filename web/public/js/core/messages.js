// Pure helpers for the connection and store: pairing input, device names, close codes, error
// text, reconnect timing. Nothing here touches the browser, so every rule has a unit test.

const TOKEN_PATTERN = /^[0-9a-f]{64}$/i;
const RECONNECT_STEPS_MS = [1000, 2000, 4000, 8000, 15000];

function asToken(candidate) {
  if (typeof candidate !== "string") return null;
  const trimmed = candidate.trim();
  return TOKEN_PATTERN.test(trimmed) ? trimmed.toLowerCase() : null;
}

/**
 * Pulls the single-use token out of what a person pastes or opens: the browser link
 * (`https://host:port/#pair=<token>`) or the bare 64-character token. Returns the lower-case token, or null when nothing valid is found.
 */
export function parsePairingInput(input) {
  const text = typeof input === "string" ? input.trim() : "";
  if (!text) return null;
  const bare = asToken(text);
  if (bare) return bare;
  const hashAt = text.indexOf("#");
  if (hashAt >= 0) {
    const fragment = /(?:^|&)pair=([^&\s]+)/.exec(text.slice(hashAt + 1));
    if (fragment) {
      const token = asToken(safeDecode(fragment[1]));
      if (token) return token;
    }
  }
  return null;
}

function safeDecode(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

const GENERIC_ANDROID_MODELS = new Set(["", "K", "wv"]);
const MAX_MODEL_LENGTH = 40;

/** The phone or tablet model from an Android user agent, or "" when the browser hides it. */
export function androidModel(userAgent = "") {
  const match = /Android[^;)]*;\s*([^;)]*)/.exec(String(userAgent));
  if (!match) return "";
  const model = match[1].replace(/\bBuild\/\S*/, "").replace(/\bwv\b/, "").trim();
  if (GENERIC_ANDROID_MODELS.has(model)) return "";
  return model.slice(0, MAX_MODEL_LENGTH).trim();
}

/**
 * A short name for this browser, shown to the person approving the pairing on the PC. Two Android
 * devices get different names from their model; an Android browser that hides its model uses the
 * short `suffix` (stored per browser), so two such devices still differ. Other platforms keep
 * their plain names, because the host replaces a paired device that has the same name.
 */
export function browserDeviceName(userAgent = "", suffix = "") {
  const agent = String(userAgent);
  let platform = "Web browser";
  if (/iPhone/.test(agent)) platform = "Browser on iPhone";
  else if (/iPad/.test(agent)) platform = "Browser on iPad";
  else if (/Android/.test(agent)) {
    const model = androidModel(agent);
    const label = model || suffix;
    platform = label ? `Browser on Android (${label})` : "Browser on Android";
  } else if (/Windows/.test(agent)) platform = "Browser on Windows";
  else if (/Macintosh|Mac OS X/.test(agent)) platform = "Browser on Mac";
  else if (/CrOS/.test(agent)) platform = "Browser on Chromebook";
  else if (/Linux/.test(agent)) platform = "Browser on Linux";
  return platform.slice(0, 64);
}

/** The text shown when the socket closes. `opened` is false when the socket never connected. */
export function closeReasonText(code, opened = true) {
  if (!opened) return "Could not reach the PC.";
  switch (code) {
    case 1000:
    case 1001:
      return "The PC closed the connection.";
    case 1006:
    case 1005:
      return "Connection lost.";
    case 1008:
    case 1002:
    case 1003:
    case 1007:
    case 1009:
    case 1010:
      return "The PC refused this connection.";
    case 1011:
      return "The PC hit an error.";
    case 1015:
      return "Could not set up a secure connection.";
    default:
      return "Connection lost.";
  }
}

const REQUEST_ERROR_TEXT = {
  PERMISSION_DENIED: "This browser is not allowed to do that.",
  NOT_FOUND: "That is no longer on the PC.",
  CONFIRM_REQUIRED: "Confirm this before it runs.",
  BUSY: "That is busy. Try again in a moment.",
  RATE_LIMITED: "Too many requests. Wait a moment.",
  INVALID_ARGUMENT: "The PC did not accept that.",
  INTERNAL: "The PC could not do that.",
  NOT_CONNECTED: "Not connected to the PC.",
  LOST: "Connection lost.",
  TIMEOUT: "The PC did not answer in time.",
};

/** Plain text for a failed request. The host's own message wins when it has one. */
export function requestErrorText(code, message = "") {
  if (typeof message === "string" && message.trim()) return message.trim();
  return REQUEST_ERROR_TEXT[code] ?? "The PC could not do that.";
}

/** Seconds from a "try again in 42s" message, or null. */
export function parseRetryAfterSeconds(message = "") {
  const match = /try again in (\d+)s/.exec(String(message));
  return match ? Number(match[1]) : null;
}

/**
 * Reconnect delay for the zero-based `attempt`: 1, 2, 4, 8, then 15 seconds. Jitter keeps each
 * delay between half and all of its step, so many browsers do not retry in lockstep.
 */
export function reconnectDelayMs(attempt, random = Math.random) {
  const index = Math.min(Math.max(0, Math.floor(attempt)), RECONNECT_STEPS_MS.length - 1);
  const step = RECONNECT_STEPS_MS[index];
  const fraction = Math.min(1, Math.max(0, Number.isFinite(random) ? random : 0));
  return Math.round(step * (0.5 + 0.5 * fraction));
}
