import assert from "node:assert/strict";
import {
  chmodSync,
  mkdirSync,
  readFileSync,
  statSync,
  symlinkSync,
  truncateSync,
  writeFileSync,
} from "node:fs";
import { rename, rm } from "node:fs/promises";
import * as path from "node:path";
import { test } from "node:test";

import { type Place, copyFolder, fileNames, install } from "../src/install.ts";
import { type Copy, checkCopy } from "../src/installed.ts";
import type { Target } from "../src/signature.ts";
import { list, newPlace, systemError } from "./folders.ts";
import { keyPair, signed } from "./release.ts";

const pair = keyPair();
const keys = [keyPair().pem, pair.pem];
const version = "1.2.0";
const target: Target = "x86_64-unknown-linux-musl";
const other: Target = "x86_64-unknown-linux-gnu";

/** Installs a build whose signature is for the version and the target that are given last. */
async function put(
  place: Place,
  ofVersion = version,
  ofTarget: Target = target,
  signedVersion = ofVersion,
  signedTarget: Target = ofTarget,
): Promise<string> {
  const binary = Buffer.from(`ferr ${signedVersion} for ${signedTarget}\n`);
  const build = { binary, signature: signed(pair, signedVersion, signedTarget, binary) };
  assert.equal((await install(build, ofVersion, ofTarget, place)).kind, "installed");
  return copyFolder(place.cache, ofVersion, ofTarget);
}

const check = (place: Place, ofTarget: Target = target): Promise<Copy> =>
  checkCopy(version, ofTarget, keys, place);

/** What is in the cache's folder of copies, with a name for the random part. */
const copies = ({ cache }: Place): string[] =>
  list(path.join(cache, "ferr"))
    .map((name) => name.replace(/^\.bad-[0-9a-f]{16}(?=$|\/)/, "BAD"))
    .sort();

test("a copy that checks may be started, and is left as it is", async () => {
  const place = newPlace();
  for (const ofTarget of [target, "x86_64-pc-windows-msvc"] as const) {
    const folder = await put(place, version, ofTarget);
    const before = copies(place);
    const binary = path.join(folder, fileNames(ofTarget).binary);
    // Each start has a check of its own.
    for (let start = 0; start < 2; start += 1) {
      assert.deepEqual(await check(place, ofTarget), { kind: "good", binary });
    }
    assert.deepEqual(copies(place), before);
  }
});

test("a copy that is not there is not installed, and nothing is made or moved", async () => {
  const place = newPlace();
  assert.deepEqual(await check(place), { kind: "notInstalled" });
  assert.throws(() => list(place.cache), /ENOENT/);
  await put(place, "1.3.0");
  await put(place, version, other);
  const before = copies(place);
  // Another window's copy may be on its way. The check catches what a rename throws, so it is counted.
  let moves = 0;
  const counted = async (from: string, to: string): Promise<void> => {
    moves += 1;
    await rename(from, to);
  };
  assert.deepEqual(await check({ ...place, rename: counted }), { kind: "notInstalled" });
  assert.equal(moves, 0);
  assert.deepEqual(copies(place), before);
  const long = `1.2.${"3".repeat(300)}`;
  assert.deepEqual(await checkCopy(long, target, keys, place), { kind: "notInstalled" });
});

test("a copy that is not the release is moved aside, with every file in it", async () => {
  const change: [string, (place: Place) => Promise<unknown>][] = [
    [
      "a changed binary",
      async (place) => writeFileSync(path.join(await put(place), "ferr"), "another program"),
    ],
    [
      "a changed signature",
      async (place) => writeFileSync(path.join(await put(place), "ferr.sig"), "a signature"),
    ],
    ["another target's build", (place) => put(place, version, target, version, other)],
    ["another version's build", (place) => put(place, version, target, "1.1.0")],
  ];
  for (const [name, prepare] of change) {
    const place = newPlace();
    await prepare(place);
    const folder = copyFolder(place.cache, version, target);
    const program = readFileSync(path.join(folder, "ferr"));
    // The other target's copy is good, and stays.
    await put(place, version, other);
    const found = await check(place);
    assert.ok(found.kind === "movedAside", `${name}: ${JSON.stringify(found)}`);
    assert.equal(found.folder, folder);
    assert.equal(path.dirname(found.movedTo), path.join(place.cache, "ferr"));
    assert.deepEqual(readFileSync(path.join(found.movedTo, "ferr")), program);
    assert.deepEqual(copies(place), [
      "1.2.0",
      `1.2.0/${other}`,
      `1.2.0/${other}/ferr`,
      `1.2.0/${other}/ferr.sig`,
      "BAD",
      "BAD/ferr",
      "BAD/ferr.sig",
    ]);
    assert.equal((await check(place, other)).kind, "good");
    // The next need finds nothing, and a new copy takes the place.
    assert.deepEqual(await check(place), { kind: "notInstalled" });
    await put(place);
    assert.equal((await check(place)).kind, "good");
  }
});

test("a copy without its binary or its signature is moved aside", async () => {
  for (const missing of ["ferr", "ferr.sig"]) {
    for (const isFolder of [false, true]) {
      const place = newPlace();
      const file = path.join(await put(place), missing);
      await rm(file);
      if (isFolder) {
        mkdirSync(file);
      }
      assert.equal((await check(place)).kind, "movedAside", missing);
      const left = isFolder
        ? ["BAD/ferr", "BAD/ferr.sig"]
        : [`BAD/${missing === "ferr" ? "ferr.sig" : "ferr"}`];
      assert.deepEqual(copies(place), ["1.2.0", "BAD", ...left]);
    }
  }
});

test(
  "a file that can never be read is as good as missing",
  { skip: process.platform === "win32" && "a link needs a right there" },
  async () => {
    const place = newPlace();
    const program = path.join(await put(place), "ferr");
    // More than a download may have, and than Node reads. It takes no room on the disk.
    truncateSync(program, 2 ** 31 + 1);
    assert.equal((await check(place)).kind, "movedAside");
    const again = path.join(await put(place), "ferr");
    await rm(again);
    symlinkSync(again, again);
    assert.equal((await check(place)).kind, "movedAside");
    // A link in the place of the folder, to nothing.
    const folder = copyFolder(place.cache, version, target);
    symlinkSync(path.join(place.temporary, "nothing"), folder);
    assert.equal((await check(place)).kind, "movedAside");
  },
);

test("a file of more bytes than a download may have is no release, and is not read", async () => {
  const names = fileNames(target);
  // The signature of each copy is good, so only the size speaks against it.
  for (const [less, kind] of [
    [{ binary: 0, signature: 0 }, "good"],
    [{ binary: 1, signature: 0 }, "movedAside"],
    [{ binary: 0, signature: 1 }, "movedAside"],
  ] as const) {
    const place = newPlace();
    const folder = await put(place);
    const size = (name: string): number => statSync(path.join(folder, name)).size;
    const limits = {
      binary: size(names.binary) - less.binary,
      signature: size(names.signature) - less.signature,
    };
    assert.equal((await checkCopy(version, target, keys, place, 3, limits)).kind, kind);
  }
});

test("a file where the copy's folder goes is moved aside", async () => {
  const place = newPlace();
  const folder = copyFolder(place.cache, version, target);
  mkdirSync(path.dirname(folder), { recursive: true });
  writeFileSync(folder, "a file");
  assert.equal((await check(place)).kind, "movedAside");
  assert.deepEqual(copies(place), ["1.2.0", "BAD"]);
});

test("a copy that fails and cannot be moved aside stays, and is not started", async () => {
  const place = newPlace();
  const folder = await put(place, version, target, "1.1.0");
  const before = copies(place);
  for (const [platform, code, patience] of [
    ["win32", "EPERM", 120],
    ["win32", "EBUSY", 120],
    ["win32", "EACCES", 120],
    ["linux", "EACCES", 60_000],
    ["win32", "EROFS", 60_000],
  ] as const) {
    const rename = (): Promise<void> => Promise.reject(systemError(code));
    const refuses = { ...place, platform, patience, rename };
    assert.deepEqual(await check(refuses), { kind: "stuck", folder, reason: `${code}: refused` });
    assert.deepEqual(copies(place), before);
  }
});

test("on Windows a move that another window holds up is tried again", async () => {
  const place = newPlace();
  await put(place, version, target, "1.1.0");
  let tries = 0;
  const held = async (from: string, to: string): Promise<void> => {
    tries += 1;
    if (tries < 3) {
      throw systemError("EBUSY");
    }
    await rename(from, to);
  };
  const found = await check({ ...place, platform: "win32", rename: held });
  assert.equal(found.kind, "movedAside");
  assert.equal(tries, 3);
});

test("a copy that another window moves aside first is not installed", async () => {
  // The error is the usual one, or the one that Windows gives while the other window moves it.
  for (const code of [undefined, "EPERM"]) {
    const place = newPlace();
    await put(place, version, target, "1.1.0");
    const second = {
      ...place,
      rename: async (from: string, to: string) => {
        assert.equal((await check(place)).kind, "movedAside");
        if (code !== undefined) {
          throw systemError(code);
        }
        await rename(from, to);
      },
    };
    assert.deepEqual(await check(second), { kind: "notInstalled" });
  }
});

test("a good copy that another window puts there in the meantime is kept", async () => {
  // The other window's copy comes before the move, or once more after it.
  for (const isAgain of [false, true]) {
    const place = newPlace();
    const folder = await put(place, version, target, "1.1.0");
    let moves = 0;
    const second = {
      ...place,
      rename: async (from: string, to: string) => {
        moves += 1;
        if (moves === 1) {
          assert.equal((await check(place)).kind, "movedAside");
          await put(place);
        }
        await rename(from, to);
        if (moves === 1 && isAgain) {
          await put(place);
        }
      },
    };
    assert.deepEqual(await check(second), { kind: "good", binary: path.join(folder, "ferr") });
    assert.deepEqual((await check(place)).kind, "good");
  }
});

test("on Windows a good copy that was moved by chance goes back, also when that is held up", async () => {
  for (const [fails, patience, kind] of [
    [2, 60_000, "good"],
    // Something that holds it up for longer than the patience leaves it aside.
    [Infinity, 120, "notInstalled"],
  ] as const) {
    const place = newPlace();
    await put(place, version, target, "1.1.0");
    let tries = 0;
    const second = {
      ...place,
      platform: "win32" as const,
      patience,
      rename: async (from: string, to: string) => {
        if (path.basename(to) === target) {
          tries += 1;
          if (tries <= fails) {
            throw systemError("EBUSY");
          }
        } else {
          assert.equal((await check(place)).kind, "movedAside");
          await put(place);
        }
        await rename(from, to);
      },
    };
    assert.equal((await check(second)).kind, kind);
    assert.ok(fails === 2 ? tries === 3 : tries > 1, String(tries));
  }
});

test("a copy that another window replaces before the move is checked afresh", async () => {
  // The other window's copy is there by the time the system says that the bad one is gone.
  for (const [isGood, kind] of [
    [true, "good"],
    [false, "movedAside"],
  ] as const) {
    const place = newPlace();
    await put(place, version, target, "1.1.0");
    let moves = 0;
    const second = {
      ...place,
      rename: async (from: string, to: string) => {
        moves += 1;
        if (moves === 1) {
          assert.equal((await check(place)).kind, "movedAside");
          await put(place, version, target, isGood ? version : "1.1.0");
          throw systemError("ENOENT");
        }
        await rename(from, to);
      },
    };
    assert.equal((await check(second)).kind, kind);
    assert.equal(moves, isGood ? 1 : 2);
  }
});

test("a move that always finds nothing to move ends as one that is refused", async () => {
  const place = newPlace();
  const folder = await put(place, version, target, "1.1.0");
  const rename = (): Promise<void> => Promise.reject(systemError("ENOENT"));
  assert.deepEqual(await check({ ...place, rename }), {
    kind: "stuck",
    folder,
    reason: "ENOENT: refused",
  });
});

test("eight windows that find one bad copy at once move it aside once", async () => {
  const place = newPlace();
  await put(place, version, target, "1.1.0");
  const found = await Promise.all(Array.from({ length: 8 }, () => check(place)));
  assert.equal(found.filter(({ kind }) => kind === "movedAside").length, 1);
  assert.equal(found.filter(({ kind }) => kind === "notInstalled").length, 7);
});

test(
  "a file that cannot be read moves nothing",
  {
    skip:
      (process.platform === "win32" || process.getuid?.() === 0) &&
      "the permissions of a file do not stop this person",
  },
  async () => {
    for (const name of ["ferr", "ferr.sig"]) {
      const place = newPlace();
      const folder = await put(place);
      const file = path.join(folder, name);
      chmodSync(file, 0);
      const before = copies(place);
      const found = await check(place);
      assert.ok(found.kind === "unreadable", JSON.stringify(found));
      assert.equal(found.folder, folder);
      assert.match(found.reason, /EACCES/);
      assert.deepEqual(copies(place), before);
      chmodSync(file, 0o600);
      assert.equal((await check(place)).kind, "good");
    }
  },
);

test("with no key nothing is read or moved", async () => {
  const place = newPlace();
  await put(place, version, target, "1.1.0");
  const before = copies(place);
  assert.deepEqual(await checkCopy(version, target, [], place), { kind: "noKeys" });
  assert.deepEqual(copies(place), before);
});

test("a version that is not three numbers names no folder", async () => {
  const place = newPlace();
  const outside = path.join(place.cache, "elsewhere", target);
  mkdirSync(outside, { recursive: true });
  for (const bad of ["../elsewhere", "", ".", "1.2.0/../../elsewhere"]) {
    assert.deepEqual(await checkCopy(bad, target, keys, place), { kind: "notInstalled" }, bad);
  }
  assert.deepEqual(list(place.cache), ["elsewhere", `elsewhere/${target}`]);
});

test(
  "a link to a file is checked by what it leads to",
  { skip: process.platform === "win32" && "a link needs a right there" },
  async () => {
    const place = newPlace();
    const program = path.join(await put(place), "ferr");
    const moved = path.join(place.temporary, "moved");
    await rename(program, moved);
    symlinkSync(moved, program);
    assert.equal((await check(place)).kind, "good");
    writeFileSync(moved, "another program");
    assert.equal((await check(place)).kind, "movedAside");
    assert.equal(readFileSync(moved, "utf8"), "another program");
  },
);
