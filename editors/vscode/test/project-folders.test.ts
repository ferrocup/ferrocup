import assert from "node:assert/strict";
import * as path from "node:path";
import { test } from "node:test";

import { isWithin, projectsOfFile, projectsOfWindow } from "../src/folders.ts";
import type { Named } from "../src/version.ts";

/** Finds as `versionFor` does, where these folders have a `ferrocup.toml`. */
const finder =
  (...folders: string[]) =>
  async (folder: string): Promise<Named> => {
    const known = folders.map((one) => path.resolve(one));
    for (let at = path.resolve(folder); ; at = path.dirname(at)) {
      if (known.includes(at)) {
        return { kind: "noLine", file: path.join(at, "ferrocup.toml") };
      }
      if (path.dirname(at) === at) {
        return { kind: "noFile", folder };
      }
    }
  };
const at = (...folders: string[]): string[] => folders.map((folder) => path.resolve(folder));

test("a file is in each project from its own folder up to the open one, the closest first", async () => {
  const file = path.resolve("/w/a/b/c/X.java");
  const find = finder("/w", "/w/a/b", "/");
  assert.deepEqual(await projectsOfFile(file, path.resolve("/w"), find), at("/w/a/b", "/w"));
  // What is above the open folder is no project of its own, and applies to the open one.
  assert.deepEqual(await projectsOfFile(file, path.resolve("/w/a"), find), at("/w/a/b", "/w/a"));
  assert.deepEqual(await projectsOfFile(file, path.resolve("/w/a/b"), find), at("/w/a/b"));
  assert.deepEqual(await projectsOfFile(file, path.resolve("/w"), finder("/w/a")), at("/w/a"));
  assert.deepEqual(await projectsOfFile(file, path.resolve("/w"), finder()), []);
});

test("a file outside every open folder is in the closest project alone", async () => {
  const file = path.resolve("/other/a/X.java");
  assert.deepEqual(
    await projectsOfFile(file, undefined, finder("/other/a", "/other")),
    at("/other/a"),
  );
  assert.deepEqual(await projectsOfFile(file, undefined, finder("/")), at("/"));
  assert.deepEqual(await projectsOfFile(file, undefined, finder("/w")), []);
});

test("with no file the projects are the open folders that a `ferrocup.toml` applies to", async () => {
  const open = at("/one", "/two/a", "/three");
  assert.deepEqual(await projectsOfWindow(open, finder("/one", "/two")), at("/one", "/two/a"));
});

test("a folder is within itself and those above it", () => {
  for (const [folder, inner, expected] of [
    ["/w", "/w", true],
    ["/w", "/w/a", true],
    ["/w", "/w/..a", true],
    ["/w", "/wa", false],
    ["/w/a", "/w", false],
    ["/", "/w", true],
  ] as const) {
    assert.equal(isWithin(folder, inner, path.posix), expected, `${folder} ${inner}`);
  }
  assert.ok(isWithin("C:\\w", "c:\\W\\a", path.win32));
  assert.ok(!isWithin("C:\\w", "D:\\w\\a", path.win32));
});
