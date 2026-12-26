import assert from "node:assert/strict";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { rename } from "node:fs/promises";
import type { ServerResponse } from "node:http";
import * as path from "node:path";
import { test } from "node:test";

import {
  Installer,
  type Obtained,
  type Place,
  copyFolder,
  fileNames,
  install,
} from "../src/install.ts";
import type { Target } from "../src/signature.ts";
import { list, mode, newPlace, systemError } from "./folders.ts";
import { keyPair, signed } from "./release.ts";
import { type TestServer, serve } from "./server.ts";

const pair = keyPair();
const version = "1.2.0";
const target: Target = "x86_64-unknown-linux-musl";
const binary = Buffer.from("a build of ferr\n");
const signature = signed(pair, version, target, binary);
const build = { binary, signature };

/** What the cache holds with this one copy, and nothing else. */
const oneCopy = [
  "ferr",
  "ferr/1.2.0",
  `ferr/1.2.0/${target}`,
  `ferr/1.2.0/${target}/ferr`,
  `ferr/1.2.0/${target}/ferr.sig`,
];

/** A rename that refuses to leave the folder for temporary files, as another file system would. */
const twoFileSystems = (from: string, to: string): Promise<void> =>
  path.basename(from).startsWith("ferrocup-")
    ? Promise.reject(systemError("EXDEV"))
    : rename(from, to);

function holdsTheCopy({ cache, temporary }: Place): void {
  assert.deepEqual(list(cache), oneCopy);
  assert.deepEqual(list(temporary), []);
  const folder = copyFolder(cache, version, target);
  const found = [
    readFileSync(path.join(folder, "ferr")),
    readFileSync(path.join(folder, "ferr.sig")),
  ];
  assert.deepEqual(found, [binary, signature]);
}

/** Refuses to be the one that installs: something of another window's is there. */
function putTheOther({ cache }: Place): void {
  const folder = copyFolder(cache, version, target);
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, "ferr"), "the other window's");
}

function keepsTheOther({ cache, temporary }: Place): void {
  assert.deepEqual(list(cache), oneCopy.slice(0, 4));
  assert.deepEqual(list(temporary), []);
  const program = path.join(copyFolder(cache, version, target), "ferr");
  assert.equal(readFileSync(program, "utf8"), "the other window's");
}

test("a build becomes a copy, with nothing left beside it", async () => {
  for (const place of [newPlace(), newPlace({ rename: twoFileSystems })]) {
    const folder = copyFolder(place.cache, version, target);
    assert.deepEqual(await install(build, version, target, place), { kind: "installed", folder });
    holdsTheCopy(place);
  }
});

test("the layout is the one that every tool shares", () => {
  assert.equal(
    copyFolder(path.join("a", "ferrocup"), version, target),
    path.join("a", "ferrocup", "ferr", "1.2.0", "x86_64-unknown-linux-musl"),
  );
  assert.deepEqual(fileNames(target), { binary: "ferr", signature: "ferr.sig" });
  const windows = { binary: "ferr.exe", signature: "ferr.sig" };
  assert.deepEqual(fileNames("aarch64-pc-windows-msvc"), windows);
});

test("copies of two targets and of two versions sit side by side", async () => {
  const place = newPlace();
  for (const [ofVersion, ofTarget] of [
    ["1.2.0", target],
    ["1.2.0", "x86_64-pc-windows-msvc"],
    ["1.3.0", target],
  ] as const) {
    assert.equal((await install(build, ofVersion, ofTarget, place)).kind, "installed");
  }
  assert.deepEqual(
    list(place.cache).filter((name) => /\/ferr(\.exe)?$/.test(name)),
    [
      "ferr/1.2.0/x86_64-pc-windows-msvc/ferr.exe",
      `ferr/1.2.0/${target}/ferr`,
      `ferr/1.3.0/${target}/ferr`,
    ],
  );
});

test(
  "each folder that is made is its owner's alone, and the binary can run",
  { skip: process.platform === "win32" && "Windows has no such permissions" },
  async () => {
    const staged: string[] = [];
    const names: string[] = [];
    const place = newPlace({
      rename: async (from, to) => {
        staged.push(mode(from));
        names.push(path.basename(from));
        await twoFileSystems(from, to);
      },
    });
    const { cache } = place;
    assert.equal((await install(build, version, target, place)).kind, "installed");
    // The one for temporary files, and the one beside the target.
    assert.deepEqual(staged, ["700", "700"]);
    assert.match(names[1] ?? "", /^\./, "a name that is never taken for a target");
    const folder = copyFolder(cache, version, target);
    for (let made = folder; made !== path.dirname(path.dirname(path.dirname(cache)));) {
      assert.equal(mode(made), "700", made);
      made = path.dirname(made);
    }
    assert.equal(mode(path.join(folder, "ferr")), "700");
  },
);

test("the old name of a folder that was moved is left alone", async () => {
  // Another program may take the name as soon as it is free.
  for (const isElsewhere of [false, true]) {
    const taken: string[] = [];
    const place = newPlace({
      rename: async (from, to) => {
        await (isElsewhere ? twoFileSystems : rename)(from, to);
        mkdirSync(from);
        writeFileSync(path.join(from, "a file"), "somebody's");
        taken.push(from);
      },
    });
    assert.equal((await install(build, version, target, place)).kind, "installed");
    assert.equal(taken.length, 1);
    assert.deepEqual(list(taken[0] ?? ""), ["a file"]);
  }
});

test("a copy that is there already stays", async () => {
  const place = newPlace();
  putTheOther(place);
  assert.equal((await install(build, version, target, place)).kind, "installed");
  keepsTheOther(place);
});

test("a copy that comes in the meantime stays", async () => {
  // What Linux and macOS give, what POSIX also allows, and what Windows gives.
  for (const [code, platform] of [
    ["ENOTEMPTY", "linux"],
    ["EEXIST", "linux"],
    ["EPERM", "win32"],
  ] as const) {
    for (const isElsewhere of [false, true]) {
      const place = newPlace({
        platform,
        rename: async (from) => {
          if (isElsewhere && path.basename(from).startsWith("ferrocup-")) {
            throw systemError("EXDEV");
          }
          putTheOther(place);
          throw systemError(code);
        },
      });
      assert.equal((await install(build, version, target, place)).kind, "installed", code);
      keepsTheOther(place);
    }
  }
});

test("on Windows a rename that a scanner holds up is tried again", async () => {
  for (const code of ["EPERM", "EACCES", "EBUSY"]) {
    let tries = 0;
    const place = newPlace({
      platform: "win32",
      rename: (from, to) => {
        tries += 1;
        return tries < 3 ? Promise.reject(systemError(code)) : rename(from, to);
      },
    });
    assert.equal((await install(build, version, target, place)).kind, "installed", code);
    assert.equal(tries, 3);
    holdsTheCopy(place);
  }
});

test("an install that fails says why and leaves nothing", async () => {
  for (const [platform, code, patience] of [
    ["win32", "EPERM", 120],
    ["linux", "EPERM", 60_000],
    ["linux", "ENOSPC", 60_000],
    ["win32", "ENOSPC", 60_000],
  ] as const) {
    const place = newPlace({
      platform,
      patience,
      rename: () => Promise.reject(systemError(code)),
    });
    assert.deepEqual(await install(build, version, target, place), {
      kind: "notInstalled",
      folder: copyFolder(place.cache, version, target),
      reason: `${code}: refused`,
    });
    assert.deepEqual(list(place.cache), ["ferr", "ferr/1.2.0"]);
    assert.deepEqual(list(place.temporary), []);
  }
});

test("a rename that is refused as between file systems both times is a failure", async () => {
  const place = newPlace({ rename: () => Promise.reject(systemError("EXDEV")) });
  assert.equal((await install(build, version, target, place)).kind, "notInstalled");
  assert.deepEqual(list(place.cache), ["ferr", "ferr/1.2.0"]);
  assert.deepEqual(list(place.temporary), []);
});

test("with no folder for temporary files, or a file where the cache goes, nothing is changed", async () => {
  const none = newPlace();
  const gone = { ...none, temporary: path.join(none.temporary, "gone") };
  assert.equal((await install(build, version, target, gone)).kind, "notInstalled");
  const blocked = newPlace();
  mkdirSync(path.dirname(blocked.cache), { recursive: true });
  writeFileSync(blocked.cache, "a file");
  assert.equal((await install(build, version, target, blocked)).kind, "notInstalled");
  assert.deepEqual(list(blocked.temporary), []);
  assert.equal(readFileSync(blocked.cache, "utf8"), "a file");
});

// The download and the install together.

const release = (): Promise<TestServer> =>
  serve((request, response) => {
    response.end(request.url?.endsWith(".sig") === true ? signature : binary);
  });

test("two windows that need one version at once leave one good copy", async () => {
  await using server = await release();
  for (const more of [{}, { rename: twoFileSystems }]) {
    const place = newPlace(more);
    const from = { keys: [pair.pem], source: server.source };
    const windows = Array.from({ length: 8 }, () => new Installer(place, from));
    const outcomes: Obtained[] = await Promise.all(
      windows.map((one) => one.obtain(version, target)),
    );
    const folder = copyFolder(place.cache, version, target);
    assert.deepEqual(
      outcomes,
      windows.map(() => ({ kind: "installed", folder })),
    );
    holdsTheCopy(place);
  }
});

test("a second need in one window waits for the first download", async () => {
  await using server = await release();
  const installer = new Installer(newPlace(), { keys: [pair.pem], source: server.source });
  const [first, second] = [installer.obtain(version, target), installer.obtain(version, target)];
  assert.deepEqual(await first, await second);
  assert.equal(server.requests.length, 2);
  // Once it is over, the next need asks again.
  await installer.obtain(version, target);
  assert.equal(server.requests.length, 4);
});

test("a download that goes wrong puts nothing anywhere", async () => {
  await using elsewhere = await release();
  const limits = { binary: binary.length, signature: 256, idle: 200, total: 5_000 };
  const answers: [string, (response: ServerResponse) => void][] = [
    ["cut short", (response) => void response.write(binary, () => response.destroy())],
    ["over a limit", (response) => void response.end(Buffer.concat([binary, binary]))],
    [
      "redirected away",
      (response) => void response.writeHead(302, { location: `${elsewhere.origin}/ferr` }).end(),
    ],
    ["never answered", () => {}],
  ];
  for (const [name, answer] of answers) {
    await using server = await serve((request, response) => {
      if (request.url?.endsWith(".sig") === true) {
        response.end(signature);
      } else {
        answer(response);
      }
    });
    const place = newPlace();
    const installer = new Installer(place, { keys: [pair.pem], source: server.source, limits });
    assert.equal((await installer.obtain(version, target)).kind, "failed", name);
    assert.throws(() => list(place.cache), /ENOENT/, name);
    assert.deepEqual(list(place.temporary), [], name);
  }
});

test("a download that does not check puts nothing anywhere", async () => {
  await using server = await release();
  const place = newPlace();
  for (const [keys, kind] of [
    [[keyPair().pem], "notARelease"],
    [[], "noKeys"],
  ] as const) {
    const installer = new Installer(place, { keys, source: server.source });
    assert.deepEqual(await installer.obtain(version, target), { kind });
  }
  const gone = new Installer(place, {
    keys: [pair.pem],
    source: { ...server.source, isAllowed: () => false },
  });
  assert.equal((await gone.obtain(version, target)).kind, "failed");
  assert.throws(() => list(place.cache), /ENOENT/);
  assert.deepEqual(list(place.temporary), []);
});
