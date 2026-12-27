import assert from "node:assert/strict";
import { test } from "node:test";

import { STOPS, STOPS_TIME, Service } from "../src/service.ts";

/** A service whose servers end when `end` is called for them. */
function session() {
  const story: string[] = [];
  const ends: (() => void)[] = [];
  const losses: (() => void)[] = [];
  const state = { isOpen: true, now: 0, isAlive: true };
  const service = new Service({
    isNeeded: () => state.isOpen,
    now: () => state.now,
    gaveUp: (path) => void story.push(`gave up ${path}`),
    create: (path, lost) => {
      losses.push(lost);
      return {
        get isAlive() {
          return state.isAlive;
        },
        refresh: () => void story.push(`refresh ${path}`),
        start: () => void story.push(`start ${path}`),
        stop: () => {
          story.push(`stop ${path}`);
          return new Promise<void>((resolve) => ends.push(resolve));
        },
      };
    },
  });
  /** The newest server stops by itself. */
  const lose = (): void => losses.at(-1)?.();
  return { service, story, ends, state, losses, lose };
}

test("a server starts once a file that Ferrocup handles is open, and once only", async () => {
  const { service, story, state } = session();
  state.isOpen = false;
  await service.use("/a");
  service.startIfNeeded();
  assert.deepEqual(story, []);
  state.isOpen = true;
  service.startIfNeeded();
  service.startIfNeeded();
  assert.deepEqual(story, ["start /a"]);
});

test("nothing starts while there is no path", async () => {
  const { service, story } = session();
  service.startIfNeeded();
  await service.use(undefined);
  service.startIfNeeded();
  assert.deepEqual(story, []);
});

test("a server starts only once the one before it has ended", async () => {
  const { service, story, ends } = session();
  await service.use("/a");
  const change = service.use("/b");
  service.startIfNeeded();
  assert.deepEqual(story.splice(0), ["start /a", "stop /a"]);
  ends[0]?.();
  await change;
  assert.deepEqual(story, ["start /b"]);
});

test("of several changes during a stop, the last one counts", async () => {
  const { service, story, ends } = session();
  await service.use("/a");
  const changes = [service.use("/b"), service.use(undefined), service.use("/c")];
  ends[0]?.();
  await Promise.all(changes);
  assert.deepEqual(story, ["start /a", "stop /a", "start /c"]);
});

test("nothing starts while the path may be another one", async () => {
  const { service, story, state } = session();
  state.isOpen = false;
  await service.use("/old");
  service.wait();
  state.isOpen = true;
  service.startIfNeeded();
  assert.deepEqual(story, []);
  await service.use("/new");
  assert.deepEqual(story, ["start /new"]);
});

test("the same path set again gives a new server", async () => {
  const { service, story, ends } = session();
  await service.use("/a");
  const change = service.use("/a");
  ends[0]?.();
  await change;
  assert.deepEqual(story, ["start /a", "stop /a", "start /a"]);
});

test("a server that stops by itself is started again, until it stopped five times", async () => {
  const { service, story, ends, lose } = session();
  await service.use("/a");
  for (let stop = 1; stop < STOPS; stop += 1) {
    lose();
    assert.deepEqual(story.splice(0), stop === 1 ? ["start /a", "start /a"] : ["start /a"]);
  }
  lose();
  service.startIfNeeded();
  assert.deepEqual(story.splice(0), ["gave up /a"]);
  // A person who asks for it gets a new one, with a new count.
  const change = service.use("/a");
  ends[0]?.();
  await change;
  lose();
  assert.deepEqual(story, ["stop /a", "start /a", "start /a"]);
});

test("five stops in three minutes are too many, and in a moment more they are not", async () => {
  for (const [fifth, then] of [
    [180_000, "gave up /a"],
    [180_001, "start /a"],
  ] as const) {
    const { service, story, state, lose } = session();
    await service.use("/a");
    for (const time of [0, 1, 2, 3]) {
      state.now = time;
      lose();
    }
    story.splice(0);
    state.now = fifth;
    lose();
    assert.deepEqual(story, [then]);
  }
});

test("stops that are further apart are not counted together", async () => {
  const { service, story, state, lose } = session();
  await service.use("/a");
  for (let stop = 0; stop < 3 * STOPS; stop += 1) {
    lose();
    state.now += STOPS_TIME / (STOPS - 1) + 1;
  }
  assert.deepEqual(story, Array(3 * STOPS + 1).fill("start /a"));
});

test("a server that stops by itself while it is replaced brings nothing back", async () => {
  const { service, story, ends, losses } = session();
  await service.use("/a");
  const change = service.use("/b");
  losses[0]?.();
  assert.deepEqual(story.splice(0), ["start /a", "stop /a"]);
  ends[0]?.();
  await change;
  losses[0]?.();
  assert.deepEqual(story, ["start /b"]);
});

test("a server that stops while no file is open is started with the next one", async () => {
  const { service, story, state, lose } = session();
  await service.use("/a");
  state.isOpen = false;
  lose();
  assert.deepEqual(story.splice(0), ["start /a"]);
  state.isOpen = true;
  service.startIfNeeded();
  assert.deepEqual(story, ["start /a"]);
});

test("a server that no document needs any more is stopped, and started when one does", async () => {
  const { service, story, ends, state } = session();
  await service.use("/a");
  await service.update();
  assert.deepEqual(story.splice(0), ["start /a", "refresh /a"]);
  state.isOpen = false;
  const change = service.update();
  assert.deepEqual(story.splice(0), ["refresh /a", "stop /a"]);
  // A document comes back while the server ends.
  state.isOpen = true;
  void service.update();
  assert.deepEqual(story, []);
  ends[0]?.();
  await change;
  assert.deepEqual(story, ["start /a"]);
});

test("a server that failed is not started again when its documents come and go", async () => {
  const { service, story, state, ends } = session();
  await service.use("/a");
  state.isAlive = false;
  state.isOpen = false;
  await service.update();
  state.isOpen = true;
  await service.update();
  assert.deepEqual(story.splice(0), ["start /a", "refresh /a", "refresh /a"]);
  assert.ok(service.isMissing);
  // It is when a project names the version afresh.
  const change = service.update(true);
  ends[0]?.();
  await change;
  assert.deepEqual(story.splice(0), ["stop /a", "start /a"]);
  state.isAlive = true;
  assert.ok(!service.isMissing);
  await service.update(true);
  assert.deepEqual(story, ["refresh /a"]);
});

test("a server that failed and is let go of is started with the next document", async () => {
  const { service, story, state, ends } = session();
  await service.use("/a");
  // One that is alive stays.
  await service.forget();
  assert.deepEqual(story.splice(0), ["start /a"]);
  state.isAlive = false;
  const forgotten = service.forget();
  ends[0]?.();
  await forgotten;
  assert.deepEqual(story.splice(0), ["stop /a"]);
  state.isAlive = true;
  await service.update();
  assert.deepEqual(story, ["start /a"]);
});

test("another try gives a new server, but not once the program is not to run", async () => {
  const { service, story, ends } = session();
  await service.use("/a");
  const change = service.retry();
  ends[0]?.();
  await change;
  assert.deepEqual(story.splice(0), ["start /a", "stop /a", "start /a"]);
  service.wait();
  await service.retry();
  assert.deepEqual(story, []);
});
