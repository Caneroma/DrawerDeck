// Test doubles for the core: a WebSocket that the test drives, a clock the test advances, and a
// key that records what it signs. Not a test file.

import { encode } from "../../public/js/core/proto.js";
import { authTranscript, pairingTranscript } from "../../public/js/core/keys.js";
import { toBase64UrlNoPad, toHex } from "../../public/js/core/bytes.js";

export const FAKE_SPKI = Uint8Array.from({ length: 91 }, (_, i) => (i * 7) & 0xff);
export const FAKE_SIGNATURE = Uint8Array.from({ length: 64 }, (_, i) => 255 - i);

export function toArrayBuffer(bytes) {
  return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
}

/** An Envelope as the PC would send it. */
export function serverFrame(body) {
  return toArrayBuffer(encode("Envelope", { protocolVersion: 1, ...body }));
}

export function serverHello({ hostId = "host-1", hostName = "Studio PC", nonce = 0 } = {}) {
  return serverFrame({
    serverHello: {
      protocolVersion: 1,
      hostId,
      hostName,
      serverNonce: new Uint8Array(32).fill(nonce),
      serverTimeMs: 1_800_000_000_000,
    },
  });
}

/** A WebSocket the test controls. Client sends are recorded as Uint8Array frames. */
export class FakeSocket {
  static instances = [];

  constructor(url) {
    this.url = url;
    this.binaryType = "";
    this.readyState = 0;
    this.sent = [];
    this.closedWith = null;
    this.onopen = null;
    this.onmessage = null;
    this.onclose = null;
    this.onerror = null;
    FakeSocket.instances.push(this);
  }

  static reset() {
    FakeSocket.instances = [];
  }

  send(data) {
    if (this.readyState !== 1) throw new Error("socket is not open");
    this.sent.push(new Uint8Array(data));
  }

  close(code = 1000) {
    if (this.readyState === 3) return;
    this.readyState = 3;
    this.closedWith = code;
  }

  // Test side: what the network does.
  serverOpen() {
    this.readyState = 1;
    this.onopen?.({});
  }

  serverSend(frame) {
    this.onmessage?.({ data: frame });
  }

  serverClose(code = 1006) {
    this.readyState = 3;
    this.onclose?.({ code });
  }
}

/** Virtual time. Timers fire in order when `advance` moves time past them. */
export function fakeClock(start = 0) {
  let now = start;
  let nextId = 1;
  const timers = new Map();
  return {
    setTimeout(callback, ms) {
      const id = nextId;
      nextId += 1;
      timers.set(id, { at: now + ms, callback });
      return id;
    },
    clearTimeout(id) {
      timers.delete(id);
    },
    now: () => now,
    advance(ms) {
      const target = now + ms;
      for (;;) {
        let next = null;
        for (const [id, timer] of timers) {
          if (timer.at <= target && (!next || timer.at < next.timer.at || (timer.at === next.timer.at && id < next.id))) {
            next = { id, timer };
          }
        }
        if (!next) break;
        timers.delete(next.id);
        now = next.timer.at;
        next.timer.callback();
      }
      now = target;
    },
    /** A pause (the phone asleep, the page hidden): time jumps, and every timer that was due fires late, at the new time. */
    jumpTo(target) {
      now = target;
      for (;;) {
        let next = null;
        for (const [id, timer] of timers) {
          if (timer.at <= now && (!next || timer.at < next.timer.at || (timer.at === next.timer.at && id < next.id))) {
            next = { id, timer };
          }
        }
        if (!next) break;
        timers.delete(next.id);
        next.timer.callback();
      }
    },
    pendingCount: () => timers.size,
  };
}

/** Keys that record the messages they sign. */
export function fakeKeys({ failSign = null } = {}) {
  const signed = [];
  return {
    signed,
    exportSpki: async () => FAKE_SPKI.slice(),
    sign: async (bytes) => {
      if (failSign) throw failSign;
      signed.push(bytes);
      return FAKE_SIGNATURE.slice();
    },
    forget: async () => {},
  };
}

export function expectedPairingTranscript(token, serverNonce, spki = FAKE_SPKI) {
  return pairingTranscript(token, toHex(new Uint8Array(32).fill(serverNonce)), spki);
}

export function expectedAuthTranscript(deviceId, serverNonce, clientNonce) {
  return authTranscript(deviceId, toHex(new Uint8Array(32).fill(serverNonce)), toHex(clientNonce));
}

export { toBase64UrlNoPad };
