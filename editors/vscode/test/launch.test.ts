import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import * as path from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { NoFolder, launch } from "../src/launch.ts";
import { newPlace } from "./folders.ts";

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

// Windows would end the program with the process that started it. Nothing here shows the difference
// elsewhere, where a program goes on in any case.
test("a program that outlives the editor goes on when the process that started it is ended", async () => {
  const { cache } = newPlace();
  mkdirSync(cache, { recursive: true });
  const done = path.join(cache, "done");
  const child = `setTimeout(() => require("node:fs").writeFileSync(${JSON.stringify(done)}, ""), 1000)`;
  const parent = `
    const { launch } = await import(process.argv[1]);
    await launch(process.execPath, ["--eval", ${JSON.stringify(child)}], { outlives: true });
    console.log("started");
    setTimeout(() => {}, 60_000);
  `;
  const running = spawn(
    process.execPath,
    ["--input-type=module", "--eval", parent, import.meta.resolve("../src/launch.ts")],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  const ended = new Promise((resolve) => running.once("exit", resolve));
  await new Promise((resolve) => running.stdout.once("data", resolve));
  running.kill("SIGKILL");
  await ended;
  assert.ok(!existsSync(done), "the program was still running");
  for (const end = Date.now() + 20_000; !existsSync(done); await sleep(50)) {
    assert.ok(Date.now() < end, "the program was ended with the process that started it");
  }
});

test("a current folder that can't be used is told apart from a program that is not there", async () => {
  const { cache } = newPlace();
  mkdirSync(cache, { recursive: true });
  const file = path.join(cache, "file");
  writeFileSync(file, "");
  const args = ["--version"];
  for (const [folder, reason] of [
    [path.join(cache, "gone"), /^ENOENT/],
    [file, /^it is not a folder$/],
  ] as const) {
    await assert.rejects(launch(process.execPath, args, { folder }), (error) => {
      assert.ok(error instanceof NoFolder);
      assert.equal(error.folder, folder);
      assert.match(error.reason, reason);
      return true;
    });
  }
  await assert.rejects(launch(path.join(cache, "gone"), args, { folder: cache }), {
    code: "ENOENT",
  });
});
