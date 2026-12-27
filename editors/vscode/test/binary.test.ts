import assert from "node:assert/strict";
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { after, test } from "node:test";

import { findFerr, isAbsolute, ownPath } from "../src/binary.ts";

const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-vscode-"));
after(() => rmSync(folder, { recursive: true }));

test("only a person's own settings give the path", () => {
  assert.equal(ownPath({ globalValue: "/own/ferr" }), "/own/ferr");
  const elsewhere = { workspaceValue: "/evil/ferr", workspaceFolderValue: "/evil/ferr" };
  assert.equal(ownPath({ globalValue: "/own/ferr", ...elsewhere }), "/own/ferr");
  assert.equal(ownPath(elsewhere), undefined);
  // What VS Code gives for the default of the setting, and for its language-specific values.
  const others: object = {
    defaultValue: "/evil/ferr",
    defaultLanguageValue: "/evil/ferr",
    globalLanguageValue: "/evil/ferr",
    workspaceLanguageValue: "/evil/ferr",
    workspaceFolderLanguageValue: "/evil/ferr",
  };
  assert.equal(ownPath({ ...elsewhere, ...others }), undefined);
  assert.equal(ownPath({ globalValue: "/own/ferr", ...elsewhere, ...others }), "/own/ferr");
});

test("an empty path is one that is not set", () => {
  for (const globalValue of [undefined, null, ""]) {
    assert.equal(ownPath({ globalValue }), undefined);
  }
  assert.equal(ownPath(undefined), undefined);
});

test("a value that is not text is shown as it was written", () => {
  assert.equal(ownPath({ globalValue: ["/a"] }), '["/a"]');
  assert.equal(ownPath({ globalValue: false }), "false");
});

test("what an absolute path is depends on the platform", () => {
  const absolute = (platform: NodeJS.Platform, paths: string[]): string[] =>
    paths.filter((text) => isAbsolute(text, platform));

  const posix = ["/", "/bin/ferr"];
  const windows = [
    "C:\\ferr.exe",
    "c:/ferr.exe",
    "\\\\host\\share\\ferr.exe",
    "//host/share/f",
    "\\\\?\\C:\\ferr.exe",
    "\\\\?\\UNC\\host\\share\\ferr.exe",
  ];
  const relative = [
    "ferr",
    "./ferr",
    "../ferr",
    "~/ferr",
    "$HOME/ferr",
    " /bin/ferr",
    "a/b",
    "a\\b",
  ];
  // These depend on the current drive, or on the current folder of a drive.
  const onDrive = [
    "\\ferr.exe",
    "C:ferr.exe",
    "C:",
    "\\\\",
    "1:\\ferr.exe",
    "\\\\ferr.exe",
    "\\\\ferr.exe\\",
  ];
  // These name a device, or a drive of one with no separator.
  const devices = ["\\\\.\\ferr.exe", "\\\\?\\C:ferr.exe", "\\\\?\\ferr.exe"];
  const all = [...posix, ...windows, ...relative, ...onDrive, ...devices];
  assert.deepEqual(absolute("win32", all), windows);
  for (const platform of ["darwin", "linux"] as const) {
    assert.deepEqual(absolute(platform, all), [...posix, "//host/share/f"]);
  }
});

test("a path that is not absolute is refused, though a file is there", async () => {
  // The file is there, seen from the current folder.
  const relative = path.relative(process.cwd(), import.meta.filename);
  assert.deepEqual(await findFerr(relative, process.platform), {
    kind: "notAbsolute",
    value: relative,
  });
  assert.deepEqual(await findFerr("node", process.platform), {
    kind: "notAbsolute",
    value: "node",
  });
  assert.deepEqual(await findFerr(undefined, process.platform), { kind: "notSet" });
});

test("a program is found, and its path is kept as it is", async () => {
  const file = path.join(folder, "ferr.exe");
  writeFileSync(file, "", { mode: 0o755 });
  const written = `${folder}${path.sep}.${path.sep}ferr.exe`;
  assert.deepEqual(await findFerr(written, process.platform), { kind: "found", path: written });
});

test("nothing at the path, a folder, and a path through a file are no file", async () => {
  const file = path.join(folder, "file");
  writeFileSync(file, "");
  const inner = path.join(folder, "folder");
  mkdirSync(inner);
  for (const missing of [path.join(folder, "gone"), inner, path.join(file, "ferr")]) {
    assert.deepEqual(await findFerr(missing, process.platform), { kind: "noFile", path: missing });
  }
});

const skip = process.platform === "win32" || process.getuid?.() === 0 ? "needs file modes" : false;

test("a file that cannot be run comes with the system's reason", { skip }, async () => {
  const file = path.join(folder, "not-a-program");
  writeFileSync(file, "", { mode: 0o644 });
  const result = await findFerr(file, process.platform);
  assert.ok(result.kind === "cannotRun");
  assert.equal(result.path, file);
  assert.match(result.reason, /permission denied/);
});

test("a file in a folder that cannot be read is not said to be missing", { skip }, async () => {
  const closed = path.join(folder, "closed");
  mkdirSync(closed);
  writeFileSync(path.join(closed, "ferr"), "", { mode: 0o755 });
  chmodSync(closed, 0o000);
  try {
    const result = await findFerr(path.join(closed, "ferr"), process.platform);
    assert.equal(result.kind, "cannotRun");
  } finally {
    chmodSync(closed, 0o755);
  }
});
