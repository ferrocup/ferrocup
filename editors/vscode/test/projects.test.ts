import assert from "node:assert/strict";
import { test } from "node:test";

import { Projects } from "../src/projects.ts";
import type { Named } from "../src/version.ts";

/** Projects whose files are in `state`, and runners that write down what they are told. */
function session() {
  const story: string[] = [];
  const state = {
    /** The folders of the open documents. */
    open: [] as string[],
    /** The version for each folder. */
    versions: {} as Record<string, string | undefined>,
    /** Set to hold back what a look finds. */
    gate: Promise.resolve(),
    /** Done when a server that is stopped has ended. */
    ending: Promise.resolve(),
  };
  const projects = new Projects({
    folders: () => state.open,
    find: async (folder): Promise<Named> => {
      const version = state.versions[folder];
      await state.gate;
      return version === undefined
        ? { kind: "noLine", file: `${folder}/ferrocup.toml` }
        : { kind: "version", version, file: `${folder}/ferrocup.toml` };
    },
    run: (version, workers, folders) => {
      story.push(`run ${version}${workers === undefined ? "" : ` with ${workers}`}`);
      const say = (what: string) => (): void =>
        void story.push(`${what} ${version}: ${[...folders()]}`);
      return {
        letGo: say("let go"),
        update: (isNew) => say(isNew ? "try" : "update")(),
        wait: () => {},
        stop: async () => {
          story.push(`stop ${version}`);
          await state.ending;
          story.push(`ended ${version}`);
        },
      };
    },
    noVersion: (problem) => void story.push(JSON.stringify(problem)),
    info: () => {},
  });
  /** What a look brings about, but for the runners that have nothing to let go. */
  const look = async (): Promise<string[]> => {
    await projects.look();
    return story.splice(0);
  };
  return { projects, state, story, look };
}

test("each version is served by its own server, for its own folders alone", async () => {
  const { projects, state, story } = session();
  state.open = ["/a", "/b", "/a", "/c"];
  state.versions = { "/a": "1.0.0", "/b": "2.0.0", "/c": "1.0.0" };
  await projects.start(3);
  assert.deepEqual(story, [
    "run 1.0.0 with 3",
    "run 2.0.0 with 3",
    "let go 1.0.0: ",
    "let go 2.0.0: ",
    "update 1.0.0: /a,/c",
    "update 2.0.0: /b",
  ]);
});

test("a folder whose version changed is let go before its new server takes it", async () => {
  const { projects, state, story, look } = session();
  state.open = ["/a", "/b"];
  state.versions = { "/a": "1.0.0", "/b": "1.0.0" };
  await projects.start(undefined);
  story.length = 0;
  state.versions["/b"] = "2.0.0";
  assert.deepEqual(await look(), [
    "run 2.0.0",
    "let go 1.0.0: /a",
    "let go 2.0.0: ",
    "update 1.0.0: /a",
    "try 2.0.0: /b",
  ]);
  // The one that has none left is told so, and is there when it is needed again.
  state.versions["/a"] = "2.0.0";
  assert.deepEqual((await look()).slice(2), ["update 1.0.0: ", "try 2.0.0: /a,/b"]);
  state.versions["/a"] = "1.0.0";
  assert.deepEqual((await look()).slice(2), ["try 1.0.0: /a", "update 2.0.0: /b"]);
});

test("a version is tried again when it changed while no file was open", async () => {
  const { projects, state, story, look } = session();
  state.open = ["/a"];
  state.versions = { "/a": "1.0.0" };
  await projects.start(undefined);
  state.versions["/a"] = "2.0.0";
  await look();
  state.open = [];
  await look();
  state.versions["/a"] = "1.0.0";
  state.open = ["/a"];
  assert.ok((await look()).includes("try 1.0.0: /a"));
  // A file that is opened again names nothing new.
  state.open = [];
  await look();
  state.open = ["/a"];
  assert.ok((await look()).includes("update 1.0.0: /a"));
  assert.deepEqual(story, []);
});

test("a folder without a version has no server, and that is told when it is news", async () => {
  const { projects, state, story, look } = session();
  state.open = ["/a"];
  state.versions = { "/a": undefined };
  await projects.start(undefined);
  const told = JSON.stringify({ kind: "noLine", file: "/a/ferrocup.toml" });
  assert.deepEqual(story.splice(0), [told]);
  assert.deepEqual(await look(), []);
  state.versions["/a"] = "1.0.0";
  await look();
  state.versions["/a"] = undefined;
  assert.deepEqual(await look(), [told, "let go 1.0.0: ", "update 1.0.0: "]);
});

test("the result of an older look, and one that a stop overtook, is dropped", async () => {
  const { projects, state, story } = session();
  await projects.start(undefined);
  state.open = ["/a"];
  state.versions = { "/a": "1.0.0" };
  const gate = Promise.withResolvers<void>();
  state.gate = gate.promise;
  const older = projects.look();
  state.versions = { "/a": "2.0.0" };
  state.gate = Promise.resolve();
  await projects.look();
  assert.equal(story.splice(0)[0], "run 2.0.0");
  gate.resolve();
  await older;
  assert.deepEqual(story, []);

  const late = Promise.withResolvers<void>();
  state.gate = late.promise;
  const look = projects.look();
  await projects.stop();
  late.resolve();
  await look;
  await projects.look();
  assert.deepEqual(story, ["stop 2.0.0", "ended 2.0.0"]);
});

test("every version is tried again when a setting changed that it may rest on", async () => {
  const { projects, state, story } = session();
  state.open = ["/a", "/b"];
  state.versions = { "/a": "1.0.0", "/b": "2.0.0" };
  await projects.start(undefined);
  story.length = 0;
  projects.tryAgain();
  assert.deepEqual(story, ["try 1.0.0: /a", "try 2.0.0: /b"]);
  await projects.stop();
  story.length = 0;
  projects.tryAgain();
  assert.deepEqual(story, []);
});

test("a second stop waits for the servers of the first", async () => {
  const { projects, state, story } = session();
  state.open = ["/a"];
  state.versions = { "/a": "1.0.0" };
  await projects.start(undefined);
  story.length = 0;
  const ending = Promise.withResolvers<void>();
  state.ending = ending.promise;
  const stops = [projects.stop(), projects.stop()].map((stop) =>
    stop.then(() => void story.push("done")),
  );
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(story, ["stop 1.0.0"]);
  ending.resolve();
  await Promise.all(stops);
  assert.deepEqual(story, ["stop 1.0.0", "ended 1.0.0", "done", "done"]);
});
