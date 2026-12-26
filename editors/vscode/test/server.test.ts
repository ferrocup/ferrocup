import assert from "node:assert/strict";
import { EventEmitter, once } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { after, test } from "node:test";

import { type Process, launch } from "../src/launch.ts";
import { ENDING_LIMIT, OPENING_LIMIT, Server, type Steps } from "../src/server.ts";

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
function session(start?: (isWanted: () => boolean) => Promise<Process>) {
  const story: string[] = [];
  const child = new FakeProcess();
  /** Whether a program that did not answer ended by itself. */
  const ends: boolean[] = [];
  const held: { steps?: Steps; starts: number } = { starts: 0 };
  const server = new Server({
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
        refresh: () => void story.push("refresh"),
      };
    },
    opened: () => void story.push("opened"),
    failed: (problem) => {
      const { kind } = problem;
      story.push(kind);
      if (kind === "notLaunched") {
        story.push(String(problem.error));
      } else if (kind === "protocol") {
        story.push(JSON.stringify(problem.reported));
      } else {
        void problem.endedItself.then((isSo) => ends.push(isSo));
      }
    },
    lost: () => void story.push("lost"),
    info: () => {},
    error: () => {},
  });
  const steps = held.steps;
  assert.ok(steps);
  return { server, steps, child, story, held, ends };
}

const noAnswer = "noAnswer";

test("a server is used once it reported a version the extension works with", async () => {
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  assert.ok(!server.isUsed);
  steps.opened(answer(1));
  assert.ok(server.isUsed);
  await server.stop();
  assert.ok(!server.isUsed);
  assert.deepEqual(story, ["opened", "shutdown"]);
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
  const all = ["protocol", '{"protocolVersion":9,"ferr":"1.2.3"}', "shutdown"];
  assert.deepEqual(story, all);
  await server.stop();
  assert.deepEqual(story, all);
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
  assert.deepEqual(story, ["opened"]);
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

test("a program that ended by itself is told from one that was ended", async (t) => {
  // As the system's loader does, when it can't load a program.
  const gone = session();
  gone.server.start();
  await settle();
  gone.child.end(1);
  gone.steps.closed();
  await settle();
  assert.deepEqual(gone.ends, [true]);

  const wrong = session();
  wrong.server.start();
  await settle();
  wrong.steps.notOpened(new Error("InvalidParams"));
  await settle();
  assert.deepEqual(wrong.ends, [false]);

  t.mock.timers.enable({ apis: ["setTimeout"] });
  const late = session();
  late.child.kill = () => (late.child.end(1), true);
  late.server.start();
  await settle();
  t.mock.timers.tick(OPENING_LIMIT);
  await settle();
  assert.deepEqual(late.ends, [false]);
});

test("only a server that is used hears that its documents changed", async () => {
  const { server, steps, story } = session();
  server.refresh();
  server.start();
  await settle();
  server.refresh();
  assert.ok(server.isAlive);
  steps.opened(answer(1));
  server.refresh();
  assert.deepEqual(story, ["opened", "refresh"]);
  await server.stop();
  server.refresh();
  assert.ok(!server.isAlive);
  assert.deepEqual(story, ["opened", "refresh", "shutdown"]);
});

test("a file that the system does not run is told of with the reason", async () => {
  const { server, story } = session(async () => {
    throw new Error("spawn EACCES");
  });
  server.start();
  await settle();
  assert.deepEqual(story, ["notLaunched", "Error: spawn EACCES"]);
  assert.ok(!server.isAlive);
});

test("a server that stopped by itself is lost once its program has ended", async () => {
  const { server, steps, child, story } = session();
  server.start();
  await settle();
  steps.opened(answer(1));
  assert.deepEqual(story.splice(0), ["opened"]);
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
  assert.deepEqual(story.splice(0), ["opened"]);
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
  let isStopped = false;
  const stop = server.stop().then(() => (isStopped = true));
  await settle();
  assert.ok(!isStopped, "a start that is on its way is waited for");
  waiting[0]?.();
  await stop;
  assert.deepEqual(child.kills, ["SIGTERM"]);
  assert.deepEqual(story, []);
});

test("a start that takes a while can ask whether it is still wanted", async () => {
  const answers: boolean[] = [];
  const checked = Promise.withResolvers<void>();
  const { server, story } = session(async (isWanted) => {
    answers.push(isWanted());
    await checked.promise;
    answers.push(isWanted());
    throw new Error("not started");
  });
  server.start();
  const stop = server.stop();
  checked.resolve();
  await stop;
  assert.deepEqual(answers, [true, false]);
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
