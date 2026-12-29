import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { after, test } from "node:test";

import { VERSION_LINE, versionFor } from "../src/version.ts";

const root = mkdtempSync(path.join(tmpdir(), "ferrocup-vscode-"));
after(() => rmSync(root, { recursive: true }));

/** Makes a folder, with a `ferrocup.toml` when there is text for one. */
function folder(name: string, text?: string): string {
  const made = path.join(root, name);
  mkdirSync(made, { recursive: true });
  if (text !== undefined) {
    writeFileSync(path.join(made, "ferrocup.toml"), text);
  }
  return made;
}

const line = (version: string): string => `ferrocup-version = "${version}"\n`;
const read = (text: string): string | undefined => VERSION_LINE.exec(text)?.[1];

test("the expression is the one of the design document for the configuration", () => {
  const design = path.join(import.meta.dirname, "../../../docs/design/config.md");
  const blocks = readFileSync(design, "utf8").matchAll(/```text\r?\n(.*)\r?\n```/g);
  const expressions = [...blocks].map(([, text]) => text).filter((t) => t?.includes("-version"));
  assert.deepEqual(expressions, [VERSION_LINE.source]);
  assert.equal(VERSION_LINE.flags, "");
});

test("a version is read from a line of the one form", () => {
  assert.equal(read('ferrocup-version = "1.2.3"'), "1.2.3");
  assert.equal(read('java-version = 21\r\n\tferrocup-version="0.10.0" # why\r\n[x]\r\n'), "0.10.0");
  // The first line of the form counts.
  assert.equal(read(line("1.0.0") + line("2.0.0")), "1.0.0");
  for (const text of [
    "",
    "ferrocup-version = '1.2.3'",
    '"ferrocup-version" = "1.2.3"',
    'ferrocup-version = "1.2"',
    'ferrocup-version = "01.2.3"',
    'ferrocup-version = "1.2.3-beta"',
    'ferrocup-version = "../../1.2.3"',
    'ferrocup-version = "1.2.3" x',
    '# ferrocup-version = "1.2.3"',
    'my-ferrocup-version = "1.2.3"',
    'ferrocup-version = "1.2.3\n"',
  ]) {
    assert.equal(read(text), undefined, text);
  }
});

test("the closest file counts, in the folder or above it", async () => {
  const top = folder("a", line("1.0.0"));
  const nested = folder("a/nested", line("2.0.0"));
  const deep = folder("a/nested/x/y");
  const found = (at: string, version: string) => ({
    kind: "version",
    version,
    file: path.join(at, "ferrocup.toml"),
  });
  assert.deepEqual(await versionFor(top), found(top, "1.0.0"));
  assert.deepEqual(await versionFor(folder("a/x")), found(top, "1.0.0"));
  assert.deepEqual(await versionFor(nested), found(nested, "2.0.0"));
  assert.deepEqual(await versionFor(deep), found(nested, "2.0.0"));
  // A folder that is gone holds nothing.
  assert.deepEqual(await versionFor(path.join(top, "gone", "too")), found(top, "1.0.0"));
});

test("a closest file without a version is not passed over for one above it", async () => {
  folder("b", line("1.0.0"));
  const at = folder("b/none", "java-version = 21\n");
  const file = path.join(at, "ferrocup.toml");
  assert.deepEqual(await versionFor(at), { kind: "noLine", file });
  const taken = folder("b/folder");
  mkdirSync(path.join(taken, "ferrocup.toml"));
  assert.deepEqual(await versionFor(taken), {
    kind: "unreadable",
    file: path.join(taken, "ferrocup.toml"),
    reason: "it is not a file",
  });
});

test("a file that is saved in another way than `ferr` reads is told of as that", async () => {
  const at = folder("encoded");
  const file = path.join(at, "ferrocup.toml");
  const mark = Buffer.from([0xef, 0xbb, 0xbf]);
  const reasonFor = async (bytes: Buffer): Promise<string | undefined> => {
    writeFileSync(file, bytes);
    const named = await versionFor(at);
    return named.kind === "unreadable" ? named.reason : named.kind;
  };
  const text = line("1.0.0");
  assert.match(
    (await reasonFor(Buffer.concat([mark, Buffer.from(text)]))) ?? "",
    /byte-order mark/,
  );
  const utf16 = Buffer.concat([Buffer.from([0xff, 0xfe]), Buffer.from(text, "utf16le")]);
  assert.match((await reasonFor(utf16)) ?? "", /^it is not UTF-8/);
  assert.equal(await reasonFor(Buffer.from("# é\n")), "noLine");
  // With the line further down the version is read, and `ferr` says what is wrong itself.
  assert.equal(await reasonFor(Buffer.concat([mark, Buffer.from(`# a\n${text}`)])), "version");
});

test(
  "a link is read, and one that leads nowhere can't be",
  { skip: process.platform === "win32" && "a link needs a right there" },
  async () => {
    folder("c", line("1.0.0"));
    const other = folder("other", line("3.0.0"));
    const linked = folder("c/linked");
    symlinkSync(path.join(other, "ferrocup.toml"), path.join(linked, "ferrocup.toml"));
    const named = await versionFor(linked);
    assert.equal(named.kind === "version" && named.version, "3.0.0");
    const dangling = folder("c/dangling");
    symlinkSync(path.join(other, "gone"), path.join(dangling, "ferrocup.toml"));
    assert.equal((await versionFor(dangling)).kind, "unreadable");
    // The path is text: where a folder's link leads does not count.
    symlinkSync(other, path.join(root, "c", "to-other"));
    const inside = folder("other/inside");
    assert.ok(inside);
    rmSync(path.join(other, "ferrocup.toml"));
    const through = await versionFor(path.join(root, "c", "to-other", "inside"));
    assert.equal(through.kind === "version" && through.version, "1.0.0");
  },
);
