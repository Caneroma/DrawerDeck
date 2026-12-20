// Shared helpers for the core tests. Not a test file: node --test only runs *.test.js.

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

export const FIXTURE_DIR = join(here, "..", "fixtures");

export function hexToBytes(hex) {
  const clean = hex.replace(/\s+/g, "");
  if (clean.length % 2 !== 0 || /[^0-9a-f]/i.test(clean)) {
    throw new Error("invalid hex");
  }
  const out = new Uint8Array(clean.length / 2);
  for (let i = 0; i < out.length; i += 1) {
    out[i] = parseInt(clean.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

export function bytesToHex(bytes) {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Returns `[{ name, bytes }]` for every committed `.hex` fixture, sorted by name. */
export function loadEnvelopeFixtures() {
  return readdirSync(FIXTURE_DIR)
    .filter((file) => file.endsWith(".hex"))
    .sort()
    .map((file) => ({
      name: file.slice(0, -".hex".length),
      bytes: hexToBytes(readFileSync(join(FIXTURE_DIR, file), "utf8")),
    }));
}

export function loadFixture(name) {
  const fixture = loadEnvelopeFixtures().find((item) => item.name === name);
  if (!fixture) throw new Error(`missing fixture ${name}`);
  return fixture.bytes;
}

export function loadTranscripts() {
  return JSON.parse(readFileSync(join(FIXTURE_DIR, "transcripts.json"), "utf8"));
}

/** An in-memory stand-in for the IndexedDB key store used by core/keys.js. */
export function memoryKeyStorage() {
  let record;
  const calls = { get: 0, put: 0, delete: 0 };
  return {
    calls,
    get: async () => {
      calls.get += 1;
      return record;
    },
    put: async (value) => {
      calls.put += 1;
      record = value;
    },
    delete: async () => {
      calls.delete += 1;
      record = undefined;
    },
    peek: () => record,
  };
}

/**
 * A small fake of the IndexedDB calls core/keys.js makes: open with upgrade, transactions with
 * one object store, get, put and delete. Each request completes on a later timer, like a browser.
 */
export function fakeIndexedDB() {
  const databases = new Map();
  function openDatabase(name) {
    if (!databases.has(name)) databases.set(name, new Map());
    const stores = databases.get(name);
    return {
      objectStoreNames: { contains: (store) => stores.has(store) },
      createObjectStore(store) {
        stores.set(store, new Map());
      },
      transaction(storeName) {
        const data = stores.get(storeName);
        const tx = { pending: 0, oncomplete: null, onerror: null, onabort: null };
        const finish = () => {
          tx.pending -= 1;
          if (tx.pending === 0 && tx.oncomplete) tx.oncomplete();
        };
        const run = (work) => {
          const request = {};
          tx.pending += 1;
          setTimeout(() => {
            request.result = work();
            finish();
          }, 0);
          return request;
        };
        tx.objectStore = () => ({
          get: (key) => run(() => data.get(key)),
          put: (value, key) => run(() => (data.set(key, value), key)),
          delete: (key) => run(() => (data.delete(key), undefined)),
        });
        return tx;
      },
    };
  }
  return {
    databases,
    open(name) {
      const request = {};
      setTimeout(() => {
        const fresh = !databases.has(name);
        request.result = openDatabase(name);
        if (fresh) request.result.createObjectStore("keys");
        if (request.onsuccess) request.onsuccess({});
      }, 0);
      return request;
    },
  };
}
