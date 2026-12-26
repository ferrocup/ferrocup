import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { type TestContext, test } from "node:test";

import {
  allowedLicenses,
  bundled,
  isAccepted,
  notices,
  packageFolders,
  readPackage,
  withDependencies,
} from "../scripts/notices.ts";

const allowed = new Set(["Apache-2.0", "MIT"]);

/** A folder with these files, which goes when the test ends. */
function folderOf(t: TestContext, files: Readonly<Record<string, string | Uint8Array>>): string {
  const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-notices-"));
  t.after(() => rmSync(folder, { recursive: true }));
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(folder, name)), { recursive: true });
    writeFileSync(path.join(folder, name), content);
  }
  return folder;
}

const manifest = JSON.stringify({ name: "a", version: "1.0.0", license: "MIT" });

test("the allowed licenses are the ones under [licenses], and a comment allows none", () => {
  const deny = `[bans]
allow = ["bans"]
[licenses]
# allow = ["comment"]
allow = [
  "MIT", # "GPL-3.0"
  "Apache-2.0",
]
[sources]
allow = ["sources"]
`;
  assert.deepEqual([...allowedLicenses(deny)], ["MIT", "Apache-2.0"]);
  assert.deepEqual([...allowedLicenses(deny.replaceAll("\n", "\r\n"))], ["MIT", "Apache-2.0"]);
  for (const none of ["", '[bans]\nallow = ["MIT"]\n', "[licenses]\nallow = []\n"]) {
    assert.throws(() => allowedLicenses(none), /no list `allow`/);
  }
});

test("an expression is accepted when allowed licenses alone meet it", () => {
  const good = [
    "MIT",
    "MIT OR GPL-3.0",
    "GPL-3.0 OR MIT",
    "(MIT AND Apache-2.0)",
    "GPL-3.0 AND X OR MIT",
  ];
  for (const expression of good) {
    assert.equal(isAccepted(expression, allowed), true, expression);
  }
  const bad = ["", "GPL-3.0", "MIT AND GPL-3.0", "MIT AND (GPL-3.0 OR X)", "MIT WITH X", "MIT MIT"];
  bad.push("(MIT", "MIT)", "MIT OR", "OR MIT", "()", "SEE LICENSE IN LICENSE", "mit");
  for (const expression of bad) {
    assert.equal(isAccepted(expression, allowed), false, expression);
  }
});

test("a module belongs to the innermost package, and one of no package stops the work", () => {
  const extension = path.join(path.sep, "x", "editors", "vscode");
  const store = path.join(path.sep, "x", "node_modules", ".pnpm", "a@1.0.0", "node_modules");
  const own = path.join(extension, "src", "extension.ts");
  const ids = [
    own,
    path.join(store, "a", "lib", "main.js"),
    path.join(store, "a", "lib", "other.js"),
    path.join(store, "@b", "c", "main.js"),
    path.join(store, "a", "node_modules", "d", "main.js"),
    "\0rolldown/runtime.js",
  ];
  assert.deepEqual(packageFolders(ids, extension), [
    path.join(store, "a"),
    path.join(store, "@b", "c"),
    path.join(store, "a", "node_modules", "d"),
    path.join(extension, "node_modules", "rolldown"),
  ]);
  const strays = [
    path.join(path.sep, "x", "elsewhere", "main.js"),
    path.join(extension, "test", "release.ts"),
    path.join(extension, "src-other", "main.ts"),
    "\0another/runtime.js",
  ];
  for (const stray of strays) {
    assert.throws(() => packageFolders([own, stray], extension), /is in no npm package/, stray);
  }
});

test("a package brings the ones it depends on, however far down, and Rolldown brings none", (t) => {
  const depends = (...names: string[]): string =>
    JSON.stringify({ dependencies: Object.fromEntries(names.map((name) => [name, "1"])) });
  const root = realpathSync(
    folderOf(t, {
      "node_modules/a/package.json": depends("@b/c"),
      "node_modules/@b/c/package.json": depends("d", "a"),
      "node_modules/@b/c/node_modules/d/package.json": "{}",
      "node_modules/d/package.json": depends("not-installed"),
      "node_modules/rolldown/package.json": depends("not-installed"),
    }),
  );
  const at = (...parts: string[]): string => path.join(root, "node_modules", ...parts);
  const rolldown = at("rolldown");
  assert.deepEqual(withDependencies([at("a"), rolldown], rolldown), [
    at("a"),
    rolldown,
    at("@b", "c"),
    at("@b", "c", "node_modules", "d"),
  ]);
  assert.throws(
    () => withDependencies([at("d")], rolldown),
    /not-installed, which is not installed/,
  );
});

test("every license text that a package ships is copied, with line feeds", (t) => {
  const folder = folderOf(t, {
    "package.json": manifest,
    "License.txt": "\uFEFFone\r\ntwo\r\n\r\n",
    "THIRD-PARTY-LICENSE": "third",
    "ThirdPartyNotices.txt": "notices\n",
    COPYING: "copying\n",
    "README.md": "not a license",
    "notice.js": "code",
    "licenses/MIT": "in a folder",
  });
  assert.deepEqual(readPackage(folder, allowed), {
    name: "a",
    version: "1.0.0",
    license: "MIT",
    texts: [
      ["COPYING", "copying\n"],
      ["License.txt", "one\ntwo\n"],
      ["THIRD-PARTY-LICENSE", "third\n"],
      ["ThirdPartyNotices.txt", "notices\n"],
    ],
  });
});

test("a package that can't be listed whole stops the work", (t) => {
  const cases: readonly (readonly [Record<string, string | Uint8Array>, RegExp])[] = [
    [{ "package.json": manifest }, /a 1\.0\.0 ships no license text/],
    [{ "package.json": manifest, LICENSE: " \n" }, /is empty/],
    [{ "package.json": manifest, LICENSE: new Uint8Array([0xff]) }, /not valid/],
    [{ "package.json": '{"name":"a","version":"1.0.0"}', LICENSE: "x" }, /not one that deny\.toml/],
    [{ "package.json": manifest.replace("MIT", "GPL-3.0"), LICENSE: "x" }, /"GPL-3\.0"/],
    [{ "package.json": '{"license":"MIT"}', LICENSE: "x" }, /no name or no version/],
  ];
  for (const [files, message] of cases) {
    assert.throws(() => readPackage(folderOf(t, files), allowed), message);
  }
});

test("a package that is an exception may have its one other license, and no other package may", (t) => {
  const licenseOf = (name: string, license: string): string =>
    readPackage(
      folderOf(t, {
        "package.json": JSON.stringify({ name, version: "1.0.0", license }),
        LICENSE: "x",
      }),
      allowed,
    ).license;
  assert.equal(licenseOf("minimatch", "BlueOak-1.0.0"), "BlueOak-1.0.0");
  assert.equal(licenseOf("semver", "ISC"), "ISC");
  assert.equal(licenseOf("semver", "MIT"), "MIT");
  for (const [name, license] of [
    ["a", "ISC"],
    ["a", "BlueOak-1.0.0"],
    ["semver", "BlueOak-1.0.0"],
    ["semver", "ISC AND GPL-3.0"],
  ] as const) {
    assert.throws(() => licenseOf(name, license), /it is no exception/, `${name} ${license}`);
  }
});

test("a text is printed once, and packages are in the order of their names", () => {
  const made = (
    name: string,
    texts: readonly (readonly [string, string])[],
    version = "1.0.0",
  ) => ({
    name,
    version,
    license: "MIT",
    texts,
  });
  const list = notices([
    made("b", [
      ["COPYING", "B's\n"],
      ["LICENSE", "A's\n"],
    ]),
    made("a", [["LICENSE", "A's\n"]], "1.10.0"),
    made("a", [["LICENSE", "A's\n"]], "1.9.0"),
  ]);
  assert.equal(
    list.slice(list.indexOf("\n\n\n")),
    `


a 1.9.0
license: MIT


--- LICENSE
A's


a 1.10.0
license: MIT


--- LICENSE: the same text as LICENSE of a 1.9.0 above


b 1.0.0
license: MIT


--- COPYING
B's

--- LICENSE: the same text as LICENSE of a 1.9.0 above
`,
  );
});

test("a package of which only a constant is used is found", async (t) => {
  const folder = folderOf(t, {
    "main.js": 'import { LIMIT } from "a";\nconsole.log(LIMIT);\n',
    "node_modules/a/package.json": '{"name":"a","version":"1.0.0","main":"code.js"}',
    "node_modules/a/code.js": "export const LIMIT = 99;\n",
  });
  const ids = await bundled({ input: path.join(folder, "main.js"), output: { format: "cjs" } });
  assert.ok(
    ids.some((id) => id.endsWith(path.join("node_modules", "a", "code.js"))),
    ids.join(", "),
  );
});
