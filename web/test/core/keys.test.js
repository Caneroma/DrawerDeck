import { test } from "node:test";
import assert from "node:assert/strict";

import {
  authTranscript,
  createDeviceKeys,
  idbKeyStorage,
  KeyError,
  pairingTranscript,
} from "../../public/js/core/keys.js";
import { fromHex, toBase64UrlNoPad } from "../../public/js/core/bytes.js";
import { fakeIndexedDB, loadTranscripts, memoryKeyStorage } from "./helpers.js";

const subtle = globalThis.crypto.subtle;
const encoder = new TextEncoder();

function countingSubtle() {
  const counts = { generate: 0 };
  return {
    counts,
    generateKey: (...args) => {
      counts.generate += 1;
      return subtle.generateKey(...args);
    },
    exportKey: (...args) => subtle.exportKey(...args),
    sign: (...args) => subtle.sign(...args),
  };
}

test("the exported public key is a P-256 SubjectPublicKeyInfo", async () => {
  const keys = createDeviceKeys({ subtle, storage: memoryKeyStorage() });
  const spki = await keys.exportSpki();
  assert.equal(spki.length, 91);
  assert.equal(spki[0], 0x30);
  // OID 1.2.840.10045.2.1 (ecPublicKey) and 1.2.840.10045.3.1.7 (prime256v1).
  assert.ok(Buffer.from(spki).includes(Buffer.from("06072a8648ce3d0201", "hex")));
  assert.ok(Buffer.from(spki).includes(Buffer.from("06082a8648ce3d030107", "hex")));
});

test("signatures are raw 64-byte r||s and verify with the exported key", async () => {
  const keys = createDeviceKeys({ subtle, storage: memoryKeyStorage() });
  const spki = await keys.exportSpki();
  const message = encoder.encode("deck-auth-v1\ndev\n00\nff");
  const signature = await keys.sign(message);
  assert.equal(signature.length, 64);
  const publicKey = await subtle.importKey("spki", spki, { name: "ECDSA", namedCurve: "P-256" }, false, [
    "verify",
  ]);
  const ok = await subtle.verify({ name: "ECDSA", hash: "SHA-256" }, publicKey, signature, message);
  assert.equal(ok, true);
  const tampered = await subtle.verify(
    { name: "ECDSA", hash: "SHA-256" },
    publicKey,
    signature,
    encoder.encode("deck-auth-v1\ndev\n00\nfe"),
  );
  assert.equal(tampered, false);
});

test("the private key is stored non-extractable", async () => {
  const storage = memoryKeyStorage();
  const keys = createDeviceKeys({ subtle, storage });
  await keys.exportSpki();
  const { privateKey } = storage.peek();
  assert.equal(privateKey.extractable, false);
  await assert.rejects(subtle.exportKey("pkcs8", privateKey));
});

test("the same key pair is reused and created once, even for concurrent first calls", async () => {
  const storage = memoryKeyStorage();
  const fake = countingSubtle();
  const keys = createDeviceKeys({ subtle: fake, storage });
  const [a, b] = await Promise.all([keys.exportSpki(), keys.exportSpki()]);
  assert.deepEqual(a, b);
  await keys.sign(encoder.encode("x"));
  assert.equal(fake.counts.generate, 1);
  assert.equal(storage.calls.put, 1);
  const again = createDeviceKeys({ subtle: fake, storage });
  assert.deepEqual(await again.exportSpki(), a);
  assert.equal(fake.counts.generate, 1);
});

test("forget deletes the stored pair and the next use makes a new key", async () => {
  const storage = memoryKeyStorage();
  const keys = createDeviceKeys({ subtle, storage });
  const first = await keys.exportSpki();
  await keys.forget();
  assert.equal(storage.calls.delete, 1);
  assert.equal(storage.peek(), undefined);
  const second = await keys.exportSpki();
  assert.notDeepEqual(first, second);
});

test("without WebCrypto the key cannot be made and the error says so", async () => {
  const keys = createDeviceKeys({ subtle: undefined, storage: memoryKeyStorage() });
  await assert.rejects(keys.exportSpki(), (error) => {
    assert.ok(error instanceof KeyError);
    assert.equal(error.message, "This browser cannot create a device key.");
    return true;
  });
});

test("the IndexedDB key store saves, reads and deletes one record", async () => {
  const fake = fakeIndexedDB();
  const storage = idbKeyStorage(() => fake);
  assert.equal(await storage.get(), undefined);
  await storage.put({ privateKey: "p", publicKey: "q" });
  assert.deepEqual(await storage.get(), { privateKey: "p", publicKey: "q" });
  assert.ok(fake.databases.get("open-deck").has("keys"));
  await storage.delete();
  assert.equal(await storage.get(), undefined);
});

test("a missing IndexedDB produces the plain key error", async () => {
  const storage = idbKeyStorage(() => undefined);
  await assert.rejects(storage.get(), (error) => error instanceof KeyError);
});

test("base64url drops padding and uses the URL-safe alphabet", () => {
  assert.equal(toBase64UrlNoPad(encoder.encode("hello")), "aGVsbG8");
  const bytes = fromHex("fbff");
  assert.equal(toBase64UrlNoPad(bytes), "-_8");
});

test("transcripts match the committed vectors from the Rust side", () => {
  const vectors = loadTranscripts();
  const pairing = vectors.pairing;
  assert.equal(
    pairingTranscript(pairing.token, pairing.serverNonceHex, fromHex(pairing.publicKeySpkiHex)),
    pairing.expected,
  );
  const auth = vectors.auth;
  assert.equal(auth.expected.includes("\n"), true);
  assert.equal(authTranscript(auth.deviceId, auth.serverNonceHex, auth.clientNonceHex), auth.expected);
  assert.equal(
    auth.expected,
    "deck-auth-v1\ndev-123\n0000000000000000000000000000000000000000000000000000000000000000\nffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
  );
});
