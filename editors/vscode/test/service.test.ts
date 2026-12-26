import assert from "node:assert/strict";
import { test } from "node:test";

import { Service } from "../src/service.ts";

/** A service whose servers end when `end` is called for them. */
function session() {
  const story: string[] = [];
  const ends: (() => void)[] = [];
  const state = { isOpen: true };
  const service = new Service({
    isHandledFileOpen: () => state.isOpen,
    create: (path) => ({
      start: () => void story.push(`start ${path}`),
      stop: () => {
        story.push(`stop ${path}`);
        return new Promise<void>((resolve) => ends.push(resolve));
      },
    }),
  });
  return { service, story, ends, state };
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
