// The app fields of an info value (apps-base: label and ask_key, numbers 18 and 19) cross the wire: the browser reads what the PC
// sends, and an older field set still decodes. Node only.
import { test } from "node:test";
import assert from "node:assert/strict";
import { encode, decode } from "../../public/js/core/proto.js";

test("the label and the question's key of an app button decode from the PC's info value", () => {
  const bytes = encode("InfoValue", { value: "", line: "", label: "Go live", askKey: "Go live", lit: false, dimmed: false, startedMs: 0 });
  const back = decode("InfoValue", bytes);
  assert.equal(back.label, "Go live");
  assert.equal(back.askKey, "Go live");
});

test("an info value without the new fields decodes with them empty", () => {
  const back = decode("InfoValue", encode("InfoValue", { value: "3", line: "1 failed" }));
  assert.equal(back.label ?? "", "");
  assert.equal(back.askKey ?? "", "");
});
