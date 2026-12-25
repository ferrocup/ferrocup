import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import { PROTOCOL_VERSIONS, isSupported, reported } from "../src/protocol.ts";

/** An answer to `initialize` as `ferr lsp` writes it, with this for `experimental`. */
const answer = (experimental: unknown) => ({
  capabilities: { positionEncoding: "utf-16", experimental },
  serverInfo: { name: "ferrocup", version: "1.2.3" },
});

test("the extension works with the server in this repository", () => {
  const source = path.join(import.meta.dirname, "../../../crates/ferrocup_lsp/src/server.rs");
  const version = /const PROTOCOL_VERSION: \w+ = (\d+);/.exec(readFileSync(source, "utf8"))?.[1];
  assert.ok(version, "server.rs has the version");
  assert.ok(PROTOCOL_VERSIONS.includes(Number(version)));
});

test("the versions of the protocol and of ferr are read from the answer", () => {
  assert.deepEqual(reported(answer({ protocolVersion: 1 })), { protocolVersion: 1, ferr: "1.2.3" });
  assert.deepEqual(reported(answer({ protocolVersion: 7, other: true })), {
    protocolVersion: 7,
    ferr: "1.2.3",
  });
});

test("a server that reports a version the extension works with is used", () => {
  for (const protocolVersion of PROTOCOL_VERSIONS) {
    assert.ok(isSupported(reported(answer({ protocolVersion }))));
  }
});

test("a server that reports another version, or none, is not used", () => {
  const higher = Math.max(...PROTOCOL_VERSIONS) + 1;
  const others = [0, -1, 1.5, higher, "1", null, [1], true];
  for (const experimental of [
    ...others.map((protocolVersion) => ({ protocolVersion })),
    {},
    null,
    undefined,
    1,
    [1],
  ]) {
    assert.ok(!isSupported(reported(answer(experimental))), JSON.stringify(experimental));
  }
});

test("a version that is not a number counts as none", () => {
  for (const protocolVersion of ["1", null, [1], true]) {
    assert.deepEqual(reported(answer({ protocolVersion })), { ferr: "1.2.3" });
  }
});

test("another program's version is not taken for that of ferr", () => {
  const serverInfo = { name: "another-server", version: "1.90.0" };
  assert.deepEqual(reported({ capabilities: {}, serverInfo }), {});
});

test("an answer of any shape is read without an error", () => {
  for (const anything of [undefined, null, 1, "x", [], {}, { capabilities: null, serverInfo: 1 }]) {
    assert.deepEqual(reported(anything), {});
  }
  // The version of `ferr` is text, and never decides.
  assert.deepEqual(reported({ serverInfo: { name: "ferrocup", version: 1 } }), {});
  assert.ok(!isSupported(reported({ serverInfo: { name: "ferrocup", version: "1" } })));
});
