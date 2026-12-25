import { test } from "node:test";
import assert from "node:assert/strict";

import { createConnection, REQUESTED_SCOPES } from "../../public/js/core/connection.js";
import { decode } from "../../public/js/core/proto.js";
import { FakeSocket, fakeClock, fakeKeys, serverFrame, serverHello } from "./fakes.js";

const flush = () => new Promise((resolve) => setImmediate(resolve));

/** A paired connection that has just signed in, on a fake clock starting at 0. */
async function readyLink() {
  FakeSocket.reset();
  const clock = fakeClock();
  const events = [];
  const conn = createConnection({
    socketFactory: (url) => new FakeSocket(url),
    url: () => "wss://pc.test:47653/",
    keys: fakeKeys(),
    clock,
    random: () => 1,
    makeNonce: () => new Uint8Array(32).fill(0xcd),
  });
  conn.on((event) => events.push(event));
  conn.connectPaired({ deviceId: "dev-1", hostId: "host-1", hostName: "Studio PC" });
  const socket = FakeSocket.instances[0];
  socket.serverOpen();
  socket.serverSend(serverHello({ nonce: 9 }));
  await flush();
  socket.serverSend(serverFrame({ authResult: { ok: true, grantedScopes: REQUESTED_SCOPES, reason: "", serverTimeMs: 1 } }));
  return { conn, clock, events, socket };
}

function requestsSent(socket) {
  return socket.sent.map((bytes) => decode("Envelope", bytes)).filter((env) => env.request);
}

function pingsSent(socket) {
  return requestsSent(socket).filter((env) => env.request.ping).length;
}

function lastPingId(socket) {
  return requestsSent(socket).filter((env) => env.request.ping).at(-1).request.id;
}

function pong(id) {
  return serverFrame({ response: { id, ok: true, pong: { clientTimeMs: 0, serverTimeMs: 5 } } });
}

function usageEvent() {
  return serverFrame({ event: { usage: { fetchedAtMs: 1, providers: [] } } });
}

function statuses(events) {
  return events.filter((event) => event.type === "status").map((event) => [event.status, event.error]);
}

test("a link that keeps sending frames is never pinged", async () => {
  const { clock, events, socket, conn } = await readyLink();
  for (let step = 0; step < 10; step += 1) {
    clock.advance(3000);
    socket.serverSend(usageEvent());
  }
  assert.equal(pingsSent(socket), 0, "frames from the PC are the sign of life");
  assert.equal(conn.getStatus().status, "ready");
  assert.equal(FakeSocket.instances.length, 1);
});

test("a quiet link gets one ping after 5 seconds, and an answer keeps it ready", async () => {
  const { clock, events, socket, conn } = await readyLink();
  clock.advance(4999);
  assert.equal(pingsSent(socket), 0, "no ping before 5 seconds of silence");
  clock.advance(1);
  assert.equal(pingsSent(socket), 1);

  socket.serverSend(pong(lastPingId(socket)));
  await flush();
  assert.ok(events.some((event) => event.type === "rtt" && typeof event.rttMs === "number"), "rtt is still reported");

  clock.advance(4999);
  assert.equal(pingsSent(socket), 1, "the next ping waits another 5 seconds of silence");
  clock.advance(1);
  assert.equal(pingsSent(socket), 2);
  socket.serverSend(pong(lastPingId(socket)));
  for (let round = 0; round < 10; round += 1) {
    clock.advance(5000);
    socket.serverSend(pong(lastPingId(socket)));
  }
  assert.equal(conn.getStatus().status, "ready", "answered pings keep the link ready for a minute");
  assert.equal(FakeSocket.instances.length, 1);
});

test("a dead link is lost 9 seconds after its last frame, with the closed-socket words", async () => {
  const { clock, events, socket, conn } = await readyLink();
  clock.advance(5000);
  assert.equal(pingsSent(socket), 1);
  clock.advance(3999);
  assert.equal(conn.getStatus().status, "ready", "the ping has 4 seconds to be answered");
  assert.equal(pingsSent(socket), 1, "a ping that is under way is not sent again");
  clock.advance(1);
  assert.equal(socket.closedWith, 1000, "the dead socket is dropped");
  assert.deepEqual(statuses(events).at(-1), ["reconnecting", "Connection lost."]);
});

test("a request sent just before the link dies fails as lost", async () => {
  const { clock, conn, events } = await readyLink();
  clock.advance(2000);
  const waiting = conn.request({ watch: { stream: "STREAM_USAGE" } });
  clock.advance(7000);
  assert.deepEqual(statuses(events).at(-1), ["reconnecting", "Connection lost."]);
  assert.equal((await waiting).code, "LOST");
});

test("a late timer after a pause sends a ping and does not declare the link dead at once", async () => {
  const { clock, socket, conn } = await readyLink();
  clock.jumpTo(60000);
  assert.equal(pingsSent(socket), 1, "the first thing after the pause is a ping");
  assert.equal(conn.getStatus().status, "ready");
  assert.equal(socket.closedWith, null, "the socket is kept");

  clock.advance(3999);
  assert.equal(conn.getStatus().status, "ready");
  clock.advance(1);
  assert.equal(conn.getStatus().status, "reconnecting");
});

test("an answer that arrives after a pause keeps the link ready", async () => {
  const { clock, socket, conn } = await readyLink();
  clock.jumpTo(60000);
  socket.serverSend(pong(lastPingId(socket)));
  clock.advance(5000);
  assert.equal(conn.getStatus().status, "ready");
  assert.equal(socket.closedWith, null);
  socket.serverSend(pong(lastPingId(socket)));
  assert.equal(conn.getStatus().status, "ready");
});

test("an answer that arrives after the link was dropped changes nothing", async () => {
  const { clock, events, socket } = await readyLink();
  clock.advance(9000);
  const before = events.length;
  socket.serverSend(pong(lastPingId(socket)));
  await flush();
  assert.equal(events.length, before, "no rtt and no status from the dropped socket");
});

test("closing by hand stops the link watch", async () => {
  const { clock, conn, socket } = await readyLink();
  conn.close();
  assert.equal(clock.pendingCount(), 0, "no watch timer stays behind");
  clock.advance(60000);
  assert.equal(pingsSent(socket), 0);
  assert.equal(FakeSocket.instances.length, 1);
});
