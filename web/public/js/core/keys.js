// This browser's device key: a non-extractable ECDSA P-256 key pair kept in IndexedDB, plus the
// two signing transcripts from docs/protocol.md. Signatures are raw 64-byte r||s, which the host
// accepts alongside ASN.1 DER.

import { toBase64UrlNoPad } from "./bytes.js";

export const DB_NAME = "open-deck";
export const STORE_NAME = "keys";
export const KEY_ID = "device";

export class KeyError extends Error {
  constructor(message) {
    super(message);
    this.name = "KeyError";
  }
}

/** `deck-pair-v1\n<token>\n<server_nonce_hex>\n<spki_base64url_nopad>` (no trailing newline). */
export function pairingTranscript(token, serverNonceHex, publicKeySpki) {
  return `deck-pair-v1\n${token}\n${serverNonceHex}\n${toBase64UrlNoPad(publicKeySpki)}`;
}

/** `deck-auth-v1\n<device_id>\n<server_nonce_hex>\n<client_nonce_hex>` (no trailing newline). */
export function authTranscript(deviceId, serverNonceHex, clientNonceHex) {
  return `deck-auth-v1\n${deviceId}\n${serverNonceHex}\n${clientNonceHex}`;
}

/**
 * Key storage in IndexedDB (database `open-deck`, object store `keys`). The database opens on the
 * first call, so importing this module never touches IndexedDB.
 */
export function idbKeyStorage(indexedDBFactory = () => globalThis.indexedDB) {
  let database = null;

  function open() {
    if (!database) {
      database = new Promise((resolve, reject) => {
        const factory = indexedDBFactory();
        if (!factory) {
          reject(new KeyError("This browser cannot keep a device key."));
          return;
        }
        const request = factory.open(DB_NAME, 1);
        request.onupgradeneeded = () => request.result.createObjectStore(STORE_NAME);
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(new KeyError("This browser cannot keep a device key."));
      }).catch((error) => {
        database = null;
        throw error;
      });
    }
    return database;
  }

  async function run(mode, operation) {
    const db = await open();
    return new Promise((resolve, reject) => {
      const transaction = db.transaction(STORE_NAME, mode);
      const request = operation(transaction.objectStore(STORE_NAME));
      transaction.oncomplete = () => resolve(request ? request.result : undefined);
      transaction.onerror = () => reject(new KeyError("This browser cannot keep a device key."));
      transaction.onabort = () => reject(new KeyError("This browser cannot keep a device key."));
    });
  }

  return {
    get: () => run("readonly", (store) => store.get(KEY_ID)),
    put: (record) => run("readwrite", (store) => store.put(record, KEY_ID)),
    delete: () => run("readwrite", (store) => store.delete(KEY_ID)),
  };
}

/**
 * The device key. `exportSpki()` and `sign()` create the pair on first use. The key pair is
 * created once even when several calls arrive together.
 */
export function createDeviceKeys({ subtle, storage }) {
  let pair = null;

  function ensurePair() {
    if (!pair) {
      pair = (async () => {
        if (!subtle) throw new KeyError("This browser cannot create a device key.");
        const stored = await storage.get();
        if (stored && stored.privateKey && stored.publicKey) return stored;
        const generated = await subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, [
          "sign",
          "verify",
        ]);
        const record = { privateKey: generated.privateKey, publicKey: generated.publicKey };
        await storage.put(record);
        return record;
      })().catch((error) => {
        pair = null;
        throw error;
      });
    }
    return pair;
  }

  return {
    /** X.509 SubjectPublicKeyInfo DER of the device public key. */
    async exportSpki() {
      const { publicKey } = await ensurePair();
      return new Uint8Array(await subtle.exportKey("spki", publicKey));
    },
    /** Raw 64-byte r||s signature over `bytes`, SHA-256 inside. */
    async sign(bytes) {
      const { privateKey } = await ensurePair();
      const signature = new Uint8Array(
        await subtle.sign({ name: "ECDSA", hash: "SHA-256" }, privateKey, bytes),
      );
      if (signature.length !== 64) throw new KeyError("The device signature has an unexpected size.");
      return signature;
    },
    /** Deletes the stored key pair. The next use creates a new one. */
    async forget() {
      pair = null;
      await storage.delete();
    },
  };
}

/** The key used by the app. Nothing happens until its methods are called. */
export const deviceKeys = createDeviceKeys({
  subtle: globalThis.crypto?.subtle,
  storage: idbKeyStorage(),
});
