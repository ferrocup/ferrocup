import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { after, test } from "node:test";

import { type Process, launch } from "../src/launch.ts";
import { ENDING_LIMIT, Server, type Steps } from "../src/server.ts";

const answer = (protocolVersion: number) => ({
  capabilities: { experimental: { protocolVersion } },
  serverInfo: { name: "ferrocup", version: "1.2.3" },
});

/** Lets every promise that is ready go on. */
const settle = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

/** A process that ends when it is killed, unless it is told to ignore that. */
class FakeProcess extends EventEmitter {
  readonly pid = 1;
  exitCode: number | null = null;
  signalCode: string | null = null;
  ignores = false;
  readonly kills: string[] = [];

  kill(signal = "SIGTERM"): boolean {
    this.kills.push(signal);
    if (!this.ignores || signal === "SIGKILL") {
      this.signalCode = signal;
      this.emit("exit", null, signal);
    }
    return true;
  }

  end(code: number): void {
    this.exitCode = code;
    this.emit("exit", code, null);
  }
}

/** A server whose client does what the language client does, and whose program is a fake one. */
function session(start?: () => Promise<Process>) {
  const story: string[] = [];
  const child = new FakeProcess();
  const held: { steps?: Steps; starts: number } = { starts: 0 };
  const server = new Server({
    path: "/ferr",
    platform: "linux",
    launch: start ?? (async () => child as unknown as Process),
    connect: (steps) => {
      held.steps = steps;
      return {
        start: async () => {
          held.starts += 1;
          await steps.launch();
        },
        stop: async () => {
          story.push("shutdown");
          child.end(0);
        },
      };
    },
    tell: (cause, { text }) => void story.push(`told: ${cause}: ${text}`),
    lost: () => void story.push("lost"),
    info: () => {},
    error: () => {},
  });
  const steps = held.steps;
  assert.ok(steps);
  return { server, steps, child, story, held };
}

const noAnswer =
  'told: noAnswer /ferr: ferrocup.path is "/ferr", and that program did not answer as ferr lsp does.';

test("a server is used once it reported a version the extension works with", async () => {
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  assert.ok(!server.isUsed);
  steps.opened(answer(1));
  assert.ok(server.isUsed);
  await server.stop();
  assert.ok(!server.isUsed);
  assert.deepEqual(story, ["shutdown"]);
  assert.deepEqual(child.kills, []);
});

test("a server that reports another version is never used, and is shut down", async () => {
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  steps.opened(answer(9));
  assert.ok(!server.isUsed);
  await settle();
  // Nobody else has to stop it.
  assert.equal(story.length, 2);
  assert.match(story[0] ?? "", /^told: protocol \/ferr 9 1\.2\.3: .* speaks version 9 /);
  assert.equal(story[1], "shutdown");
  await server.stop();
  assert.equal(story.length, 2);
  assert.deepEqual(child.kills, []);
});

test("a program that answered in time is left alone when the limit has passed", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  t.mock.timers.tick(9_999);
  steps.opened(answer(1));
  t.mock.timers.tick(60_000);
  assert.ok(server.isUsed);
  assert.deepEqual(story, []);
  assert.deepEqual(child.kills, []);
});

test("a program that does not answer in ten seconds is ended, and killed two seconds later", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { server, steps, child, story } = session();
  child.ignores = true;
  server.start();
  await settle();
  t.mock.timers.tick(9_999);
  assert.deepEqual(story, []);
  t.mock.timers.tick(1);
  assert.deepEqual(story, [noAnswer]);
  assert.deepEqual(child.kills, ["SIGTERM"]);
  t.mock.timers.tick(1_999);
  assert.deepEqual(child.kills, ["SIGTERM"]);
  t.mock.timers.tick(1);
  assert.deepEqual(child.kills, ["SIGTERM", "SIGKILL"]);
  // A late answer, and the streams that close, change nothing.
  steps.opened(answer(1));
  steps.closed();
  assert.ok(!server.isUsed);
  assert.deepEqual(story, [noAnswer]);
});

test("a program that ends, or answers with an error, before it opens did not answer", async () => {
  const ways: ((steps: Steps) => void)[] = [
    (steps) => steps.closed(),
    (steps) => steps.notOpened(new Error("InvalidParams")),
  ];
  for (const way of ways) {
    const { server, steps, story } = session();
    server.start();
    await settle();
    way(steps);
    // The client reports a start that failed in more than one way.
    steps.notOpened(new Error("disposed"));
    steps.closed();
    assert.deepEqual(story, [noAnswer]);
    await server.stop();
    assert.deepEqual(story, [noAnswer]);
  }
});

test("a file that the system does not run is told of with the reason", async () => {
  const { server, story } = session(async () => {
    throw new Error("spawn EACCES");
  });
  server.start();
  await settle();
  assert.deepEqual(story, [
    'told: cannotRun /ferr: ferrocup.path is "/ferr", which cannot be run: spawn EACCES',
  ]);
});

test("a server that stopped by itself is lost once its program has ended", async () => {
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  steps.opened(answer(1));
  // It closed its streams, and still runs.
  steps.closed();
  assert.ok(!server.isUsed);
  await settle();
  assert.deepEqual(story, []);
  child.end(101);
  await settle();
  assert.deepEqual(story, ["lost"]);
  steps.notOpened(new Error("a late failure"));
  steps.closed();
  await server.stop();
  assert.deepEqual(story, ["lost"]);
});

test("a server that the client gives up after its answer is ended, and is lost", async () => {
  const { server, steps, child, held, story } = session();
  server.start();
  await settle();
  steps.opened(answer(1));
  steps.notOpened(new Error("a registration failed"));
  assert.ok(!server.isUsed);
  assert.deepEqual(child.kills, ["SIGTERM"]);
  steps.closed();
  await settle();
  assert.deepEqual(story, ["lost"]);
  await server.stop();
  assert.equal(held.starts, 1);
});

test("a server that is stopped while it opens is ended, and nobody is told", async () => {
  const { server, child, story } = session();
  server.start();
  await settle();
  await server.stop();
  assert.deepEqual(child.kills, ["SIGTERM"]);
  assert.deepEqual(story, []);
});

test("a server that is stopped before its program runs is ended once it does", async () => {
  const child = new FakeProcess();
  const waiting: (() => void)[] = [];
  const { server, story } = session(
    () => new Promise((resolve) => waiting.push(() => resolve(child as unknown as Process))),
  );
  server.start();
  await server.stop();
  waiting[0]?.();
  await settle();
  assert.deepEqual(child.kills, ["SIGTERM"]);
  assert.deepEqual(story, []);
});

test("a server that does not end after the shutdown is killed", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const { server, steps, child } = session();
  child.end = () => {};
  server.start();
  await settle();
  steps.opened(answer(1));
  const stop = server.stop();
  await settle();
  t.mock.timers.tick(ENDING_LIMIT);
  await stop;
  assert.deepEqual(child.kills, ["SIGKILL"]);
});

test("a connection that breaks ends the program", async () => {
  const { server, steps, child } = session();
  server.start();
  await settle();
  steps.opened(answer(1));
  steps.broken(new Error("no Content-Length"));
  assert.deepEqual(child.kills, ["SIGTERM"]);
});

const folder = mkdtempSync(path.join(tmpdir(), "ferrocup-vscode-"));
after(() => rmSync(folder, { recursive: true }));

test("a program is started with `lsp` and nothing else", async () => {
  // Node takes its first argument for a file, and names it when it is not there.
  const child = await launch(process.execPath);
  let said = "";
  child.stderr.on("data", (data) => (said += data));
  const [code] = await once(child, "close");
  assert.equal(code, 1);
  assert.match(said, /Cannot find module '.*lsp'/);
  assert.deepEqual(child.spawnargs.slice(1), ["lsp"]);
});

test("a program that can't be started gives the system's reason", async () => {
  const file = path.join(folder, "ferr");
  // It may not be run. With the permission, Linux has the shell run a file that is no program, so it starts.
  writeFileSync(file, "not a program", { mode: 0o644 });
  await assert.rejects(launch(file), /spawn/);
  await assert.rejects(launch(path.join(folder, "gone")), /ENOENT/);
});
