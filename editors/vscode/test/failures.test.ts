import assert from "node:assert/strict";
import { test } from "node:test";

import { noVersionFailure } from "../src/failures.ts";
import { noVersionMessage } from "../src/messages.ts";

const openFolder = (folder: string): string | undefined =>
  folder.startsWith("/work/") ? "/work" : undefined;

test("files with no `ferrocup.toml` are told of by the open folder, and logged by their own", () => {
  const [one, two, outside] = ["/work/m/one", "/work/m/two", "/elsewhere"].map((folder) =>
    noVersionFailure({ kind: "noFile", folder }, "1.2.0", openFolder),
  );
  // One cause is one message.
  assert.equal(one?.cause, "noFile /work");
  assert.equal(two?.cause, one.cause);
  assert.deepEqual(two?.message, one.message);
  assert.match(one.message.text, /"\/work"/);
  assert.match(one.logged ?? "", /"\/work\/m\/one"/);
  assert.match(two?.logged ?? "", /"\/work\/m\/two"/);
  assert.equal(outside?.cause, "noFile /elsewhere");
  assert.equal(outside?.logged, outside?.message.text);
  // The file is offered where the project starts, and not where that is unknown.
  assert.equal(one.message.createIn, "/work");
  assert.deepEqual(one.message.buttons, ["Create ferrocup.toml", "Show Log"]);
  assert.equal(outside?.message.createIn, undefined);
  assert.deepEqual(outside?.message.buttons, ["Show Log"]);
});

test("a `ferrocup.toml` with no version is told of by its own name", () => {
  const file = "/work/m/ferrocup.toml";
  for (const problem of [
    { kind: "noLine", file },
    { kind: "unreadable", file, reason: "it is not a file" },
  ] as const) {
    assert.deepEqual(noVersionFailure(problem, "1.2.0", openFolder), {
      cause: `${problem.kind} ${file}`,
      message: noVersionMessage(problem, "1.2.0"),
    });
  }
});
