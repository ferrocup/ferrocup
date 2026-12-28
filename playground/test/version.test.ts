import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import manifest from "../package.json" with { type: "json" };
import { VERSION_LINE, namedVersion, withVersion } from "../src/version.ts";

const root = path.join(import.meta.dirname, "../..");

test("the expression is the one of the design document for the configuration", () => {
  const design = readFileSync(path.join(root, "docs/design/config.md"), "utf8");
  const blocks = design.matchAll(/```text\r?\n(.*)\r?\n```/g);
  const expressions = [...blocks].map(([, text]) => text).filter((t) => t?.includes("-version"));
  assert.deepEqual(expressions, [VERSION_LINE.source]);
  assert.equal(VERSION_LINE.flags, "");
});

test("the version of the package is the one of the workspace", () => {
  const workspace = readFileSync(path.join(root, "Cargo.toml"), "utf8");
  assert.equal(/^version = "(.*)"$/m.exec(workspace)?.[1], manifest.version);
});

test("the version is changed, and nothing else", () => {
  const before = 'java-version = 21\n ferrocup-version="0.1.0" # not "0.1.0"$&\n[formatter]\n';
  assert.equal(namedVersion(before), "0.1.0");
  assert.equal(
    withVersion(before, "2.0.0"),
    'java-version = 21\n ferrocup-version="2.0.0" # not "0.1.0"$&\n[formatter]\n',
  );
});

test("a text with no line of the one form stays as it is", () => {
  for (const text of ["", "ferrocup-version = '1.2.3'\n", '# ferrocup-version = "1.2.3"\n']) {
    assert.equal(namedVersion(text), undefined);
    assert.equal(withVersion(text, "2.0.0"), text);
  }
});
