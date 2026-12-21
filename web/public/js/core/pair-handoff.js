// Pairing handoff: a browser link scanned on Android carries the fields the app needs.
// The web page tries the app once and stands down if the app takes over, so the
// single-use token is never spent twice. Pure helpers only; the DOM wiring is in pairing.js.

export const HANDOFF_SETTLE_MS = 1500;

const HEX_64 = /^[0-9a-f]{64}$/i;

function asHex64(value) {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  return HEX_64.test(trimmed) ? trimmed.toLowerCase() : null;
}

function safeDecode(value) {
  try {
    return decodeURIComponent(value);
  } catch {
    return value;
  }
}

function encodeFragmentValue(value) {
  try {
    return encodeURIComponent(String(value)).replace(
      /[!'()*]/g,
      (char) => `%${char.charCodeAt(0).toString(16).toUpperCase()}`,
    );
  } catch {
    return null;
  }
}

function fragmentValues(fragment) {
  const text = typeof fragment === "string" ? fragment.trim() : "";
  if (!text) return null;
  const hashAt = text.indexOf("#");
  const body = hashAt >= 0 ? text.slice(hashAt + 1) : text;
  const values = {};
  const addrs = [];
  for (const part of body.split("&")) {
    if (!part) continue;
    const equals = part.indexOf("=");
    if (equals <= 0) continue;
    const key = safeDecode(part.slice(0, equals));
    const value = safeDecode(part.slice(equals + 1));
    if (key === "addr") {
      addrs.push(value);
      continue;
    }
    if (key in values) continue;
    values[key] = value;
  }
  return { values, addrs };
}

/**
 * Builds the `deck://` link for the app from a browser pairing fragment
 * (`pair`, `fp`, `host`, `name`, `addr`). Every `addr` value is kept in fragment
 * order. Returns null when the token or an app field is missing, or when the
 * fingerprint is not 64 hex characters.
 */
export function appHandoffFromFragment(fragment) {
  const parsed = fragmentValues(fragment);
  if (!parsed) return null;
  const { values, addrs } = parsed;
  const token = asHex64(values.pair);
  const fingerprint = asHex64(values.fp);
  const host = typeof values.host === "string" ? values.host.trim() : "";
  const name = typeof values.name === "string" ? values.name : "";
  const trimmedAddrs = addrs.map((value) => value.trim());
  if (!token || !fingerprint || !host || !name.trim()) return null;
  if (trimmedAddrs.length === 0 || trimmedAddrs.some((addr) => !addr)) return null;
  const encodedHost = encodeFragmentValue(host);
  const encodedName = encodeFragmentValue(name);
  const encodedAddrs = trimmedAddrs.map(encodeFragmentValue);
  if (encodedHost === null || encodedName === null) return null;
  if (encodedAddrs.some((addr) => addr === null)) return null;
  const addrQuery = encodedAddrs.map((addr) => `addr=${addr}`).join("&");
  return {
    deckLink: `deck://pair?v=1&host=${encodedHost}&name=${encodedName}&${addrQuery}&fp=${fingerprint}&token=${token}`,
    settleMs: HANDOFF_SETTLE_MS,
  };
}

/** True only for Android browsers, where the `deck://` link can open the app. */
export function shouldAttemptHandoff(userAgent) {
  return /Android/i.test(String(userAgent ?? ""));
}
