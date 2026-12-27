import assert from "node:assert/strict";
import { test } from "node:test";

import { ownWorkers } from "../src/workers.ts";

/** Every value that VS Code's `inspect` gives for a setting, but a person's own. */
const elsewhere: object = {
  defaultValue: 7,
  workspaceValue: 7,
  workspaceFolderValue: 7,
  defaultLanguageValue: 7,
  globalLanguageValue: 7,
  workspaceLanguageValue: 7,
  workspaceFolderLanguageValue: 7,
};

test("only a person's own settings give the number of workers", () => {
  assert.deepEqual(ownWorkers({ globalValue: 4, ...elsewhere }), { kind: "workers", count: 4 });
  assert.deepEqual(ownWorkers({ globalValue: "4", ...elsewhere }), {
    kind: "notWhole",
    value: '"4"',
  });
  assert.deepEqual(ownWorkers(elsewhere), { kind: "workers" });
});

test("a number that is not set is not sent", () => {
  for (const globalValue of [undefined, null]) {
    assert.deepEqual(ownWorkers({ globalValue }), { kind: "workers" });
  }
  assert.deepEqual(ownWorkers(undefined), { kind: "workers" });
});

test("a whole number that is not negative is sent, and any other value is shown as it was written", () => {
  for (const count of [0, 1, 2 ** 53]) {
    assert.deepEqual(ownWorkers({ globalValue: count }), { kind: "workers", count });
  }
  for (const [globalValue, value] of [
    [-1, "-1"],
    [1.5, "1.5"],
    [true, "true"],
    [[4], "[4]"],
    ["", '""'],
  ] as const) {
    assert.deepEqual(ownWorkers({ globalValue }), { kind: "notWhole", value });
  }
});
