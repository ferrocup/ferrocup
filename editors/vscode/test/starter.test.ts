import assert from "node:assert/strict";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import { versionFailure } from "../src/failures.ts";
import { copyFolder, fileNames } from "../src/install.ts";
import type { Process } from "../src/launch.ts";
import type { Target } from "../src/signature.ts";
import { NoCopy, Starter } from "../src/starter.ts";
import { SessionTarget } from "../src/target.ts";
import { list, newPlace, systemError } from "./folders.ts";
import { keyPair, signed } from "./release.ts";

const pair = keyPair();
const GLIBC = "x86_64-unknown-linux-gnu";
const MUSL = "x86_64-unknown-linux-musl";
const report = () => ({
  header: { glibcVersionRuntime: "2.39" },
  sharedObjects: ["/lib64/ld-linux-x86-64.so.2"],
});

/** A cache, and what was started from it. */
function session(more: { arch?: string; keys?: string[]; cache?: undefined } = {}) {
  const { cache } = newPlace();
  const started: string[] = [];
  const copies = {
    target: new SessionTarget({ platform: "linux", arch: more.arch ?? "x64", report }),
    keys: more.keys ?? [pair.pem],
    cache: "cache" in more ? more.cache : cache,
    platform: process.platform,
    launch: async (binary: string) => {
      started.push(path.relative(cache, binary).replaceAll("\\", "/"));
      return {} as Process;
    },
  };
  const put = (version: string, target: Target, text = "a program"): void => {
    const folder = copyFolder(cache, version, target);
    const names = fileNames(target);
    mkdirSync(folder, { recursive: true });
    writeFileSync(path.join(folder, names.binary), text);
    const signature = signed(pair, version, target, Buffer.from("a program"));
    writeFileSync(path.join(folder, names.signature), signature);
  };
  return { cache, copies, started, put };
}

const wanted = (): boolean => true;

const refusal = (kind: string) => (error: unknown) =>
  error instanceof NoCopy && error.problem.kind === kind;

test("the copy of the version is started, once it was checked", async () => {
  const { copies, started, put, cache } = session();
  put("1.0.0", GLIBC);
  put("2.0.0", GLIBC);
  const starter = new Starter("2.0.0", copies);
  await starter.launch(wanted);
  assert.deepEqual(started, [`ferr/2.0.0/${GLIBC}/ferr`]);
  assert.equal(starter.binary, path.join(copyFolder(cache, "2.0.0", GLIBC), "ferr"));
});

test("a copy is checked before each start, and a bad one is never started", async () => {
  const { copies, started, put, cache } = session();
  put("1.0.0", GLIBC);
  const starter = new Starter("1.0.0", copies);
  await starter.launch(wanted);
  put("1.0.0", GLIBC, "another program");
  await assert.rejects(starter.launch(wanted), refusal("movedAside"));
  await assert.rejects(starter.launch(wanted), refusal("notInstalled"));
  assert.equal(started.length, 1);
  assert.ok(list(cache).some((name) => /^ferr\/\.bad-[0-9a-f]+\/ferr$/.test(name)));
});

test("nothing is started without a key, a build for the machine or a cache directory", async () => {
  for (const [more, kind] of [
    [{ keys: [] }, "noKeys"],
    [{ arch: "riscv64" }, "noBuild"],
    [{ cache: undefined }, "noCache"],
  ] as const) {
    const { copies, started, put } = session(more as Parameters<typeof session>[0]);
    put("1.0.0", GLIBC);
    const starter = new Starter("1.0.0", copies);
    await assert.rejects(starter.launch(wanted), refusal(kind));
    assert.deepEqual(started, []);
    assert.ok(!starter.didNotStart());
  }
});

test("a glibc build that never opened a session gives way to the musl build", async () => {
  const { copies, started, put } = session();
  put("1.0.0", GLIBC);
  put("1.0.0", MUSL);
  const starter = new Starter("1.0.0", copies);
  await starter.launch(wanted);
  assert.ok(starter.didNotStart());
  await starter.launch(wanted);
  assert.deepEqual(started, [`ferr/1.0.0/${GLIBC}/ferr`, `ferr/1.0.0/${MUSL}/ferr`]);
  // There is no third one.
  assert.ok(!starter.didNotStart());
});

test("once a glibc build opened a session, that of no version gives way", async () => {
  const { copies, put } = session();
  put("1.0.0", GLIBC);
  put("2.0.0", GLIBC);
  const one = new Starter("1.0.0", copies);
  await one.launch(wanted);
  one.opened();
  await one.launch(wanted);
  assert.ok(!one.didNotStart());
  const two = new Starter("2.0.0", copies);
  await two.launch(wanted);
  assert.ok(!two.didNotStart());
});

test("a glibc build that opens after another one failed brings the glibc builds back", () => {
  const { copies } = session();
  assert.ok(copies.target.didNotStart(GLIBC));
  assert.equal(copies.target.current, MUSL);
  copies.target.opened(MUSL);
  assert.equal(copies.target.current, MUSL);
  copies.target.opened(GLIBC);
  assert.equal(copies.target.current, GLIBC);
  assert.ok(!copies.target.didNotStart(GLIBC));
});

test("a copy is not started when it is not wanted any more after the check", async () => {
  const { copies, put, started } = session();
  put("1.0.0", GLIBC);
  const starter = new Starter("1.0.0", copies);
  await assert.rejects(
    starter.launch(() => false),
    /stopped/,
  );
  assert.deepEqual(started, []);
});

test("a build that the system can't load is not told of, and another one is tried", async () => {
  const { copies, put } = session();
  put("1.0.0", GLIBC);
  const starter = new Starter("1.0.0", copies);
  const ended = (isSo: boolean) =>
    ({ kind: "noAnswer", endedItself: Promise.resolve(isSo) }) as const;
  await starter.launch(wanted);
  // It was ended because it took too long, so the system could load it.
  const late = await versionFailure("1.0.0", ended(false), starter);
  assert.equal(late.failure?.cause, "version 1.0.0 noAnswer");
  assert.equal(late.next, undefined);
  assert.deepEqual(await versionFailure("1.0.0", ended(true), starter), { next: "tryOther" });
  assert.equal(copies.target.current, MUSL);

  // The other one is not installed, so that one is to be got.
  assert.equal(starter.target, MUSL);
  const error = await starter.launch(wanted).catch((reason: unknown) => reason);
  const outcome = await versionFailure("1.0.0", { kind: "notLaunched", error }, starter);
  assert.deepEqual(outcome, { next: "get" });
});

test("a copy that is gone between its check and its start says nothing of the build", async () => {
  // The system gives the same error for a build whose loader it does not have.
  for (const [isGone, next, target] of [
    [true, "get", GLIBC],
    [false, "tryOther", MUSL],
  ] as const) {
    const { copies, put, cache } = session();
    put("1.0.0", GLIBC);
    const launch = async (): Promise<Process> => {
      if (isGone) {
        rmSync(copyFolder(cache, "1.0.0", GLIBC), { recursive: true });
      }
      throw systemError("ENOENT");
    };
    const starter = new Starter("1.0.0", { ...copies, launch });
    const error = await starter.launch(wanted).catch((reason: unknown) => reason);
    const outcome = await versionFailure("1.0.0", { kind: "notLaunched", error }, starter);
    assert.deepEqual(outcome, { next });
    // Also when it is asked with no regard to the error.
    assert.equal(starter.didNotStart(), !isGone);
    assert.equal(copies.target.current, target);
  }
});

test("a copy that is there again is started, and one that keeps going is tried twice", async () => {
  for (const [failures, isStarted] of [
    [1, true],
    [Infinity, false],
  ] as const) {
    const { copies, put, cache } = session();
    put("1.0.0", GLIBC);
    let starts = 0;
    const launch = async (): Promise<Process> => {
      starts += 1;
      if (starts > failures || starts > 5) {
        return {} as Process;
      }
      rmSync(copyFolder(cache, "1.0.0", GLIBC), { recursive: true });
      throw systemError("ENOENT");
    };
    // Another window puts a copy there right before each check, which starts by looking at the keys.
    const keys = new Proxy(copies.keys, {
      get(target, name, receiver) {
        if (name === "length") {
          put("1.0.0", GLIBC);
        }
        return Reflect.get(target, name, receiver);
      },
    });
    const starter = new Starter("1.0.0", { ...copies, keys, launch });
    const outcome = await starter.launch(wanted).then(
      () => undefined,
      (error: unknown) => error,
    );
    assert.equal(outcome instanceof NoCopy && outcome.problem.kind === "notInstalled", !isStarted);
    assert.equal(starts, 2);
    if (!isStarted) {
      // Neither time says anything of the build.
      assert.ok(!starter.didNotStart());
      assert.equal(copies.target.current, GLIBC);
    }
  }
});

test("a person is told of a copy that was moved aside, and another is to be got", async () => {
  const { copies, put } = session();
  put("1.0.0", GLIBC, "another program");
  const starter = new Starter("1.0.0", copies);
  const error = await starter.launch(wanted).catch((reason: unknown) => reason);
  const outcome = await versionFailure("1.0.0", { kind: "notLaunched", error }, starter);
  assert.equal(outcome.failure?.cause, "version 1.0.0 movedAside");
  assert.equal(outcome.next, "get");
});

test("no other copy is to be got in the place of one that can't be moved or read", async () => {
  const starter = new Starter("1.0.0", session().copies);
  const folder = "/cache/ferr/1.0.0";
  for (const kind of ["stuck", "unreadable"] as const) {
    const error = new NoCopy({ kind, folder, reason: "held" });
    const outcome = await versionFailure("1.0.0", { kind: "notLaunched", error }, starter);
    assert.equal(outcome.failure?.cause, `version 1.0.0 ${kind}`);
    assert.equal(outcome.next, undefined);
  }
});

test("what is the same for every version has one cause", async () => {
  const { copies } = session({ keys: [] });
  const causes: unknown[] = [];
  for (const version of ["1.0.0", "2.0.0"]) {
    const starter = new Starter(version, copies);
    const error = await starter.launch(wanted).catch((reason: unknown) => reason);
    const outcome = await versionFailure(version, { kind: "notLaunched", error }, starter);
    causes.push(outcome.failure?.cause);
    assert.equal(outcome.next, undefined, "nothing is downloaded that could not be checked");
  }
  assert.deepEqual(causes, ["noKeys", "noKeys"]);
});
