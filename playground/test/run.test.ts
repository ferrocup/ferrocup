import assert from "node:assert/strict";
import { test } from "node:test";

import { first_configuration } from "../module/ferrocup_wasm.js";
import { guarded, isStackOverflow, run } from "../src/run.ts";
import { load } from "./module.ts";

load();
const configuration = first_configuration();

test("each kind of answer of the module has its own form", () => {
  assert.deepEqual(run({ java: "class A{}", configuration }), {
    answer: { kind: "formatted", text: "class A {}\n" },
    isBroken: false,
  });
  const { answer } = run({ java: "class {", configuration });
  assert.equal(answer.kind, "reported");
  const excluded = `exclude = ["*.java"]\n${configuration}`;
  assert.deepEqual(run({ java: "class A{}", configuration: excluded }).answer, { kind: "leftOut" });
});

test("half of a surrogate pair becomes a replacement character", () => {
  const { answer } = run({ java: "// \ud800\n", configuration });
  assert.deepEqual(answer, { kind: "formatted", text: "// \ufffd\n" });
});

test("an exception that is no overflow of the stack is a failure of Ferrocup", () => {
  const trap = new WebAssembly.RuntimeError("unreachable");
  assert.deepEqual(
    guarded(() => {
      throw trap;
    }),
    { answer: { kind: "failed", text: "RuntimeError: unreachable" }, isBroken: true },
  );
});

test("the forms of an overflow are the ones that browsers give, and no other", () => {
  const error = (name: string, message: string): Error =>
    Object.assign(new Error(message), { name });
  assert.ok(isStackOverflow(error("RangeError", "Maximum call stack size exceeded")));
  assert.ok(isStackOverflow(error("RangeError", "Maximum call stack size exceeded.")));
  assert.ok(isStackOverflow(error("InternalError", "too much recursion")));
  assert.ok(!isStackOverflow(error("RangeError", "Invalid array length")));
  // The stack in the module's memory, which must not overflow.
  assert.ok(!isStackOverflow(error("RuntimeError", "memory access out of bounds")));
  assert.ok(!isStackOverflow("Maximum call stack size exceeded"));
});
