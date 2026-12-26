import assert from "node:assert/strict";
import { test } from "node:test";

import { type DocumentEnding, fitEndings } from "../src/endings.ts";

const OWN: readonly DocumentEnding[] = ["\n", "\r\n"];
const CONFIGURED = ["\n", "\r\n", "\r"];

test("a whole document gets the configured line ending where VS Code has it", () => {
  for (const own of OWN) {
    for (const configured of CONFIGURED) {
      const edits = [{ oldText: `a${own}`, newText: `b${configured}${configured}` }];
      const fitted = fitEndings(edits, own, true);
      assert.deepEqual(fitted.edits, [{ oldText: `a${own}`, newText: `b${own}${own}` }]);
      const changes = configured !== own && configured !== "\r";
      assert.deepEqual("ending" in fitted, changes);
      assert.equal(fitted.ending, changes ? configured : undefined);
    }
  }
});

test("a range keeps the line ending of the document", () => {
  for (const own of OWN) {
    for (const configured of CONFIGURED) {
      const edits = [{ oldText: "", newText: `x${configured}` }];
      assert.deepEqual(fitEndings(edits, own, false), {
        edits: [{ oldText: "", newText: `x${own}` }],
      });
    }
  }
});

test("an edit that changed a line ending alone is left out, and still names the configured one", () => {
  const edits = [
    { oldText: "\n", newText: "\r\n" },
    { oldText: "a", newText: "b" },
    { oldText: "\n", newText: "\r\n" },
  ];
  assert.deepEqual(fitEndings(edits, "\n", true), {
    edits: [{ oldText: "a", newText: "b" }],
    ending: "\r\n",
  });
  assert.deepEqual(fitEndings(edits, "\n", false), { edits: [{ oldText: "a", newText: "b" }] });
});

test("edits with no line ending are handed on as they are", () => {
  const edits = [
    { oldText: "  ", newText: "" },
    { oldText: "", newText: " " },
  ];
  for (const own of OWN) {
    assert.deepEqual(fitEndings(edits, own, true), { edits });
    assert.deepEqual(fitEndings([], own, true), { edits: [] });
  }
});

test("a range of an edit is kept", () => {
  const edits = [{ oldText: "", newText: "\r", range: "1:0" }];
  assert.deepEqual(fitEndings(edits, "\r\n", true).edits, [
    { oldText: "", newText: "\r\n", range: "1:0" },
  ]);
});
