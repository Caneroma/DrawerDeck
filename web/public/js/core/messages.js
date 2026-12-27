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

const SUFFIX = / \([0-9a-f]{4}\)$/;
const NAME_MAX = 64;

/** The name without its " (xxxx)" suffix: what a device shows about itself on its own screens. */
export function withoutSuffix(name = "") {
  return String(name).replace(SUFFIX, "");
}

/**
 * What this device is, in a word: the model the browser gives or the user agent names, else the kind of device.
 * `touchPoints` and `coarse` (the main pointer is a finger) tell an iPad or an Android tablet that hides itself.
 */
function deviceWhat(agent, { model = "", touchPoints = 0, coarse = false } = {}) {
  const given = String(model || "").trim().slice(0, MAX_MODEL_LENGTH).trim();
  if (given) return given;
  if (/iPhone/.test(agent)) return "iPhone";
  if (/iPad/.test(agent) || (/Macintosh/.test(agent) && touchPoints > 1)) return "iPad";
  if (/Android/.test(agent)) {
    const fromAgent = androidModel(agent);
    if (fromAgent) return fromAgent;
    return /Mobile/.test(agent) ? "Android phone" : "Android tablet";
  }
  // an Android tablet on the desktop site says Linux, with touch points and a finger as the main pointer
  if (/X11; Linux/.test(agent) && touchPoints > 1 && coarse) return "Android tablet";
  if (/Windows/.test(agent)) return "Windows PC";
  if (/Macintosh|Mac OS X/.test(agent)) return "Mac";
  if (/CrOS/.test(agent)) return "Chromebook";
  if (/Linux/.test(agent)) return "Linux PC";
  return "Device";
}

/**
 * A short name for this browser, shown to the person approving the pairing on the PC: what the device is, then the
 * short `suffix` the browser keeps for itself, as " (xxxx)". The PC replaces a paired device of the same suffix, so
 * two iPhones stay two devices. The suffix is never cut off; the name in front of it is, to 64 characters.
 */
export function browserDeviceName(userAgent = "", suffix = "", options = {}) {
  const what = deviceWhat(String(userAgent), options);
  const tail = /^[0-9a-f]{4}$/.test(suffix) ? ` (${suffix})` : "";
  return what.slice(0, NAME_MAX - tail.length) + tail;
}

/** The name a device is shown with on this page: the four characters that pairing adds at the very end (" (baab)") are left
 *  out, the same as the PC's window does (shown_device_name); nothing else is cut. What is stored and sent keeps them. */
export function shownDeviceName(name = "") {
  return String(name).replace(/ \([0-9a-fA-F]{4}\)$/, "");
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

// The PC's reasons for a refused pairing, as one short word. The screens read only this word, never the PC's sentence,
// so the words of the page stay ours. A reason not listed here is a plain refusal.
const PAIR_REFUSAL_WORDS = {
  "Pairing code invalid or expired": "used",
  "No answer on the PC. Try again.": "no-answer",
  "Pairing failed": "storage",
};

/** The word for a refused pairing: used, no-answer, storage or refused. */
export function pairRefusalWord(reason) {
  return PAIR_REFUSAL_WORDS[reason] ?? "refused";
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
