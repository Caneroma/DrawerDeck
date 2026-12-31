import { test } from "node:test";
import assert from "node:assert/strict";

import {
  AWAY_MS,
  awayShown,
  bootWaits,
  joinRoute,
  joinView,
  noteFor,
  noText,
  waitText,
} from "../../public/js/join/model.js";

test("with no PC known the join page shows, and so does Connect again", () => {
  assert.equal(joinView({}), "join");
  assert.equal(joinRoute({ hasPc: false, hash: "", pairing: false }), true);
  assert.equal(joinRoute({ hasPc: true, hash: "#/connect", pairing: false }), true);
  assert.equal(joinRoute({ hasPc: true, hash: "#/", pairing: false }), false, "a known PC on the Deck shows the Deck");
  assert.equal(joinRoute({ hasPc: true, hash: "#/", pairing: true }), true, "a pairing stays on the join page");
});

test("while a link is being connected the page waits, whatever the word of an earlier try", () => {
  assert.equal(joinView({ pairing: true, word: "used" }), "wait");
});

test("each word from the store shows its own page", () => {
  assert.equal(joinView({ word: "used" }), "used");
  assert.equal(joinView({ word: "refused" }), "no");
  assert.equal(joinView({ word: "no-answer" }), "no");
  assert.equal(joinView({ word: "storage" }), "no");
  assert.equal(joinView({ word: "removed" }), "removed");
});

test("a link that cannot be read or reached keeps the page the person was on", () => {
  for (const word of ["bad-link", "unreachable", "browser"]) {
    assert.equal(joinView({ word, previous: "used" }), "used", word);
    assert.equal(joinView({ word, previous: "removed" }), "removed", word);
    assert.equal(joinView({ word, previous: "join" }), "join", word);
    assert.equal(joinView({ word, previous: "wait" }), "join", "a page that is not a paste page falls back to join");
  }
});

test("the note under the field says what went wrong, in our words only", () => {
  assert.equal(noteFor("bad-link"), "This is not a link from DrawerDeck.");
  assert.equal(noteFor("unreachable"), "Your PC does not answer. Is it on, with DrawerDeck open, and in the same Wi-Fi?");
  assert.equal(noteFor("browser"), "This browser could not pair.");
  assert.equal(noteFor(null), "");
  assert.equal(noteFor("used"), "", "a result page has no note under the field");
});

test("the refused page says the storage case plainly, and the other refusals the same way", () => {
  assert.equal(noText("storage"), "That did not work on the PC.");
  assert.equal(noText("refused"), "Refuse was pressed there, or nobody answered for two minutes.");
  assert.equal(noText("no-answer"), "Refuse was pressed there, or nobody answered for two minutes.");
});

test("the wait page quotes the name this device sends, and has a plain form without one", () => {
  assert.equal(waitText("Pixel 9 (3fa9)"), 'It asks whether "Pixel 9" may connect. That is this device.');
  assert.equal(waitText(""), "It asks whether this device may connect. That is this device.");
});

test("away shows only for a known PC that has not answered for 20 seconds", () => {
  assert.equal(AWAY_MS, 20000);
  assert.equal(awayShown({ hasPc: true, ready: false, lostAt: 0, now: 19999 }), false);
  assert.equal(awayShown({ hasPc: true, ready: false, lostAt: 0, now: 20000 }), true);
  assert.equal(awayShown({ hasPc: true, ready: true, lostAt: 0, now: 60000 }), false, "a connected PC is never away");
  assert.equal(awayShown({ hasPc: false, ready: false, lostAt: 0, now: 60000 }), false, "no PC known: the join page, not away");
  assert.equal(awayShown({ hasPc: true, ready: false, lostAt: null, now: 60000 }), false);
});

test("the loading screen stays while a start waits for the known PC's first answer, and no longer", () => {
  const start = { hasPc: true, onJoin: false, due: false };
  for (const connection of ["idle", "connecting", "offline"]) assert.equal(bootWaits({ ...start, connection }), true, connection);
  assert.equal(bootWaits({ ...start, connection: "ready" }), false, "it answered");
  assert.equal(bootWaits({ ...start, connection: "failed" }), false, "it refused");
  assert.equal(bootWaits({ ...start, connection: "reconnecting" }), false, "it was there once: no start any more");
  assert.equal(bootWaits({ ...start, connection: "offline", due: true }), false, "the page says that the PC does not answer");
  assert.equal(bootWaits({ ...start, connection: "connecting", onJoin: true }), false, "the connect page is shown");
  assert.equal(bootWaits({ ...start, connection: "idle", hasPc: false }), false, "no PC to wait for");
});
