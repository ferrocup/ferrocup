import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { test } from "node:test";

// Opens files until the system gives no more handles, and starts a program then. It closes them before
// it prints, because printing may need one.
const script = `
  import { closeSync, openSync } from "node:fs";
  const { launch } = await import(process.argv[1]);
  const files = [];
  let full;
  while (full === undefined) {
    try {
      files.push(openSync("/dev/null", "r"));
    } catch (error) {
      full = error.code;
    }
  }
  const said = await launch(process.execPath).then(() => "started", (error) => error.message);
  files.forEach((file) => closeSync(file));
  console.log(full + ", " + said);
`;

// The files are opened in a process of its own, whose limit is low, so nothing else runs out of them.
// Windows has no shell that sets such a limit.
test(
  "a program that can't be started for lack of file handles gives the system's reason",
  { skip: process.platform === "win32" },
  () => {
    const node = [process.execPath, "--input-type=module", "--eval", script];
    const { status, stdout, stderr } = spawnSync(
      "/bin/sh",
      ["-c", 'ulimit -n 256 && exec "$@"', "sh", ...node, import.meta.resolve("../src/launch.ts")],
      { encoding: "utf8", timeout: 30_000 },
    );
    assert.equal(stdout, `EMFILE, spawn ${process.execPath} EMFILE\n`, stderr);
    // An error that nothing listens for would end the process.
    assert.equal(status, 0, stderr);
  },
);
