import assert from "node:assert/strict";
import { type TestContext, test } from "node:test";

import type { About, Answer, FromWorker, ToWorker } from "../src/answer.ts";
import { Formatter, TIME_LIMIT, type WorkerLike } from "../src/formatter.ts";

const about: About = { version: "1.0.0", configuration: "c" };
const module = new WebAssembly.Module(Uint8Array.of(0, 0x61, 0x73, 0x6d, 1, 0, 0, 0));
const texts = (java: string) => ({ java, configuration: "" });
const formatted = (text: string): Answer => ({ kind: "formatted", text });

/** A Worker that a test answers for. */
class FakeWorker implements WorkerLike {
  onmessage: WorkerLike["onmessage"] = null;
  onerror: WorkerLike["onerror"] = null;
  readonly sent: ToWorker[] = [];
  isTerminated = false;

  postMessage(message: ToWorker): void {
    this.sent.push(message);
  }
  terminate(): void {
    this.isTerminated = true;
  }
  say(data: FromWorker): void {
    this.onmessage?.({ data } as MessageEvent<FromWorker>);
  }
  answer(answer: Answer, isBroken = false): void {
    this.say({ kind: "answer", answer, isBroken });
  }
  /** The Java texts that it was asked to format. */
  get asked(): string[] {
    return this.sent.flatMap((message) => (message.kind === "format" ? [message.java] : []));
  }
}

function setUp(t: TestContext) {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const workers: FakeWorker[] = [];
  const answers: Answer[] = [];
  const abouts: About[] = [];
  const formatter = new Formatter(module, {
    start() {
      const worker = new FakeWorker();
      workers.push(worker);
      return worker;
    },
    onReady: (value) => abouts.push(value),
    onAnswer: (answer) => answers.push(answer),
  });
  const worker = (index: number): FakeWorker => {
    const found = workers[index];
    assert.ok(found, `Worker ${index} was not started`);
    return found;
  };
  return { formatter, workers, worker, answers, abouts };
}

test("texts wait until the Worker is ready", (t) => {
  const { formatter, worker, answers, abouts } = setUp(t);
  formatter.format(texts("a"));
  assert.deepEqual(worker(0).sent, [{ kind: "module", module }]);
  // Loading takes as long as it takes.
  t.mock.timers.tick(TIME_LIMIT * 2);
  worker(0).say({ kind: "ready", ...about });
  assert.deepEqual(abouts, [about]);
  assert.deepEqual(worker(0).asked, ["a"]);
  worker(0).answer(formatted("A"));
  assert.deepEqual(answers, [formatted("A")]);
});

test("one run is made at a time, and only the newest texts wait", (t) => {
  const { formatter, worker, answers } = setUp(t);
  worker(0).say({ kind: "ready", ...about });
  for (const java of ["a", "b", "c"]) {
    formatter.format(texts(java));
  }
  assert.deepEqual(worker(0).asked, ["a"]);
  worker(0).answer(formatted("A"));
  // The answer to texts that are no longer the newest is not shown.
  assert.deepEqual(answers, []);
  assert.deepEqual(worker(0).asked, ["a", "c"]);
  worker(0).answer(formatted("C"));
  assert.deepEqual(answers, [formatted("C")]);
});

test("a module that was stopped part way is not called again", (t) => {
  const { formatter, workers, worker, answers, abouts } = setUp(t);
  worker(0).say({ kind: "ready", ...about });
  formatter.format(texts("deep"));
  worker(0).answer({ kind: "tooDeep" }, true);
  assert.ok(worker(0).isTerminated);
  assert.deepEqual(answers, [{ kind: "tooDeep" }]);
  assert.equal(workers.length, 1);

  formatter.format(texts("a"));
  worker(1).say({ kind: "ready", ...about });
  worker(1).answer(formatted("A"));
  assert.deepEqual(answers, [{ kind: "tooDeep" }, formatted("A")]);
  assert.equal(abouts.length, 1);
});

test("texts that wait while a module breaks go to the next Worker", (t) => {
  const { formatter, worker, answers } = setUp(t);
  worker(0).say({ kind: "ready", ...about });
  formatter.format(texts("deep"));
  formatter.format(texts("a"));
  worker(0).answer({ kind: "tooDeep" }, true);
  assert.deepEqual(answers, []);
  worker(1).say({ kind: "ready", ...about });
  assert.deepEqual(worker(1).asked, ["a"]);
});

test("a run that takes too long is ended, and its late answer is not shown", (t) => {
  const { formatter, worker, answers } = setUp(t);
  worker(0).say({ kind: "ready", ...about });
  formatter.format(texts("slow"));
  t.mock.timers.tick(TIME_LIMIT - 1);
  assert.deepEqual(answers, []);
  t.mock.timers.tick(1);
  assert.deepEqual(answers, [{ kind: "tooSlow" }]);
  assert.ok(worker(0).isTerminated);
  worker(0).answer(formatted("SLOW"));
  assert.equal(answers.length, 1);
});

test("a Worker that can't be loaded is a failure, and the next texts try again", (t) => {
  const { formatter, worker, answers } = setUp(t);
  worker(0).onerror?.({ message: "" } as ErrorEvent);
  assert.deepEqual(answers, [
    { kind: "failed", text: "the browser could not start the formatter" },
  ]);
  formatter.format(texts("a"));
  worker(1).say({ kind: "ready", ...about });
  assert.deepEqual(worker(1).asked, ["a"]);
});
