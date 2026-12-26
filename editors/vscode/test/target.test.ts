import assert from "node:assert/strict";
import { test } from "node:test";

import { TARGETS, type Target } from "../src/signature.ts";
import {
  LOADERS,
  type Machine,
  type Reporter,
  SessionTarget,
  readReport,
  targetFor,
} from "../src/target.ts";

// The paths that programs for glibc name on each CPU, as `node` does in Debian's containers.
const X64 = "/lib64/ld-linux-x86-64.so.2";
const ARM64 = "/lib/ld-linux-aarch64.so.1";

/** The parts of a report that are read, in the form that Node 26 gives them in a container. */
function report(version: unknown, loader: string): object {
  return {
    header: { glibcVersionRuntime: version, glibcVersionCompiler: "2.28" },
    sharedObjects: ["linux-vdso.so.1", "/lib/x86_64-linux-gnu/libc.so.6", loader],
  };
}

function machine(platform: string, arch: string, given?: unknown): Machine {
  return { platform, arch, report: () => given };
}

const linux = (given: unknown, arch = "x64"): Target | undefined =>
  targetFor(machine("linux", arch, given));

test("each machine has its build, or none", () => {
  const builds: [string, string, unknown, Target | undefined][] = [
    ["darwin", "arm64", undefined, "aarch64-apple-darwin"],
    ["win32", "arm64", undefined, "aarch64-pc-windows-msvc"],
    ["linux", "arm64", report("2.41", ARM64), "aarch64-unknown-linux-gnu"],
    ["linux", "arm64", undefined, "aarch64-unknown-linux-musl"],
    ["darwin", "x64", undefined, "x86_64-apple-darwin"],
    ["win32", "x64", undefined, "x86_64-pc-windows-msvc"],
    ["linux", "x64", report("2.41", X64), "x86_64-unknown-linux-gnu"],
    ["linux", "x64", undefined, "x86_64-unknown-linux-musl"],
    ["win32", "ia32", undefined, undefined],
    ["linux", "arm", report("2.41", ARM64), undefined],
    ["linux", "riscv64", undefined, undefined],
    ["freebsd", "x64", undefined, undefined],
    ["android", "arm64", undefined, undefined],
    ["", "", undefined, undefined],
  ];
  for (const [platform, arch, given, target] of builds) {
    assert.equal(targetFor(machine(platform, arch, given)), target, `${platform} ${arch}`);
  }
  assert.deepEqual(
    builds.flatMap(([, , , target]) => target ?? []),
    [...TARGETS],
  );
});

test("each glibc build has its loader", () => {
  assert.deepEqual(LOADERS, {
    "aarch64-unknown-linux-gnu": ARM64,
    "x86_64-unknown-linux-gnu": X64,
  });
});

test("the glibc build is for glibc 2.28 and later, compared as numbers", () => {
  for (const version of ["2.28", "2.39", "2.100", "3.0", "2.41.9000"]) {
    assert.equal(linux(report(version, X64)), "x86_64-unknown-linux-gnu", version);
    assert.equal(linux(report(version, ARM64), "arm64"), "aarch64-unknown-linux-gnu", version);
  }
  for (const version of ["2.27", "2.9", "2.3", "2.17", "1.99", "0.28"]) {
    assert.equal(linux(report(version, X64)), "x86_64-unknown-linux-musl", version);
  }
});

test("an editor that the system's loader did not start gets the musl build", () => {
  for (const loader of [
    // A system that keeps each version of glibc in a folder of its own.
    "/nix/store/0123456789abcdfghijklmnpqrsvwxyz-glibc-2.40/lib/ld-linux-x86-64.so.2",
    // A server of the editor that was given a newer glibc than the system's.
    "/home/a/sysroot/lib64/ld-linux-x86-64.so.2",
    `/chroot${X64}`,
    ARM64,
  ]) {
    assert.equal(linux(report("2.41", loader)), "x86_64-unknown-linux-musl", loader);
  }
});

test("a report that does not say enough gives the musl build", () => {
  for (const given of [
    // What Node 26 gives on Alpine.
    { header: {}, sharedObjects: ["/usr/local/bin/node", "/lib/ld-musl-x86_64.so.1"] },
    undefined,
    null,
    "a report",
    {},
    { header: null, sharedObjects: null },
    { header: { glibcVersionRuntime: "2.41" } },
    { header: { glibcVersionRuntime: "2.41" }, sharedObjects: X64 },
    ...["", "2", "2.", "glibc 2.41", " 2.41", 2.41, null].map((version) => report(version, X64)),
  ]) {
    assert.equal(linux(given), "x86_64-unknown-linux-musl", JSON.stringify(given));
  }
});

test("the report is asked for on Linux only", () => {
  const never = (): never => assert.fail("a report was asked for");
  assert.equal(
    targetFor({ platform: "darwin", arch: "x64", report: never }),
    "x86_64-apple-darwin",
  );
  assert.equal(targetFor({ platform: "linux", arch: "ia32", report: never }), undefined);
});

test("the report is read without the network, and the setting is put back", () => {
  let during: boolean | undefined;
  const given = report("2.41", X64);
  const reporter: Reporter = {
    excludeNetwork: false,
    getReport() {
      during = this.excludeNetwork;
      return given;
    },
  };
  assert.equal(readReport(reporter), given);
  assert.equal(during, true);
  assert.equal(reporter.excludeNetwork, false);
});

test("a report that fails or is not there is none", () => {
  const reporter: Reporter = {
    excludeNetwork: false,
    getReport() {
      throw new Error("no report");
    },
  };
  assert.equal(readReport(reporter), undefined);
  assert.equal(reporter.excludeNetwork, false);
  assert.equal(readReport(undefined), undefined);
});

test("this machine's own report can be read", () => {
  const { platform, arch } = process;
  const found = targetFor({ platform, arch, report: () => readReport(process.report) });
  assert.ok(found !== undefined && TARGETS.includes(found), found);
});

test("a glibc build that does not start leaves the musl build for the session", () => {
  for (const [arch, loader, glibc, musl] of [
    ["x64", X64, "x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl"],
    ["arm64", ARM64, "aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl"],
  ] as const) {
    const session = new SessionTarget(machine("linux", arch, report("2.41", loader)));
    assert.equal(session.current, glibc);
    assert.equal(session.didNotStart(glibc), true);
    assert.equal(session.current, musl);
    // A second start of the glibc build that fails late changes nothing more.
    assert.equal(session.didNotStart(glibc), true);
    assert.equal(session.didNotStart(musl), false);
    assert.equal(session.current, musl);
  }
});

test("no other build has one to turn to", () => {
  const session = new SessionTarget(machine("darwin", "arm64"));
  assert.equal(session.didNotStart("aarch64-apple-darwin"), false);
  assert.equal(session.current, "aarch64-apple-darwin");
});
