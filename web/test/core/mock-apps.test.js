// The pretended buttons of other programs (core/mock-apps.js) through the mock store: a run of a button with a question, a row of
// a list that the PC turns, the dimmed states that refuse, and the pictures of the games. Node only: no page.
import { test } from "node:test";
import assert from "node:assert/strict";

import { createMockStore } from "../../public/js/core/mock-store.js";
import { appState, GAME_ICONS } from "../../public/js/core/mock-apps.js";
import { encode, decode } from "../../public/js/core/proto.js";

const NOW = 1_800_000_000_000;
const info = (store, id) => store.getState().macros.states.find((s) => s.macroId === id).info;

test("a run request carries the row, the question the person confirmed and the row's offer as RunRow", () => {
  const runRow = { macroId: "web-shop", rowId: "cache", confirmAcknowledged: true, asked: "Stop Blog?", can: "ROW_CAN_START" };
  const { request } = decode("Envelope", encode("Envelope", { request: { id: 9, runRow } }));
  assert.deepEqual(request, { id: 9, runRow });
});

test("a button's run request carries the question the person confirmed as RunMacro asked", () => {
  const runMacro = { macroId: "live", confirmAcknowledged: true, fromStep: 0, asked: "Go live now?" };
  const { request } = decode("Envelope", encode("Envelope", { request: { id: 3, runMacro } }));
  assert.equal(request.runMacro.asked, "Go live now?");
});

test("a button with a question is refused until the question is answered, then it is lit", async () => {
  const store = createMockStore({ state: appState("obs-live", NOW) });
  assert.equal((await store.runMacro("live", false)).ok, false);
  assert.equal(info(store, "live").lit, undefined);
  const ran = await store.runMacro("live", true, 0, "Go live now?");
  assert.equal(ran.ok, true);
  assert.equal(info(store, "live").lit, true);
  assert.ok(info(store, "live").startedMs > 0);   // the time the PC started counting from
});

test("a dimmed button (OBS closed) is refused, and nothing changes", async () => {
  const store = createMockStore({ state: appState("obs-closed", NOW) });
  assert.equal((await store.runMacro("record", false)).ok, false);
  assert.equal(info(store, "record").lit, undefined);
});

test("a row is turned by the PC: a running one stops, a stopped one starts; a row that is gone is refused", async () => {
  const store = createMockStore({ state: appState("docker-project", NOW) });
  assert.equal((await store.runRow("web-shop", "cache")).ok, true);
  const rows = info(store, "web-shop").rows;
  assert.equal(rows.find((r) => r.id === "cache").can, "ROW_CAN_STOP");
  assert.equal((await store.runRow("web-shop", "gone")).ok, false);
});

test("a game's picture is handed out by its macro id, and none for a macro without one", async () => {
  const store = createMockStore({ state: appState("games", NOW), icons: GAME_ICONS });
  const icon = await store.getMacroIcon("moss", "h-moss");
  assert.equal(icon.mime, "image/svg+xml");
  assert.ok(icon.data.length > 0);
  assert.equal(await store.getMacroIcon("unknown", "h"), null);
});

test("a question that changed since the person saw it is refused with the PC's words, and nothing runs", async () => {
  const store = createMockStore({ state: appState("obs-live", NOW) });
  const old = await store.runMacro("live", true, 0, "Stop the stream?");   // the PC now asks "Go live now?"
  assert.equal(old.ok, false);
  assert.equal(old.message, "It changed meanwhile. Look again.");
  assert.equal(info(store, "live").lit, undefined);
});

test("a row whose offer changed since the tap is refused with the PC's words; the old question is the one checked", async () => {
  const store = createMockStore({ state: appState("docker-project", NOW) });
  const stale = await store.runRow("web-shop", "cache", false, "", "ROW_CAN_STOP");   // cache offers START now
  assert.equal(stale.ok, false);
  assert.equal(stale.message, "It changed meanwhile. Look again.");
  assert.equal(info(store, "web-shop").rows.find((r) => r.id === "cache").can, "ROW_CAN_START");
});
