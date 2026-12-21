// What the browser keeps between visits: the paired identity (never the key) and the last layout
// the PC sent for each PC. Storage errors are swallowed: the app keeps working for this visit.

export const IDENTITY_KEY = "open-deck.identity";
export const CERTIFICATE_NOTE_KEY = "open-deck.pair-certificate-note-seen";

export function layoutKey(hostId) {
  return `open-deck.layout.${hostId}`;
}

export function memoryStorage() {
  const values = new Map();
  return {
    getItem: (key) => (values.has(key) ? values.get(key) : null),
    setItem: (key, value) => {
      values.set(key, String(value));
    },
    removeItem: (key) => {
      values.delete(key);
    },
  };
}

/** localStorage when the browser allows it, otherwise memory for this visit. */
export function browserStorage() {
  try {
    const storage = globalThis.localStorage;
    if (storage) {
      storage.getItem(IDENTITY_KEY);
      return storage;
    }
  } catch {
    // Storage blocked by the browser's settings.
  }
  return memoryStorage();
}

function readJson(storage, key) {
  try {
    const raw = storage.getItem(key);
    return raw === null || raw === undefined ? null : JSON.parse(raw);
  } catch {
    return null;
  }
}

function writeJson(storage, key, value) {
  try {
    storage.setItem(key, JSON.stringify(value));
  } catch {
    // Quota or blocked storage: nothing else to do.
  }
}

function isText(value) {
  return typeof value === "string" && value.length > 0;
}

/** `{ deviceId, hostId, hostName }` for the paired PC, or null. */
export function readIdentity(storage) {
  const value = readJson(storage, IDENTITY_KEY);
  if (!value || !isText(value.deviceId) || !isText(value.hostId)) return null;
  return { deviceId: value.deviceId, hostId: value.hostId, hostName: isText(value.hostName) ? value.hostName : "" };
}

export function writeIdentity(storage, identity) {
  writeJson(storage, IDENTITY_KEY, {
    deviceId: identity.deviceId,
    hostId: identity.hostId,
    hostName: identity.hostName ?? "",
  });
}

export function clearIdentity(storage) {
  try {
    storage.removeItem(IDENTITY_KEY);
  } catch {
    // Nothing stored.
  }
}

/** Whether this browser has already shown the pairing certificate note. */
export function readCertificateNoteSeen(storage) {
  try {
    return storage.getItem(CERTIFICATE_NOTE_KEY) === "1";
  } catch {
    return false;
  }
}

export function markCertificateNoteSeen(storage) {
  try {
    storage.setItem(CERTIFICATE_NOTE_KEY, "1");
  } catch {
    // Storage blocked: the note may show again on the next visit.
  }
}

export const DEVICE_SUFFIX_KEY = "open-deck.device-suffix";

function randomSuffix() {
  const out = new Uint8Array(2);
  globalThis.crypto.getRandomValues(out);
  return Array.from(out, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/**
 * Four hex characters that tell this browser apart from another one with the same name. Made once
 * and kept in the same storage as the identity, so a reload keeps the same name.
 */
export function stableDeviceSuffix(storage, makeSuffix = randomSuffix) {
  try {
    const stored = storage.getItem(DEVICE_SUFFIX_KEY);
    if (typeof stored === "string" && /^[0-9a-f]{4}$/.test(stored)) return stored;
    const fresh = makeSuffix();
    storage.setItem(DEVICE_SUFFIX_KEY, fresh);
    return fresh;
  } catch {
    return makeSuffix();
  }
}

/** The last `[{ id, enabled }]` layout for this PC, or null. */
export function readLayout(storage, hostId) {
  const value = readJson(storage, layoutKey(hostId));
  if (!Array.isArray(value)) return null;
  const pages = value.filter((page) => page && isText(page.id) && typeof page.enabled === "boolean");
  return pages.length ? pages.map((page) => ({ id: page.id, enabled: page.enabled })) : null;
}

export function writeLayout(storage, hostId, layout) {
  writeJson(storage, layoutKey(hostId), layout);
}

export function clearLayout(storage, hostId) {
  try {
    storage.removeItem(layoutKey(hostId));
  } catch {
    // Nothing stored.
  }
}
