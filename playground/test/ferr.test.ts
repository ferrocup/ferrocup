// The module gives what `ferr fmt` gives: the same bytes for a file that is formatted, and the same words
// for one that is not. `just check-playground` builds both, and names the program in `FERR`.

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { type TestContext, test } from "node:test";
import { Worker } from "node:worker_threads";

import { first_configuration } from "../module/ferrocup_wasm.js";
import { load } from "./module.ts";
import type { Done, Limit, Task } from "./thread.ts";

load();
const root = path.join(import.meta.dirname, "../..");
const ferr = process.env["FERR"] ?? "";

/** What the thread makes of a task, with a call stack of this many megabytes. */
async function onThread(task: Task, stackSizeMb: number): Promise<Done> {
  const worker = new Worker(new URL("thread.ts", import.meta.url), {
    resourceLimits: { stackSizeMb },
  });
  try {
    return await new Promise<Done>((resolve, reject) => {
      worker.once("message", resolve);
      worker.once("error", reject);
      // Node may end a thread with no error, such as one whose stack is too small for Node itself.
      worker.once("exit", (code) => reject(new Error(`the thread ended with ${code}`)));
      worker.postMessage(task);
    });
  } finally {
    await worker.terminate();
  }
}

/** More than a browser gives, and what Node starts a thread with. */
const LARGE_STACK = 4;
/** Enough for Node to start, and too little for code near the limit on nesting. */
const SMALL_STACK = 0.5;

/** Formats the texts with `ferr` and with the module, and fails where they differ. */
async function compare(
  t: TestContext,
  texts: readonly string[],
): Promise<{ readonly formatted: number; readonly reported: number }> {
  assert.notEqual(ferr, "", "run `just check-playground`, which names the built `ferr` in `FERR`");
  const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-playground-"));
  t.after(() => rmSync(folder, { recursive: true }));
  writeFileSync(path.join(folder, "ferrocup.toml"), first_configuration());
  const names = texts.map((_, index) => `F${index}.java`);
  names.forEach((name, index) => writeFileSync(path.join(folder, name), texts[index] ?? ""));

  const { status, stderr, error } = spawnSync(ferr, ["fmt"], {
    cwd: folder,
    encoding: "utf8",
    maxBuffer: 2 ** 28,
  });
  assert.ifError(error);
  assert.ok(status === 0 || status === 3, `ferr fmt exited with ${status}:\n${stderr}`);

  const { runs } = await onThread({ kind: "run", texts }, LARGE_STACK);
  assert.equal(runs.length, texts.length);
  let [formatted, reported] = [0, 0];
  runs.forEach(({ answer }, index) => {
    const name = names[index] ?? "";
    const isReported = stderr.startsWith(`${name}:`) || stderr.includes(`\n${name}:`);
    if (answer.kind === "formatted") {
      assert.ok(!isReported, `${name}: only ferr reported it:\n${texts[index]}`);
      assert.equal(answer.text, readFileSync(path.join(folder, name), "utf8"));
      formatted += 1;
    } else {
      assert.equal(answer.kind, "reported", JSON.stringify(answer));
      assert.ok(isReported, `${name}: only the module reported it:\n${texts[index]}`);
      const words = answer.kind === "reported" ? answer.text : "";
      assert.ok(stderr.includes(words.replaceAll("Playground.java", name)), words);
      reported += 1;
    }
  });
  return { formatted, reported };
}

test("every Java file of the repository gets the bytes and the words of ferr fmt", async (t) => {
  const listed = execFileSync("git", ["ls-files", "-z", "*.java"], { cwd: root, encoding: "utf8" });
  const texts: string[] = [];
  const notText: string[] = [];
  for (const file of listed.split("\0").filter((name) => name !== "")) {
    try {
      // A byte-order mark is a part of the text here, because it is one that Ferrocup refuses.
      const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
      texts.push(decoder.decode(readFileSync(path.join(root, file))));
    } catch {
      notText.push(file);
    }
  }
  // JavaScript has no string for what is not UTF-8.
  assert.deepEqual(notText, ["crates/ferrocup_java_parser/tests/javac/not-utf8.java"]);
  const { formatted, reported } = await compare(t, texts);
  assert.ok(formatted > 1_000 && reported > 500, `${formatted} formatted, ${reported} reported`);
});

// The stack in the module's memory must hold for all that `ferr` accepts. The browser's own is apart.
test("code nested to the limit, and one level past it, is as with ferr fmt", async (t) => {
  const { limits } = await onThread({ kind: "limits" }, LARGE_STACK);
  assert.equal(limits.length, 8);
  const { formatted, reported } = await compare(
    t,
    limits.flatMap(({ at, past }: Limit) => [at, past]),
  );
  assert.deepEqual({ formatted, reported }, { formatted: 8, reported: 8 });
});

test("a call stack that is too small is told from a failure of Ferrocup", async () => {
  const deep = `class A { int a = ${"(".repeat(900)}1${")".repeat(900)}; }`;
  const { runs } = await onThread({ kind: "run", texts: ["class A{}", deep] }, SMALL_STACK);
  assert.deepEqual(runs, [
    { answer: { kind: "formatted", text: "class A {}\n" }, isBroken: false },
    { answer: { kind: "tooDeep" }, isBroken: true },
  ]);
});
