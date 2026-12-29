import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

import type { Met } from "../src/downloads.ts";
import { Ferr, type FerrOptions, howItEnded, said } from "../src/ferr.ts";
import type { Program } from "../src/finder.ts";
import { copyFolder, fileNames } from "../src/install.ts";
import { launch } from "../src/launch.ts";
import type { Target } from "../src/signature.ts";
import { Starter } from "../src/starter.ts";
import { type Machine, SessionTarget } from "../src/target.ts";
import { newPlace } from "./folders.ts";
import { type Started, says, scripts } from "./programs.ts";
import { keyPair, signed } from "./release.ts";

const pair = keyPair();
const GLIBC = "x86_64-unknown-linux-gnu";
const MUSL = "x86_64-unknown-linux-musl";
const report = () => ({
  header: { glibcVersionRuntime: "2.39" },
  sharedObjects: ["/lib64/ld-linux-x86-64.so.2"],
});

/** A machine with a cache, where each start runs the script that `script` gives. */
function session(
  script: (started: Started, count: number) => string,
  more: Partial<FerrOptions> = {},
  start?: typeof launch,
  machine: Machine = { platform: "linux", arch: "x64", report },
) {
  const { cache } = newPlace();
  const { started, launch: runs } = scripts(script);
  const launched = start ?? runs;
  const story: string[] = [];
  const target = new SessionTarget(machine);
  const copies = { target, keys: [pair.pem], cache, platform: process.platform, launch: launched };
  const put = (version: string, build: Target, text = "a program"): void => {
    const folder = copyFolder(cache, version, build);
    const names = fileNames(build);
    mkdirSync(folder, { recursive: true });
    writeFileSync(path.join(folder, names.binary), text);
    const signature = signed(pair, version, build, Buffer.from("a program"));
    writeFileSync(path.join(folder, names.signature), signature);
  };
  const ferr = new Ferr({
    platform: "linux",
    program: async () => ({}),
    find: async (folder) => ({
      kind: "version",
      version: "1.0.0",
      file: path.join(folder, "ferrocup.toml"),
    }),
    starter: (version) => new Starter(version, copies),
    get: async (version, build) => {
      story.push(`get ${version} ${build}`);
      return false;
    },
    tell: ({ cause }) => void story.push(`told ${cause}`),
    noVersion: ({ kind }) => void story.push(`no version ${kind}`),
    forget: (cause) => void story.push(`forgot ${cause}`),
    info: () => {},
    launch: launched,
    ...more,
  });
  return { ferr, put, started, story, target };
}

const line = () => ["config"];
const builds = (started: readonly Started[]): string[] =>
  started.map(({ path: file, args }) => `${path.basename(path.dirname(file))} ${args.join(" ")}`);

test("the copy of the version that the project names runs, and what it wrote is given", async () => {
  const { ferr, put, started, story } = session(() => says(3, "out é\n", "err\n"));
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", (workers) => ["fmt", `${workers}`]);
  assert.deepEqual(ran, {
    kind: "ended",
    code: 3,
    signal: null,
    stdout: "out é\n",
    stderr: "err\n",
  });
  assert.deepEqual(builds(started), [`${GLIBC} fmt undefined`]);
  assert.equal(started[0]?.folder, "/p");
  // A person who asks again is told again.
  assert.deepEqual(story, ["forgot version 1.0.0 "]);
  assert.ok(!ferr.isNeeded("1.0.0"));
});

test("a copy that is not the release is not run, and a new one is got through the download", async () => {
  const { ferr, put, started, story } = session(() => says(0), {
    get: async (version, build) => {
      assert.deepEqual([version, build], ["1.0.0", GLIBC]);
      assert.ok(ferr.isNeeded("1.0.0"));
      put("1.0.0", GLIBC);
      return true;
    },
  });
  put("1.0.0", GLIBC, "another program");
  assert.equal((await ferr.run("/p", line)).kind, "ended");
  assert.deepEqual(story, ["forgot version 1.0.0 ", "told version 1.0.0 movedAside"]);
  assert.equal(started.length, 1);
});

test("without a copy nothing runs when the download gives none", async () => {
  const { ferr, started, story } = session(() => says(0));
  assert.deepEqual(await ferr.run("/p", line), { kind: "failed" });
  assert.deepEqual(story, ["forgot version 1.0.0 ", `get 1.0.0 ${GLIBC}`]);
  assert.deepEqual(started, []);
  assert.ok(!ferr.isNeeded("1.0.0"));
});

test("a copy that is gone after each download is not got for ever", async () => {
  let count = 0;
  const { ferr, story } = session(() => says(0), {
    get: async () => {
      count += 1;
      return true;
    },
  });
  assert.deepEqual(await ferr.run("/p", line), { kind: "failed" });
  assert.equal(count, 4);
  assert.equal(story.at(-1), "told version 1.0.0 cannotRun");
});

test("a run that is cancelled does not wait for the answer to the offer, and needs nothing", async () => {
  const cancel = new AbortController();
  const { ferr, put, started } = session(() => says(0), {
    get: () => {
      setTimeout(() => cancel.abort(), 10);
      return new Promise<Met>(() => {});
    },
  });
  assert.deepEqual(await ferr.run("/p", line, cancel.signal), { kind: "cancelled" });
  assert.ok(!ferr.isNeeded("1.0.0"));
  // One that is cancelled before starts nothing, whatever is installed.
  put("1.0.0", GLIBC);
  assert.deepEqual(await ferr.run("/p", line, cancel.signal), { kind: "cancelled" });
  assert.deepEqual(started, []);
});

test(
  "a run is asked to stop as Ctrl-C asks, and what it says then is given",
  {
    skip: process.platform === "win32",
  },
  async () => {
    const cancel = new AbortController();
    const waits = `
    process.on("SIGINT", () => { console.error("stopped"); process.exit(5); });
    process.stdout.write("ready");
    setTimeout(() => {}, 20_000);`;
    const { ferr, put } = session(() => waits, {
      info: (text) => {
        if (text.startsWith("Started")) {
          setTimeout(() => cancel.abort(), 500);
        }
      },
    });
    put("1.0.0", GLIBC);
    assert.deepEqual(await ferr.run("/p", line, cancel.signal), {
      kind: "ended",
      code: 5,
      signal: null,
      stdout: "ready",
      stderr: "stopped\n",
    });
  },
);

test("a run with no signal goes on when the window closes, and none starts after that", async () => {
  const { ferr, put, started } = session(() => "setTimeout(() => console.log('done'), 500)", {
    info: (text) => {
      if (text.startsWith("Started")) {
        ferr.dispose();
      }
    },
  });
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line);
  assert.ok(ran.kind === "ended" && ran.code === 0 && ran.stdout === "done\n", JSON.stringify(ran));
  assert.deepEqual(await ferr.run("/p", line), { kind: "cancelled" });
  assert.equal(started.length, 1);
});

test("what a program reads from its input has an end", async () => {
  const reads = "process.stdin.on('end', () => console.log('end')).resume()";
  const { ferr, put } = session(() => reads);
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line);
  assert.ok(ran.kind === "ended" && ran.stdout === "end\n");
});

test("a build that the system can't load gives way to the other one", async () => {
  for (const code of [1, 127]) {
    const { ferr, put, started, target } = session(({ path: file }) =>
      file.includes(GLIBC) ? says(code, "", "version `GLIBC_2.99' not found\n") : says(0, "ran"),
    );
    put("1.0.0", GLIBC);
    put("1.0.0", MUSL);
    const ran = await ferr.run("/p", line);
    assert.ok(ran.kind === "ended" && ran.stdout === "ran");
    assert.deepEqual(builds(started), [`${GLIBC} config`, `${GLIBC} --version`, `${MUSL} config`]);
    assert.equal(target.current, MUSL);
  }
});

test("a build that says 1 of its arguments stays the one that is used", async () => {
  const { ferr, put, started, target } = session(({ args }) =>
    args[0] === "--version" ? says(0, "ferr 1.0.0\n") : says(1, "", "error: unknown command\n"),
  );
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line);
  assert.ok(ran.kind === "ended" && ran.code === 1);
  assert.deepEqual(builds(started), [`${GLIBC} config`, `${GLIBC} --version`]);
  assert.equal(target.current, GLIBC);
  // It ran, so no later failure is the system's, and it is not tried again.
  assert.ok(!target.didNotStart(GLIBC));
  await ferr.run("/p", line);
  assert.deepEqual(builds(started).slice(2), [`${GLIBC} config`]);
});

test("a build is tried only where the system may not load it", async () => {
  for (const code of [1, 127]) {
    for (const [platform, build] of [
      ["linux", MUSL],
      ["darwin", "x86_64-apple-darwin"],
      ["win32", "x86_64-pc-windows-msvc"],
    ] as const) {
      const machine = { platform, arch: "x64", report: () => undefined };
      const { ferr, put, started } = session(() => says(code), {}, undefined, machine);
      put("1.0.0", build);
      const ran = await ferr.run("/p", line);
      assert.ok(ran.kind === "ended" && ran.code === code);
      assert.deepEqual(builds(started), [`${build} config`]);
    }
    // A server or a command ran a glibc build before.
    const { ferr, put, started, target } = session(() => says(code));
    target.opened(GLIBC);
    put("1.0.0", GLIBC);
    await ferr.run("/p", line);
    assert.deepEqual(builds(started), [`${GLIBC} config`]);
  }
});

test("a build that ran once is not given up", async () => {
  const { ferr, put, target } = session(() => says(2));
  put("1.0.0", GLIBC);
  await ferr.run("/p", line);
  assert.ok(!target.didNotStart(GLIBC));
});

test("with a path that program runs, with the number of workers, and no version is looked for", async () => {
  const { ferr, started, story } = session(() => says(0), {
    program: async () => ({ path: "/my/ferr", workers: 3 }),
    find: () => assert.fail("no version is needed"),
  });
  assert.equal((await ferr.run("/p", (workers) => ["fmt", `${workers}`])).kind, "ended");
  assert.deepEqual(started, [
    { path: "/my/ferr", args: ["fmt", "3"], folder: "/p", outlives: true },
  ]);
  assert.deepEqual(story, []);
});

test("a program at the path that can't be run is told of each time", async () => {
  const { ferr, story } = session(() => "", {
    program: async () => ({ path: "/my/ferr" }),
    launch: () => Promise.reject(new Error("EACCES")),
  });
  assert.deepEqual(await ferr.run("/p", line), { kind: "failed" });
  assert.deepEqual(await ferr.run("/p", line), { kind: "failed" });
  assert.deepEqual(story, ["told cannotRun /my/ferr", "told cannotRun /my/ferr"]);
});

test("nothing runs with settings that can't be used, or for a project with no version", async () => {
  const wrong = session(() => says(0), { program: async () => undefined });
  assert.deepEqual(await wrong.ferr.run("/p", line), { kind: "failed" });
  const none = session(() => says(0), { find: async (folder) => ({ kind: "noFile", folder }) });
  assert.deepEqual(await none.ferr.run("/p", line), { kind: "failed" });
  assert.deepEqual(none.story, ["no version noFile"]);
  assert.deepEqual([...wrong.started, ...none.started], []);
});

test("what a run says is all that it wrote to standard error, up to a limit", () => {
  const ended = { kind: "ended", code: 2, signal: null, stdout: "", stderr: "" } as const;
  // The warning is not what went wrong, and only a person can tell.
  assert.equal(
    said({ ...ended, stderr: "\r\na: warning: b\r\n  = help: c\r\n\r\nd: error: e\n" }),
    "a: warning: b = help: c d: error: e",
  );
  assert.equal(said({ ...ended, stderr: " \n" }), undefined);
  assert.equal(said({ ...ended, stderr: "é".repeat(500) }), "é".repeat(500));
  // A character of two halves stays whole.
  assert.equal(said({ ...ended, stderr: "😀".repeat(100_000) }), `${"😀".repeat(500)} …`);
  assert.equal(howItEnded(ended), "it ended with exit code 2");
  assert.equal(howItEnded({ ...ended, code: null, signal: "SIGKILL" }), "it was ended by SIGKILL");
});

test("a character that comes in two parts is one", async () => {
  const [first, ...rest] = Buffer.from("é");
  const script = `process.stdout.write(Buffer.from([${first}]));
    setTimeout(() => process.stdout.write(Buffer.from([${rest}])), 300);`;
  const { ferr, put } = session(() => script);
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line);
  assert.equal(ran.kind === "ended" && ran.stdout, "é");
});

test("only a run that is never interrupted outlives the editor", async () => {
  const { ferr, put, started } = session(() => says(0));
  put("1.0.0", GLIBC);
  await ferr.run("/p", line);
  await ferr.run("/p", line, new AbortController().signal);
  await ferr.runAt("/my/ferr", "/p", ["a"]);
  await ferr.runAt("/my/ferr", "/p", ["b"], new AbortController().signal);
  assert.deepEqual(
    started.map(({ outlives }) => outlives),
    [true, false, true, false],
  );
});

test("a folder that is gone is told of, and says nothing of the program or the build", async () => {
  const start: typeof launch = (_path, args, options) => launch(process.execPath, args, options);
  const gone = path.join(newPlace().cache, "gone");
  const copy = session(() => "", { platform: "linux" }, start);
  copy.put("1.0.0", GLIBC);
  assert.deepEqual(await copy.ferr.run(gone, line), { kind: "failed" });
  assert.deepEqual(copy.story, ["forgot version 1.0.0 ", `told folder ${gone}`]);
  assert.equal(copy.target.current, GLIBC);
  const own = session(() => "", { program: async () => ({ path: "/my/ferr" }) }, start);
  assert.deepEqual(await own.ferr.run(gone, line), { kind: "failed" });
  assert.deepEqual(own.story, [`told folder ${gone}`]);
});

test("a build is tried in a folder of its own, because the project's may be gone by then", async () => {
  const { ferr, put, started } = session(({ args }) => says(args[0] === "--version" ? 0 : 1));
  put("1.0.0", GLIBC);
  await ferr.run("/p", line);
  const [, probe] = started;
  assert.equal(probe?.folder, path.dirname(probe?.path ?? ""));
});

test("a run whose build another one gave up meanwhile goes on with the build that is used now", async () => {
  // Before the build is tried, and while it is.
  for (const [last, tries] of [
    ["config", []],
    ["--version", [`${GLIBC} --version`]],
  ] as const) {
    for (const trial of [0, 1]) {
      const { ferr, put, started, target } = session(({ path: file, args }) => {
        if (!file.includes(GLIBC)) {
          return says(0, "ran");
        }
        if (args[0] === last) {
          target.didNotStart(GLIBC);
        }
        return says(args[0] === "--version" ? trial : 1);
      });
      put("1.0.0", GLIBC);
      put("1.0.0", MUSL);
      const ran = await ferr.run("/p", line);
      if (last === "--version" && trial === 0) {
        // It does run, so what it said first counts, and it is used again.
        assert.ok(ran.kind === "ended" && ran.code === 1);
        assert.equal(target.current, GLIBC);
        continue;
      }
      assert.ok(ran.kind === "ended" && ran.stdout === "ran");
      assert.deepEqual(builds(started), [`${GLIBC} config`, ...tries, `${MUSL} config`]);
    }
  }
});

test("a trial that says nothing of the build leaves the first answer", async () => {
  for (const kind of ["stopped", "proven"] as const) {
    const { ferr, put, started, target } = session(({ args }) => {
      if (args[0] !== "--version") {
        return says(1, "", "error: no\n");
      }
      if (kind === "stopped") {
        // As from a shell. Windows gives 1 for a program that ends itself by a signal.
        return says(137);
      }
      // One of another version ran meanwhile.
      target.opened(GLIBC);
      return says(1);
    });
    put("1.0.0", GLIBC);
    const ran = await ferr.run("/p", line);
    assert.ok(ran.kind === "ended" && ran.stderr === "error: no\n");
    assert.equal(started.length, 2);
    assert.equal(target.current, GLIBC);
  }
});

test("a copy that is found to be bad when it is to be tried is told of, and got again", async () => {
  const { ferr, put, started, story } = session(({ args }) => {
    if (args[0] === "config") {
      put("1.0.0", GLIBC, "another program");
    }
    return says(1);
  });
  put("1.0.0", GLIBC);
  assert.equal((await ferr.run("/p", line)).kind, "failed");
  assert.deepEqual(builds(started), [`${GLIBC} config`]);
  assert.deepEqual(story, [
    "forgot version 1.0.0 ",
    "told version 1.0.0 movedAside",
    `get 1.0.0 ${GLIBC}`,
  ]);
});

test("a run that is cancelled while the copy for a trial is checked keeps its answer", async () => {
  const cancel = new AbortController();
  const { ferr, put, started, story } = session(() => says(1), {
    info: (text) => {
      if (text.includes("ended with exit code 1")) {
        // After the run is looked at, and before the files of the copy are read.
        setImmediate(() => cancel.abort());
      }
    },
  });
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line, cancel.signal);
  assert.ok(ran.kind === "ended" && ran.code === 1);
  assert.equal(started.length, 1);
  assert.deepEqual(story, ["forgot version 1.0.0 "]);
});

test("a run that was stopped does not show that the build runs", async () => {
  const cancel = new AbortController();
  const { ferr, put, target } = session(() => "setInterval(() => {}, 1000);", {
    info: (text) => {
      if (text.startsWith("Started")) {
        cancel.abort();
      }
    },
  });
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line, cancel.signal);
  assert.ok(ran.kind === "ended" && ran.code === null);
  assert.ok(target.isInDoubt(GLIBC));
});

test("a trial is stopped with its run, and none starts once the window closed", async () => {
  for (const end of ["cancel", "close"] as const) {
    const cancel = new AbortController();
    const { ferr, put, started, target } = session(
      ({ args }) => (args[0] === "--version" ? "setInterval(() => {}, 1000);" : says(1)),
      {
        info: (text) => {
          if (end === "cancel" && text.includes("--version")) {
            cancel.abort();
          } else if (end === "close" && text.includes("ended with exit code 1")) {
            ferr.dispose();
          }
        },
      },
    );
    put("1.0.0", GLIBC);
    const ran = await ferr.run("/p", line, cancel.signal);
    assert.ok(ran.kind === "ended" && ran.code === 1);
    assert.equal(started.length, end === "cancel" ? 2 : 1);
    assert.equal(target.current, GLIBC);
  }
});

test("a build that a server showed not to load gives way, whatever came of its download", async () => {
  const { ferr, put, started, target } = session(() => says(0, "ran"), {
    get: async () => {
      target.didNotStart(GLIBC);
      put("1.0.0", MUSL);
      return false;
    },
  });
  const ran = await ferr.run("/p", line);
  assert.ok(ran.kind === "ended" && ran.stdout === "ran");
  assert.deepEqual(builds(started), [`${MUSL} config`]);
});

test("after a run that was cancelled no build is tried", async () => {
  const cancel = new AbortController();
  const { ferr, put, started, target } = session(() => "setTimeout(() => process.exit(1), 300)", {
    // The signal does not reach it, as when it has ended by itself just then.
    info: (text) => {
      if (text.includes("ended with exit code 1")) {
        cancel.abort();
      }
    },
  });
  put("1.0.0", GLIBC);
  const ran = await ferr.run("/p", line, cancel.signal);
  assert.ok(ran.kind === "ended" && ran.code === 1);
  assert.equal(started.length, 1);
  assert.equal(target.current, GLIBC);
});

test("a path that is set while the offer waits is what runs then", async () => {
  let program: Program = { workers: 2 };
  const { ferr, started } = session(() => says(0), {
    program: async () => program,
    get: async () => {
      program = { path: "/my/ferr", workers: 3 };
      return false;
    },
  });
  assert.equal((await ferr.run("/p", (workers) => ["fmt", `${workers}`])).kind, "ended");
  assert.deepEqual(
    started.map(({ path: file, args }) => [file, ...args]),
    [["/my/ferr", "fmt", "3"]],
  );
  assert.ok(!ferr.isNeeded("1.0.0"));
});

test("a run ends also when the log is gone with the window", async () => {
  const { ferr, put } = session(() => "setTimeout(() => {}, 300)", {
    info: (text) => {
      if (!text.startsWith("Started")) {
        throw new Error("the log is disposed");
      }
      ferr.dispose();
    },
  });
  put("1.0.0", GLIBC);
  assert.equal((await ferr.run("/p", line)).kind, "ended");
});

test("the version is asked of the program at the path alone", async () => {
  const set = session(() => says(0, "ferr 1.2.3\n"), {
    program: async () => ({ path: "/my/ferr" }),
  });
  const printed = await set.ferr.printed("/p");
  assert.ok(typeof printed === "object" && printed.path === "/my/ferr");
  assert.equal(printed.ran.stdout, "ferr 1.2.3\n");
  assert.deepEqual(set.started, [
    { path: "/my/ferr", args: ["--version"], folder: "/p", outlives: true },
  ]);
  const none = session(() => says(0));
  assert.equal(await none.ferr.printed("/p"), "notSet");
  const wrong = session(() => says(0), { program: async () => undefined });
  assert.equal(await wrong.ferr.printed("/p"), undefined);
  assert.deepEqual([...none.started, ...wrong.started], []);
});
