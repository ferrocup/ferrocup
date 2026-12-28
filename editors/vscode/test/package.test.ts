import assert from "node:assert/strict";
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { type TestContext, test } from "node:test";

import manifest from "../package.json" with { type: "json" };
import { makePackage } from "../scripts/package.ts";
import { entries } from "../scripts/zip.ts";

/** 2026-12-25 12:34:56 UTC. */
const SECONDS = 1_798_202_096;

const FILES: Readonly<Record<string, string>> = {
  "extension/LICENSE-APACHE": "LICENSE-APACHE",
  "extension/LICENSE-MIT": "LICENSE-MIT",
  "extension/NOTICES.txt": "editors/vscode/NOTICES.txt",
  "extension/dist/extension.cjs": "editors/vscode/dist/extension.cjs",
  "extension/package.json": "editors/vscode/package.json",
  "extension/readme.md": "editors/vscode/README.md",
};

/** A repository of the test's own, with files beside the ones that ship. */
function repository(t: TestContext) {
  const root = mkdtempSync(path.join(tmpdir(), "ferrocup-package-test-"));
  t.after(() => rmSync(root, { recursive: true }));
  const write = (name: string, text: string): void => {
    const file = path.join(root, name);
    mkdirSync(path.dirname(file), { recursive: true });
    writeFileSync(file, text);
  };
  for (const file of Object.values(FILES)) {
    write(file, `the text of ${file}\n`);
  }
  write(
    "editors/vscode/README.md",
    "# Ferrocup\n\nSee [this](docs/a.md), ![that](b.png) and #12.\n",
  );
  write("editors/vscode/package.json", JSON.stringify({ ...manifest, version: "1.2.0" }));
  write("editors/vscode/dist/extension.cjs.map", "{}");
  write("editors/vscode/src/keys.ts", "keys");
  write("editors/vscode/.env", "A=b");
  write("editors/vscode/CHANGELOG.md", "# Changes");
  return { root, write };
}

test("the package holds the files that ship and no other, as they are", async (t) => {
  const { root } = repository(t);
  const made = await makePackage(root, SECONDS, path.join(root, "out", "folder"));
  assert.equal(made, path.join(root, "out", "folder", "ferrocup-1.2.0.vsix"));
  const files = [...entries(readFileSync(made))];
  assert.deepEqual(
    files.map(({ name }) => name).sort(),
    ["[Content_Types].xml", ...Object.keys(FILES), "extension.vsixmanifest"].sort(),
  );
  for (const { name, bytes } of files) {
    const file = FILES[name];
    if (file !== undefined) {
      assert.deepEqual(bytes, readFileSync(path.join(root, file)), name);
    }
  }
  const listing = files.find(({ name }) => name === "extension.vsixmanifest");
  assert.match(String(listing?.bytes), / Id="ferrocup" Version="1\.2\.0" Publisher="ferrocup" /);
});

test("the manifest names the files that ship, but for the two that are always taken", () => {
  const always = ["extension/package.json", "extension/readme.md"];
  const named = Object.keys(FILES).filter((name) => !always.includes(name));
  assert.deepEqual(manifest.files.map((name) => `extension/${name}`).sort(), named.sort());
});

test("the same files and the same time give the same package", async (t) => {
  const { root, write } = repository(t);
  const zone = process.env["TZ"];
  t.after(() => {
    delete process.env["TZ"];
    if (zone !== undefined) {
      process.env["TZ"] = zone;
    }
  });
  const packages = [];
  for (const [TZ, mode] of [
    ["Asia/Tokyo", 0o600],
    ["America/New_York", 0o664],
  ] as const) {
    process.env["TZ"] = TZ;
    for (const file of Object.values(FILES)) {
      chmodSync(path.join(root, file), mode);
    }
    // Each file is written again, so it has another time.
    write("LICENSE-MIT", "the same");
    packages.push(readFileSync(await makePackage(root, SECONDS, path.join(root, TZ))));
  }
  assert.deepEqual(packages[0], packages[1]);
  // The day and the time as a `.zip` file writes them, in steps of two seconds.
  const day = ((2026 - 1980) << 9) | (12 << 5) | 25;
  const time = (12 << 11) | (34 << 5) | (56 / 2);
  for (const entry of entries(packages[0] ?? Buffer.alloc(0))) {
    assert.deepEqual([entry.day, entry.time], [day, time], entry.name);
  }
});

test("no package is made without a file that ships, or without a time", async (t) => {
  const { root } = repository(t);
  for (const seconds of [Number.NaN, 0, 1.5e9 + 0.5]) {
    await assert.rejects(makePackage(root, seconds, root), /whole number of seconds/);
  }
  rmSync(path.join(root, "LICENSE-APACHE"));
  await assert.rejects(makePackage(root, SECONDS, root), /LICENSE-APACHE/);
});

test("the tools that make, sign and publish a package are not in the notices", () => {
  const root = path.join(import.meta.dirname, "..", "..", "..");
  const lists = path.join(root, "crates", "ferrocup_cli", "notices");
  const files = readdirSync(lists).map((name) => path.join(lists, name));
  assert.ok(files.length > 0);
  for (const file of [...files, path.join(root, "editors", "vscode", "NOTICES.txt")]) {
    // `@vscode/vsce`, `@vscode/vsce-sign` and the packages for each platform. The last two are under
    // terms that let nobody pass them on. `ovsx` only publishes.
    assert.doesNotMatch(readFileSync(file, "utf8"), /vsce|ovsx/i, file);
  }
});
